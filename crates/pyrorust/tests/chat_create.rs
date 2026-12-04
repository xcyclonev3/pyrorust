//! The chat creation and member methods (pyrofork create_group,
//! create_channel, create_supergroup, add_chat_members, get_send_as_chats,
//! set_send_as_chat, delete_user_history, get_chat_online_count,
//! transfer_chat_ownership, set_chat_member_tag,
//! get_chat_owner_after_leaving), compared byte for byte with every request
//! pyrofork makes and with what it returns
//! (tests/vectors/gen_chat_create_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{Chat, ChatType, User};
use pyrorust::{rpc_error, ClientError, PeerRef};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, input_channel, raw_user, responder, started, WorkDir};

const GROUP: i64 = -300;
const SUPERGROUP: i64 = -1_000_000_000_400;

/// The requests of these methods, answered from the vectors.
const REQUESTS: [u32; 13] = [
    functions::messages::CreateChat::CONSTRUCTOR_ID,
    functions::channels::CreateChannel::CONSTRUCTOR_ID,
    functions::messages::AddChatUser::CONSTRUCTOR_ID,
    functions::channels::InviteToChannel::CONSTRUCTOR_ID,
    functions::channels::GetSendAs::CONSTRUCTOR_ID,
    functions::messages::SaveDefaultSendAs::CONSTRUCTOR_ID,
    functions::channels::DeleteParticipantHistory::CONSTRUCTOR_ID,
    functions::messages::GetOnlines::CONSTRUCTOR_ID,
    functions::account::GetPassword::CONSTRUCTOR_ID,
    functions::messages::EditChatCreator::CONSTRUCTOR_ID,
    functions::messages::EditChatParticipantRank::CONSTRUCTOR_ID,
    functions::messages::GetFutureChatCreatorAfterLeave::CONSTRUCTOR_ID,
    functions::channels::GetChannels::CONSTRUCTOR_ID,
];

/// The bytes of messages.editChatCreator before the password check's random
/// A and M1: constructor, peer, user, inputCheckPasswordSRP and its srp_id.
const CREATOR_FIXED: usize = 4 + 20 + 20 + 4 + 8;

/// pyrofork sends `resolve_peer`'s InputPeerUser / InputPeerChannel where
/// the schema wants an InputUser / InputChannel; pyrorust sends what the
/// schema wants. Same fields (a user of the generator has access hash
/// 7 * id), other constructor id.
fn normalise(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    let mut out = if [
        functions::channels::InviteToChannel::CONSTRUCTOR_ID,
        functions::channels::DeleteParticipantHistory::CONSTRUCTOR_ID,
    ]
    .contains(&id)
    {
        input_channel(body)
    } else {
        body.to_vec()
    };
    // Requests whose users are InputUsers (participants of the others are
    // InputPeers).
    if [
        functions::messages::CreateChat::CONSTRUCTOR_ID,
        functions::messages::AddChatUser::CONSTRUCTOR_ID,
        functions::channels::InviteToChannel::CONSTRUCTOR_ID,
        functions::messages::EditChatCreator::CONSTRUCTOR_ID,
    ]
    .contains(&id)
    {
        for i in 0..(body.len() + 1).saturating_sub(20) {
            let long = |at: usize| i64::from_le_bytes(body[at..at + 8].try_into().unwrap());
            if body[i..].starts_with(&INPUT_PEER_USER) && long(i + 12) == 7 * long(i + 4) {
                out[i..i + 4].copy_from_slice(&INPUT_USER);
            }
        }
    }
    out
}

/// A request as the test compares it: editChatCreator without its random
/// password proof, but with its length.
fn comparable(body: &[u8]) -> String {
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id == functions::messages::EditChatCreator::CONSTRUCTOR_ID {
        return format!("{} +{}", hex::encode(&body[..CREATOR_FIXED]), body.len());
    }
    hex::encode(body)
}

fn chat(c: &Chat) -> Value {
    json!({"chat": [c.id, kind(c), c.title]})
}

fn kind(c: &Chat) -> &'static str {
    match c.kind {
        ChatType::Private => "PRIVATE",
        ChatType::Group => "GROUP",
        ChatType::Supergroup => "SUPERGROUP",
        ChatType::Channel => "CHANNEL",
        other => panic!("{other:?}"),
    }
}

fn error(e: ClientError) -> Value {
    if let Some(r) = rpc_error(&e) {
        return json!({"error": r.id});
    }
    match e {
        ClientError::InvalidArgument(_) => json!({"error": "ValueError"}),
        e => panic!("{e}"),
    }
}

fn supergroup() -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = 400;
    c.access_hash = Some(4);
    c.megagroup = true;
    c.title = "Super".into();
    enums::Chat::Channel(c)
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<Vec<u8>>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if !REQUESTS.contains(&id) {
            return None;
        }
        Some(vec![match answers.lock().unwrap().pop_front() {
            Some(answer) => Reply::Result(answer),
            // A request pyrofork doesn't make fails instead of waiting.
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("chat-create-golden");
    let client = started(&server, &dir).await;
    // resolve_peer's peers in the generator: users (access hash 7 * id) and
    // the supergroup.
    client
        .fetch_peers(
            &[
                raw_user(7, "Alice", None, false),
                raw_user(8, "Bob", None, false),
            ],
            &[supergroup()],
        )
        .unwrap();
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("vectors/pyrofork_chat_create.json")).unwrap();
    let value = |r: Result<bool, ClientError>| match r {
        Ok(b) => json!({"value": b}),
        Err(e) => error(e),
    };
    let made = |r: Result<Chat, ClientError>| match r {
        Ok(c) => chat(&c),
        Err(e) => error(e),
    };
    let owner = |r: Result<Option<User>, ClientError>| match r {
        Ok(Some(u)) => json!({"user": [u.id, u.first_name]}),
        Ok(None) => json!({"value": null}),
        Err(e) => error(e),
    };
    for case in &cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| hex::decode(a.as_str().unwrap()).unwrap())
            .collect();
        let before = server.requests().len();
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        let got = match name {
            "create group" => {
                // pyrofork reads the chat where messages.invitedUsers doesn't
                // have it (AttributeError); pyrorust reads its updates (D75).
                assert_eq!(want, json!({"error": "AttributeError"}));
                want = json!({"chat": [GROUP, "GROUP", "Group"]});
                made(client.create_group("Group", [7, 8]).await)
            }
            "create channel" => made(client.create_channel("News", "About").await),
            "create supergroup" => made(client.create_supergroup("Super", "").await),
            "add group" => value(client.add_chat_members(GROUP, [7, 8], 100).await),
            "add group limit" => value(client.add_chat_members(GROUP, [7], 5).await),
            "add supergroup" => value(client.add_chat_members(SUPERGROUP, [7, 8], 100).await),
            "send as" => match client.get_send_as_chats(SUPERGROUP).await {
                Ok(chats) => {
                    json!({"chats": chats.iter().map(|c| json!([c.id, kind(c), c.title.clone().or_else(|| c.first_name.clone())])).collect::<Vec<_>>()})
                }
                Err(e) => error(e),
            },
            "set send as" => value(client.set_send_as_chat(SUPERGROUP, SUPERGROUP).await),
            "delete history" | "delete history none" => {
                value(client.delete_user_history(SUPERGROUP, 7).await)
            }
            "online" => match client.get_chat_online_count(SUPERGROUP).await {
                Ok(n) => json!({"value": n}),
                Err(e) => error(e),
            },
            "transfer" => value(
                client
                    .transfer_chat_ownership(SUPERGROUP, 8, "hunter2")
                    .await,
            ),
            "transfer user chat" => value(client.transfer_chat_ownership(7, 8, "hunter2").await),
            "transfer to channel" => value(
                client
                    .transfer_chat_ownership(GROUP, PeerRef::Id(SUPERGROUP), "hunter2")
                    .await,
            ),
            "tag" => value(client.set_chat_member_tag(SUPERGROUP, 7, "vip").await),
            "owner after leaving" => owner(client.get_chat_owner_after_leaving(SUPERGROUP).await),
            "owner after leaving none" => owner(client.get_chat_owner_after_leaving(GROUP).await),
            "owner after leaving user" => owner(client.get_chat_owner_after_leaving(7).await),
            other => panic!("no Rust call for {other}"),
        };
        assert_eq!(got, want, "{name}");
        let sent: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| comparable(&r.body))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| comparable(&normalise(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(sent, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
    assert_eq!(cases.len(), 18);
    client.stop().await;
}
