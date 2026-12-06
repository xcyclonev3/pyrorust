//! The chat member methods (pyrofork ban_chat_member, unban_chat_member,
//! promote_chat_member, set_administrator_title, get_chat_member,
//! get_chat_members, get_chat_members_count), compared byte for byte with
//! every request pyrofork makes and with what it returns. The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{ChatMember, ChatMemberStatus, ChatMembersFilter, ChatPrivileges};
use pyrorust::{rpc_error, ClientError, GetChatMembersOptions, PeerRef};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, input_channel, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_000_000_000_400;
const GROUP: i64 = -300;

/// The requests of these methods, answered from the vectors.
const REQUESTS: [u32; 8] = [
    functions::channels::EditBanned::CONSTRUCTOR_ID,
    functions::messages::DeleteChatUser::CONSTRUCTOR_ID,
    functions::channels::EditAdmin::CONSTRUCTOR_ID,
    functions::channels::GetParticipant::CONSTRUCTOR_ID,
    functions::channels::GetParticipants::CONSTRUCTOR_ID,
    functions::messages::GetFullChat::CONSTRUCTOR_ID,
    functions::messages::GetChats::CONSTRUCTOR_ID,
    functions::channels::GetFullChannel::CONSTRUCTOR_ID,
];

/// pyrofork sends `resolve_peer`'s InputPeerChannel / InputPeerUser where the
/// schema wants an InputChannel / InputUser; pyrorust sends those. Same
/// fields, other constructor ids.
fn normalise(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_CHANNEL: [u8; 4] = 0x27bc_bbfc_u32.to_le_bytes();
    const INPUT_CHANNEL: [u8; 4] = 0xf35a_ec28_u32.to_le_bytes();
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    let mut out = input_channel(body);
    let mut swap = |at: usize, from: [u8; 4], to: [u8; 4]| {
        if out.get(at..at + 4) == Some(&from[..]) {
            out[at..at + 4].copy_from_slice(&to);
        }
    };
    match u32::from_le_bytes(body[..4].try_into().unwrap()) {
        // flags, channel, user
        functions::channels::EditAdmin::CONSTRUCTOR_ID => {
            swap(8, INPUT_PEER_CHANNEL, INPUT_CHANNEL);
            swap(28, INPUT_PEER_USER, INPUT_USER);
        }
        // flags, chat id, user
        functions::messages::DeleteChatUser::CONSTRUCTOR_ID => {
            swap(16, INPUT_PEER_USER, INPUT_USER)
        }
        _ => {}
    }
    out
}

fn member(m: &ChatMember) -> Value {
    let status = match m.status {
        ChatMemberStatus::Owner => "OWNER",
        ChatMemberStatus::Administrator => "ADMINISTRATOR",
        ChatMemberStatus::Member => "MEMBER",
        ChatMemberStatus::Restricted => "RESTRICTED",
        ChatMemberStatus::Left => "LEFT",
        ChatMemberStatus::Banned => "BANNED",
        _ => unreachable!("a variant this test doesn't know"),
    };
    json!([
        status,
        m.user.as_ref().map(|u| u.id),
        m.custom_title,
        m.can_be_edited,
        m.joined_date
    ])
}

fn error(e: ClientError) -> Value {
    match (rpc_error(&e), &e) {
        (Some(r), _) => json!({"error": r.id}),
        (None, ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        _ => panic!("{e}"),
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
    let dir = WorkDir::new("chat-member-methods-golden");
    let client = started(&server, &dir).await;
    // resolve_peer's peers in the generator: users (access hash 7 * id) and
    // the supergroup (access hash 4).
    client
        .fetch_peers(
            &[
                raw_user(7, "Alice", None, false),
                raw_user(8, "Bob", None, false),
                raw_user(99, "Stranger", None, false),
            ],
            &[supergroup()],
        )
        .unwrap();
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("vectors/pyrofork_chat_member_methods.json")).unwrap();
    let members = |r: Result<Vec<ChatMember>, ClientError>| match r {
        Ok(list) => json!({"members": list.iter().map(member).collect::<Vec<_>>()}),
        Err(e) => error(e),
    };
    let one = |r: Result<ChatMember, ClientError>| match r {
        Ok(m) => json!({"member": member(&m)}),
        Err(e) => error(e),
    };
    let value = |r: Result<bool, ClientError>| match r {
        Ok(b) => json!({"value": b}),
        Err(e) => error(e),
    };
    let filtered = |filter: ChatMembersFilter| GetChatMembersOptions {
        filter,
        ..GetChatMembersOptions::default()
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
        let banned = |r: Result<Option<pyrorust::types::Message>, ClientError>| match r {
            Ok(Some(m)) => json!({"message": m.id}),
            Ok(None) => json!({"value": true}),
            Err(e) => error(e),
        };
        let got = match name {
            "ban supergroup" => banned(client.ban_chat_member(SUPERGROUP, 7, 0, false).await),
            "ban supergroup until" => banned(
                client
                    .ban_chat_member(SUPERGROUP, 7, 1_700_000_060, false)
                    .await,
            ),
            "ban group" => banned(client.ban_chat_member(GROUP, 7, 0, true).await),
            "unban" => value(client.unban_chat_member(SUPERGROUP, 7).await),
            "promote default" => value(client.promote_chat_member(SUPERGROUP, 8, None, None).await),
            "promote" => {
                let privileges = ChatPrivileges {
                    can_manage_chat: false,
                    can_delete_messages: true,
                    can_restrict_members: true,
                    can_promote_members: true,
                    is_anonymous: true,
                    can_manage_tags: true,
                    can_send_welcome_messages: true,
                    can_edit_chat_list: true,
                    ..ChatPrivileges::default()
                };
                value(
                    client
                        .promote_chat_member(SUPERGROUP, 8, Some(privileges), Some("boss"))
                        .await,
                )
            }
            "promote empty title" => value(
                client
                    .promote_chat_member(SUPERGROUP, 8, None, Some(""))
                    .await,
            ),
            "title owner" => value(client.set_administrator_title(SUPERGROUP, 8, "chief").await),
            "title admin" => value(client.set_administrator_title(SUPERGROUP, 8, "mod").await),
            "title member" => value(client.set_administrator_title(SUPERGROUP, 7, "x").await),
            "member supergroup" => one(client.get_chat_member(SUPERGROUP, 8).await),
            "member group" => one(client.get_chat_member(GROUP, 8).await),
            "member group self" => one(client.get_chat_member(GROUP, PeerRef::Me).await),
            "member group missing" => one(client.get_chat_member(GROUP, 99).await),
            "members group" => members(
                client
                    .get_chat_members(GROUP, GetChatMembersOptions::default())
                    .await,
            ),
            "members supergroup" => members(
                client
                    .get_chat_members(SUPERGROUP, GetChatMembersOptions::default())
                    .await,
            ),
            "members admins limit" => members(
                client
                    .get_chat_members(
                        SUPERGROUP,
                        GetChatMembersOptions {
                            limit: 1,
                            ..filtered(ChatMembersFilter::Administrators)
                        },
                    )
                    .await,
            ),
            "members banned query" => members(
                client
                    .get_chat_members(
                        SUPERGROUP,
                        GetChatMembersOptions {
                            query: "al".into(),
                            ..filtered(ChatMembersFilter::Banned)
                        },
                    )
                    .await,
            ),
            "members restricted" => members(
                client
                    .get_chat_members(SUPERGROUP, filtered(ChatMembersFilter::Restricted))
                    .await,
            ),
            "members bots" => members(
                client
                    .get_chat_members(SUPERGROUP, filtered(ChatMembersFilter::Bots))
                    .await,
            ),
            "members recent" => members(
                client
                    .get_chat_members(SUPERGROUP, filtered(ChatMembersFilter::Recent))
                    .await,
            ),
            "count group" | "count supergroup" | "count requests" => {
                let chat = if name == "count group" {
                    GROUP
                } else {
                    SUPERGROUP
                };
                match client
                    .get_chat_members_count(chat, name == "count requests")
                    .await
                {
                    Ok(n) => json!({"value": n}),
                    Err(e) => error(e),
                }
            }
            other => panic!("no Rust call for {other}"),
        };
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(got, want, "{name}");
        let sent: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| hex::encode(&r.body))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(normalise(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(sent, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
    assert_eq!(cases.len(), 24);
    client.stop().await;
}
