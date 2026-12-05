//! get_chat_history and get_chat_history_count, compared byte for byte with
//! every request pyrofork makes and with what it gives
//! (tests/vectors/gen_history_vectors.py). The fake server gives pyrofork's
//! answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::Message;
use pyrorust::GetChatHistoryOptions;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_000_000_000_400;

const REQUESTS: [u32; 1] = [functions::messages::GetHistory::CONSTRUCTOR_ID];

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

fn messages(list: Vec<Message>) -> Value {
    json!({"messages": list.iter().map(|m| json!([
        m.id,
        m.chat.as_ref().map(|c| c.id),
        m.text,
        m.empty,
        m.service.is_some(),
        m.reply_to_message_id,
        m.reactions.as_ref().map(|r| json!([
            r.reactions.iter().map(|x| json!([
                format!("{:?}", x.kind).to_uppercase(),
                x.emoji,
                x.count,
                x.chosen_order,
            ])).collect::<Vec<_>>(),
            r.top_reactors.iter().map(|t| json!([
                t.amount,
                t.from_user.as_ref().map(|u| u.id),
            ])).collect::<Vec<_>>(),
        ])),
    ])).collect::<Vec<_>>()})
}

fn options(name: &str) -> GetChatHistoryOptions {
    let limit = match name {
        "limit" => 2,
        "reactions" => 1,
        "limit across pages" | "every option" => 4,
        "limit over a page" => 150,
        _ => 0,
    };
    if name == "every option" {
        return GetChatHistoryOptions {
            limit,
            offset: -5,
            offset_id: 10,
            offset_date: 1_700_000_000,
            min_id: 2,
            max_id: 50,
            reverse: true,
        };
    }
    GetChatHistoryOptions {
        limit,
        ..GetChatHistoryOptions::default()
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
    let dir = WorkDir::new("history-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(8, "Bob", None, false)], &[channel(400, 4)])
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_history.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 14);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let chat = if name.contains("channel") {
            SUPERGROUP
        } else {
            8
        };
        let got = if name.starts_with("count") {
            json!({"value": client.get_chat_history_count(chat).await.unwrap()})
        } else {
            messages(client.get_chat_history(chat, options(name)).await.unwrap())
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
            .map(|r| r.as_str().unwrap().to_string())
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}
