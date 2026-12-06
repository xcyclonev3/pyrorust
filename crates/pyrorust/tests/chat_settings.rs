//! The chat settings methods (pyrofork set_chat_title, set_chat_description,
//! delete_chat_photo, leave_chat, join_chat, pin_chat_message,
//! unpin_chat_message, unpin_all_chat_messages, set_slow_mode,
//! set_chat_protected_content, mark_chat_unread, set_chat_username,
//! archive_chats, unarchive_chats, delete_channel, delete_supergroup,
//! set_chat_join_by_request, update_color), compared byte for byte with every request
//! pyrofork makes and with what it returns. The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{Chat, ChatType, Message, ProfileColor, ReplyColor};
use pyrorust::{rpc_error, ClientError, PeerRef};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, input_channel, raw_user, responder, started, WorkDir};

const GROUP: i64 = -300;
const SUPERGROUP: i64 = -1_000_000_000_400;
const LINK: &str = "https://t.me/joinchat/XyZ-9";

/// The requests of these methods, answered from the vectors.
const REQUESTS: [u32; 23] = [
    functions::messages::EditChatTitle::CONSTRUCTOR_ID,
    functions::channels::EditTitle::CONSTRUCTOR_ID,
    functions::messages::EditChatAbout::CONSTRUCTOR_ID,
    functions::messages::EditChatPhoto::CONSTRUCTOR_ID,
    functions::channels::EditPhoto::CONSTRUCTOR_ID,
    functions::channels::LeaveChannel::CONSTRUCTOR_ID,
    functions::messages::DeleteChatUser::CONSTRUCTOR_ID,
    functions::messages::DeleteHistory::CONSTRUCTOR_ID,
    functions::messages::ImportChatInvite::CONSTRUCTOR_ID,
    functions::channels::JoinChannel::CONSTRUCTOR_ID,
    functions::InvokeWithBusinessConnection::<functions::messages::UpdatePinnedMessage>::CONSTRUCTOR_ID,
    functions::messages::UpdatePinnedMessage::CONSTRUCTOR_ID,
    functions::channels::GetMessages::CONSTRUCTOR_ID,
    functions::messages::UnpinAllMessages::CONSTRUCTOR_ID,
    functions::channels::ToggleSlowMode::CONSTRUCTOR_ID,
    functions::messages::ToggleNoForwards::CONSTRUCTOR_ID,
    functions::messages::MarkDialogUnread::CONSTRUCTOR_ID,
    functions::channels::UpdateUsername::CONSTRUCTOR_ID,
    functions::folders::EditPeerFolders::CONSTRUCTOR_ID,
    functions::channels::DeleteChannel::CONSTRUCTOR_ID,
    functions::channels::ToggleJoinRequest::CONSTRUCTOR_ID,
    functions::account::UpdateColor::CONSTRUCTOR_ID,
    functions::channels::UpdateColor::CONSTRUCTOR_ID,
];

/// pyrofork sends `resolve_peer`'s InputPeerChannel / InputPeerUser where the
/// schema wants an InputChannel / InputUser, and an InputPeer where
/// messages.markDialogUnread wants an InputDialogPeer; pyrorust sends
/// what the schema wants.
fn normalise(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_CHANNEL: [u8; 4] = 0x27bc_bbfc_u32.to_le_bytes();
    const INPUT_CHANNEL: [u8; 4] = 0xf35a_ec28_u32.to_le_bytes();
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    const INPUT_DIALOG_PEER: [u8; 4] = 0xfcaa_feb7_u32.to_le_bytes();
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    // channels.* requests whose first field is the channel.
    let mut out = if [
        functions::channels::EditTitle::CONSTRUCTOR_ID,
        functions::channels::EditPhoto::CONSTRUCTOR_ID,
        functions::channels::LeaveChannel::CONSTRUCTOR_ID,
        functions::channels::JoinChannel::CONSTRUCTOR_ID,
        functions::channels::GetMessages::CONSTRUCTOR_ID,
        functions::channels::ToggleSlowMode::CONSTRUCTOR_ID,
        functions::channels::UpdateUsername::CONSTRUCTOR_ID,
        functions::channels::DeleteChannel::CONSTRUCTOR_ID,
    ]
    .contains(&id)
    {
        input_channel(body)
    } else {
        body.to_vec()
    };
    match id {
        // flags, channel, enabled, guard bot
        functions::channels::ToggleJoinRequest::CONSTRUCTOR_ID => {
            if out[8..12] == INPUT_PEER_CHANNEL {
                out[8..12].copy_from_slice(&INPUT_CHANNEL);
            }
            if out.get(32..36) == Some(&INPUT_PEER_USER[..]) {
                out[32..36].copy_from_slice(&INPUT_USER);
            }
        }
        // flags, channel
        functions::channels::UpdateColor::CONSTRUCTOR_ID => {
            if out[8..12] == INPUT_PEER_CHANNEL {
                out[8..12].copy_from_slice(&INPUT_CHANNEL);
            }
        }
        // flags, peer
        functions::messages::MarkDialogUnread::CONSTRUCTOR_ID => {
            out.splice(8..8, INPUT_DIALOG_PEER);
        }
        _ => {}
    }
    out
}

fn chat(c: &Chat) -> Value {
    let kind = match c.kind {
        ChatType::Group => "GROUP",
        ChatType::Supergroup => "SUPERGROUP",
        other => panic!("{other:?}"),
    };
    json!({"chat": [c.id, kind, c.title]})
}

fn error(e: ClientError) -> Value {
    if let Some(r) = rpc_error(&e) {
        return json!({"error": r.id});
    }
    match e {
        ClientError::InvalidArgument(_) => json!({"error": "ValueError"}),
        ClientError::GuardBotApprovalRequired {
            bot_id,
            query_id,
            bot,
        } => json!({
            "error": "GuardBotApprovalRequired",
            "guard": [bot_id, query_id, bot.map(|b| b.id)]
        }),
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
        if id == functions::account::GetBotBusinessConnection::CONSTRUCTOR_ID {
            // The data center of the business connection (pyrorust asks for
            // it; it's the test server's).
            let connection = types::BotBusinessConnection {
                disabled: false,
                connection_id: "conn".into(),
                user_id: 4242,
                dc_id: 2,
                date: 1_700_000_000,
                rights: None,
            };
            let update: enums::Update = types::UpdateBotBusinessConnect {
                connection: connection.into(),
                qts: 1,
            }
            .into();
            return Some(vec![Reply::Result(
                common::updates(vec![update], vec![]).to_bytes(),
            )]);
        }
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
    let dir = WorkDir::new("chat-settings-golden");
    let client = started(&server, &dir).await;
    // resolve_peer's peers in the generator: users (access hash 7 * id) and
    // the supergroup.
    client
        .fetch_peers(
            &[
                raw_user(7, "Alice", None, false),
                raw_user(8, "Guard", None, true),
            ],
            &[supergroup()],
        )
        .unwrap();
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("vectors/pyrofork_chat_settings.json")).unwrap();
    let value = |r: Result<bool, ClientError>| match r {
        Ok(b) => json!({"value": b}),
        Err(e) => error(e),
    };
    let none = |r: Result<(), ClientError>| match r {
        Ok(()) => json!({"value": null}),
        Err(e) => error(e),
    };
    let joined = |r: Result<Chat, ClientError>| match r {
        Ok(c) => chat(&c),
        Err(e) => error(e),
    };
    let pinned = |r: Result<Option<Message>, ClientError>| match r {
        Ok(Some(m)) => json!({"message": [
            m.id,
            m.business_connection_id,
            m.pinned_message.as_ref().map(|p| p.id)
        ]}),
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
        let got = match name {
            "title group" => value(client.set_chat_title(GROUP, "New").await),
            "title supergroup" => value(client.set_chat_title(SUPERGROUP, "New").await),
            "title user" => value(client.set_chat_title(7, "New").await),
            "description" => value(client.set_chat_description(SUPERGROUP, "About").await),
            "description group" => value(client.set_chat_description(GROUP, "").await),
            "description user" => value(client.set_chat_description(7, "About").await),
            "delete photo group" => value(client.delete_chat_photo(GROUP).await),
            "delete photo supergroup" => value(client.delete_chat_photo(SUPERGROUP).await),
            "delete photo user" => value(client.delete_chat_photo(7).await),
            "leave supergroup" => none(client.leave_chat(SUPERGROUP, false).await),
            "leave group" => none(client.leave_chat(GROUP, false).await),
            "leave group delete" => none(client.leave_chat(GROUP, true).await),
            "leave user" => none(client.leave_chat(7, false).await),
            "join link" | "join link group" => joined(client.join_chat(LINK).await),
            "join channel" | "join guard bot" => joined(client.join_chat(SUPERGROUP).await),
            "pin" => pinned(
                client
                    .pin_chat_message(SUPERGROUP, 5, false, false, None)
                    .await,
            ),
            "pin silent both sides" => pinned(
                client
                    .pin_chat_message(SUPERGROUP, 5, true, true, None)
                    .await,
            ),
            "pin business" => pinned(
                client
                    .pin_chat_message(SUPERGROUP, 5, false, false, Some("conn"))
                    .await,
            ),
            "unpin" => value(client.unpin_chat_message(SUPERGROUP, 5, None).await),
            "unpin last business" => {
                value(client.unpin_chat_message(SUPERGROUP, 0, Some("conn")).await)
            }
            "unpin all" => {
                json!({"value": client.unpin_all_chat_messages(SUPERGROUP, None).await.unwrap()})
            }
            "unpin all thread" => {
                json!({"value": client.unpin_all_chat_messages(SUPERGROUP, Some(4)).await.unwrap()})
            }
            "slow mode" => value(client.set_slow_mode(SUPERGROUP, Some(30)).await),
            "slow mode off" => value(client.set_slow_mode(SUPERGROUP, None).await),
            "protected" => value(client.set_chat_protected_content(SUPERGROUP, true).await),
            "unprotected" => value(client.set_chat_protected_content(GROUP, false).await),
            "mark unread" => value(client.mark_chat_unread(SUPERGROUP).await),
            "username" => value(client.set_chat_username(SUPERGROUP, Some("super")).await),
            "username none" => value(client.set_chat_username(SUPERGROUP, None).await),
            "username group" => value(client.set_chat_username(GROUP, Some("x")).await),
            "archive" => value(
                client
                    .archive_chats([PeerRef::Id(SUPERGROUP), PeerRef::Id(7)])
                    .await,
            ),
            "unarchive" => value(client.unarchive_chats([GROUP]).await),
            "delete channel" => value(client.delete_channel(SUPERGROUP).await),
            "delete supergroup" => value(client.delete_supergroup(SUPERGROUP).await),
            "join requests on" => value(
                client
                    .set_chat_join_by_request(SUPERGROUP, true, Some(PeerRef::Id(8)), true)
                    .await,
            ),
            "join requests off" => value(
                client
                    .set_chat_join_by_request(SUPERGROUP, false, Some(PeerRef::Id(8)), false)
                    .await,
            ),
            "join requests no guard" => value(
                client
                    .set_chat_join_by_request(SUPERGROUP, true, None, false)
                    .await,
            ),
            "color me" => value(
                client
                    .update_color("me", ReplyColor::Blue, Some(5_368_324_170_671_202_286))
                    .await,
            ),
            "color me profile" => value(client.update_color("me", ProfileColor::Green, None).await),
            "color me red" => value(client.update_color("me", ReplyColor::Red, None).await),
            "color supergroup" => value(
                client
                    .update_color(SUPERGROUP, ReplyColor::CyanWhiteGreen, Some(42))
                    .await,
            ),
            "color supergroup profile" => value(
                client
                    .update_color(SUPERGROUP, ProfileColor::Pink, None)
                    .await,
            ),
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
    assert_eq!(cases.len(), 44);
    // pyrofork sends channels.updateColor with the user's InputPeerUser, which Telegram refuses;
    // pyrorust refuses it before sending anything.
    let before = server.requests().len();
    assert!(matches!(
        client.update_color(7, ReplyColor::Red, None).await,
        Err(ClientError::InvalidArgument(_))
    ));
    assert_eq!(server.requests().len(), before);
    client.stop().await;
}
