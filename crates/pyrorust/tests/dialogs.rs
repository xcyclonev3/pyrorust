//! The chat list (pyrofork get_dialogs and get_dialogs_count), compared byte
//! for byte with every request pyrofork makes and with the dialogs it gives
//! (tests/vectors/gen_dialog_vectors.py): pages, their offsets, pinned
//! dialogs, drafts, replied top messages and left-out dialogs. The fake
//! server gives pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{ChatType, Dialog, DraftMessage, MessageEntityType};
use pyrorust::ClientError;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

/// The requests of these methods, answered from the vectors.
const REQUESTS: [u32; 3] = [
    functions::messages::GetDialogs::CONSTRUCTOR_ID,
    functions::messages::GetPinnedDialogs::CONSTRUCTOR_ID,
    functions::messages::GetMessages::CONSTRUCTOR_ID,
];

fn kind(t: ChatType) -> &'static str {
    match t {
        ChatType::Private => "PRIVATE",
        ChatType::Group => "GROUP",
        ChatType::Supergroup => "SUPERGROUP",
        ChatType::Channel => "CHANNEL",
        other => panic!("{other:?}"),
    }
}

fn entity(t: MessageEntityType) -> &'static str {
    match t {
        MessageEntityType::Bold => "BOLD",
        other => panic!("{other:?}"),
    }
}

fn draft(d: &DraftMessage) -> Value {
    json!([
        d.date,
        d.text,
        d.entities
            .iter()
            .map(|e| json!([entity(e.kind), e.offset, e.length]))
            .collect::<Vec<_>>(),
        d.reply_to_message_id,
        d.message_thread_id,
        d.disable_web_page_preview,
        d.invert_media,
        d.effect_id
    ])
}

fn dialogs(r: Result<Vec<Dialog>, ClientError>) -> Value {
    let list: Vec<Value> = r
        .unwrap()
        .iter()
        .map(|d| {
            json!([
                d.chat.id,
                kind(d.chat.kind),
                d.chat.title.clone().or_else(|| d.chat.first_name.clone()),
                d.top_message.as_ref().map(|m| json!([
                    m.id,
                    m.text,
                    m.reply_to_message.as_ref().map(|r| r.id)
                ])),
                d.unread_messages_count,
                d.unread_mentions_count,
                d.unread_mark,
                d.is_pinned,
                d.unread_poll_votes_count,
                d.draft.as_ref().map(draft)
            ])
        })
        .collect();
    json!({ "dialogs": list })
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
    let dir = WorkDir::new("dialogs-golden");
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
        serde_json::from_str(include_str!("vectors/pyrofork_dialogs.json")).unwrap();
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
            "limit" => dialogs(client.get_dialogs(1).await),
            "limit across pages" => dialogs(client.get_dialogs(3).await),
            "count" | "count all" => {
                json!({"value": client.get_dialogs_count(false).await.unwrap()})
            }
            "count pinned" => json!({"value": client.get_dialogs_count(true).await.unwrap()}),
            "one page" | "pages" | "same page" | "min user offset" | "channel offset"
            | "user offset" | "not modified" => dialogs(client.get_dialogs(0).await),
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
            .map(|r| r.as_str().unwrap().to_string())
            .collect();
        assert_eq!(sent, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
    assert_eq!(cases.len(), 12);
    client.stop().await;
}
