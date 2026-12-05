//! read_chat_history, delete_chat_history, get_scheduled_messages and
//! delete_scheduled_messages, compared byte for byte with every request
//! pyrofork makes and with what it gives
//! (tests/vectors/gen_history_edit_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::Message;
use pyrorust::DeleteChatHistoryOptions;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_000_000_000_400;
const DATE: i32 = 1_700_000_000;

const REQUESTS: [u32; 7] = [
    functions::messages::ReadHistory::CONSTRUCTOR_ID,
    functions::channels::ReadHistory::CONSTRUCTOR_ID,
    functions::messages::DeleteHistory::CONSTRUCTOR_ID,
    functions::channels::DeleteHistory::CONSTRUCTOR_ID,
    functions::messages::GetScheduledMessages::CONSTRUCTOR_ID,
    functions::messages::DeleteScheduledMessages::CONSTRUCTOR_ID,
    functions::messages::GetMessages::CONSTRUCTOR_ID,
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
    c.title = "Super".into();
    enums::Chat::Channel(c)
}

/// pyrofork's inputPeerChannel in channels.readHistory's InputChannel (D47,
/// same fields, other constructor id).
fn normalise(body: &[u8]) -> Vec<u8> {
    let mut out = body.to_vec();
    if body[..4] == functions::channels::ReadHistory::CONSTRUCTOR_ID.to_le_bytes()
        && body[4..8] == 0x27bc_bbfc_u32.to_le_bytes()
    {
        out[4..8].copy_from_slice(&0xf35a_ec28_u32.to_le_bytes());
    }
    out
}

fn messages(list: Vec<Message>) -> Value {
    json!({"messages": list.iter().map(|m| json!([
        m.id,
        m.chat.as_ref().map(|c| c.id),
        m.text,
        m.scheduled,
        m.reply_to_message_id,
        m.reply_to_message.as_ref().map(|r| json!([r.id, r.text, r.empty])),
    ])).collect::<Vec<_>>()})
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
    let dir = WorkDir::new("history-edit-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(8, "Bob", None, false)], &[channel(400, 4)])
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_history_edit.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 13);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let delete = |chat: i64, options| client.delete_chat_history(chat, options);
        let ids = |r: Vec<i32>| json!({"ids": r});
        let got = match name {
            "read" => json!({"value": client.read_chat_history(8, 0).await.unwrap()}),
            "read up to" => json!({"value": client.read_chat_history(8, 12).await.unwrap()}),
            "read channel" => {
                json!({"value": client.read_chat_history(SUPERGROUP, 30).await.unwrap()})
            }
            "delete" => {
                json!({"value": delete(8, DeleteChatHistoryOptions::default()).await.unwrap()})
            }
            "delete every option" => json!({"value": delete(8, DeleteChatHistoryOptions {
                max_id: 9,
                revoke: true,
                just_clear: true,
                min_date: Some(DATE),
                max_date: Some(DATE + 60),
            }).await.unwrap()}),
            "delete channel" => json!({"value": delete(SUPERGROUP, DeleteChatHistoryOptions {
                revoke: true,
                ..DeleteChatHistoryOptions::default()
            }).await.unwrap()}),
            "delete channel up to" => json!({"value": delete(SUPERGROUP, DeleteChatHistoryOptions {
                max_id: 7,
                ..DeleteChatHistoryOptions::default()
            }).await.unwrap()}),
            "get scheduled" => messages(
                client
                    .get_scheduled_messages(8, [5, 6, 7, 9])
                    .await
                    .unwrap(),
            ),
            "get scheduled none" => messages(client.get_scheduled_messages(8, [9]).await.unwrap()),
            "delete scheduled" | "delete scheduled combined" => {
                ids(client.delete_scheduled_messages(8, [5, 6]).await.unwrap())
            }
            "delete scheduled short" | "delete scheduled too long" => {
                ids(client.delete_scheduled_messages(8, [5]).await.unwrap())
            }
            other => panic!("unknown case {other}"),
        };
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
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
            .map(|r| hex::encode(normalise(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}
