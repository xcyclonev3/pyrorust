//! set_bot_commands, get_bot_commands and delete_bot_commands with every
//! scope, compared byte for byte with every request pyrofork makes and with
//! what it gives (tests/vectors/gen_bot_command_vectors.py). The fake server
//! gives pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{BotCommand, BotCommandScope};
use pyrorust::{ClientError, PeerRef};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_001_234_567_890;
const GROUP: i64 = -45;

const REQUESTS: [u32; 3] = [
    functions::bots::SetBotCommands::CONSTRUCTOR_ID,
    functions::bots::GetBotCommands::CONSTRUCTOR_ID,
    functions::bots::ResetBotCommands::CONSTRUCTOR_ID,
];

fn channel(id: i64, access_hash: i64) -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = id;
    c.access_hash = Some(access_hash);
    c.megagroup = true;
    c.title = "Group".into();
    enums::Chat::Channel(c)
}

fn group(id: i64) -> enums::Chat {
    types::Chat {
        noforwards: false,
        creator: false,
        left: false,
        deactivated: false,
        call_active: false,
        call_not_empty: false,
        id,
        title: "Group".into(),
        photo: enums::ChatPhoto::ChatPhotoEmpty,
        participants_count: 2,
        date: 0,
        version: 1,
        migrated_to: None,
        admin_rights: None,
        default_banned_rights: None,
    }
    .into()
}

/// pyrofork puts `resolve_peer`'s inputPeerUser in the InputUser of a
/// chat member's scope; pyrorust sends the inputUser the schema wants
/// (D47). Same fields, other constructor id.
fn schema_user(body: &[u8]) -> Vec<u8> {
    const PEER_USER_SCOPE: [u8; 4] = 0x0a13_21f3_u32.to_le_bytes();
    const INPUT_PEER_CHAT: [u8; 4] = 0x35a9_5cb9_u32.to_le_bytes();
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    let mut out = body.to_vec();
    if body[4..8] == PEER_USER_SCOPE {
        // The chat: inputPeerChat (id) or a peer with an access hash.
        let user = if body[8..12] == INPUT_PEER_CHAT {
            20
        } else {
            28
        };
        if body[user..user + 4] == INPUT_PEER_USER {
            out[user..user + 4].copy_from_slice(&INPUT_USER);
        }
    }
    out
}

fn scope(name: &str) -> BotCommandScope {
    match name {
        "default" => BotCommandScope::Default,
        "private chats" => BotCommandScope::AllPrivateChats,
        "group chats" => BotCommandScope::AllGroupChats,
        "chat administrators" => BotCommandScope::AllChatAdministrators,
        "chat" => BotCommandScope::Chat {
            chat_id: PeerRef::from(SUPERGROUP),
        },
        "group administrators" => BotCommandScope::ChatAdministrators {
            chat_id: PeerRef::from(GROUP),
        },
        "member" => BotCommandScope::ChatMember {
            chat_id: PeerRef::from(SUPERGROUP),
            user_id: PeerRef::from(7_i64),
        },
        "group member" => BotCommandScope::ChatMember {
            chat_id: PeerRef::from(GROUP),
            user_id: PeerRef::from(9_i64),
        },
        "user" => BotCommandScope::Chat {
            chat_id: PeerRef::from(7_i64),
        },
        other => panic!("unknown scope {other}"),
    }
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if !REQUESTS.contains(&id) {
            return None;
        }
        Some(vec![match answers.lock().unwrap().pop_front() {
            Some(answer) => Reply::Result(hex::decode(answer).unwrap()),
            // A request pyrofork doesn't make fails instead of waiting.
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("bot-commands-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[raw_user(7, "A", None, false), raw_user(9, "B", None, false)],
            &[channel(1_234_567_890, 99), group(45)],
        )
        .unwrap();
    let commands = [
        BotCommand::new("start", "Start the bot"),
        BotCommand {
            is_ephemeral: true,
            ..BotCommand::new("help", "Help")
        },
    ];
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_bot_commands.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 32);
    for case in cases {
        let (method, scope_name) = (
            case["method"].as_str().unwrap(),
            case["scope"].as_str().unwrap(),
        );
        let language_code = case["language_code"].as_str().unwrap();
        let name = format!("{method} {scope_name} {language_code:?}");
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let scope = scope(scope_name);
        let got = match method {
            // The Spanish commands are none.
            "set" if language_code == "es" => json!({"value": client
                .set_bot_commands(&[], &scope, language_code)
                .await
                .unwrap()}),
            "set" => json!({"value": client
                .set_bot_commands(&commands, &scope, language_code)
                .await
                .unwrap()}),
            "get" => json!({"commands": client
                .get_bot_commands(&scope, language_code)
                .await
                .unwrap()
                .iter()
                .map(|c| json!([c.command, c.description, c.is_ephemeral]))
                .collect::<Vec<_>>()}),
            "delete" => json!({"value": client
                .delete_bot_commands(&scope, language_code)
                .await
                .unwrap()}),
            other => panic!("unknown method {other}"),
        };
        let mut want = case.clone();
        for key in ["method", "scope", "language_code", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(got, want, "{name}");
        let requests: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| hex::encode(&r.body))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(schema_user(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}

#[tokio::test]
async fn a_member_scope_needs_a_user() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("bot-commands-errors");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[], &[channel(1_234_567_890, 99)])
        .unwrap();
    let scope = BotCommandScope::ChatMember {
        chat_id: PeerRef::from(SUPERGROUP),
        user_id: PeerRef::from(SUPERGROUP),
    };
    let e = client.get_bot_commands(&scope, "").await.unwrap_err();
    assert!(matches!(e, ClientError::InvalidArgument(_)), "{e:?}");
}
