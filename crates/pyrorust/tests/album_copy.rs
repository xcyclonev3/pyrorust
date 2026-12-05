//! Copies of albums, the copy_media_group scenarios of pyrofork
//! tests/test_feature_media.py: every kind of formatting of an original
//! caption and its UTF-16 offsets, text mentions known, unreachable or asked
//! for at once, errors that are not hidden, original captions not parsed,
//! new captions replacing them and following the parse mode, and the
//! caption position. Compared byte for byte with every request pyrofork
//! makes (tests/vectors/gen_album_copy_vectors.py): the fake server gives
//! pyrofork's answers, its errors among them, in order, to a client with a
//! new storage for each copy.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use pyrorust::parser::ParseMode;
use pyrorust::{CopyMediaGroupOptions, GroupCaptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{responder, started, WorkDir};

const CHAT: i64 = -1_000_000_000_123;

/// The constructor of a request.
fn constructor(hex_str: &str) -> u32 {
    let bytes = hex::decode(&hex_str[..8]).unwrap();
    u32::from_le_bytes(bytes.try_into().unwrap())
}

/// The request, with the random ids of messages.sendMultiMedia set to 0 as
/// in the vectors, the users of users.getUsers in order; and pyrofork's inputPeerChannel in channels.getMessages
/// and inputPeerUser in text mentions, where pyrorust sends the inputChannel
/// and inputUser the schema wants (D47, D57).
fn normalise(body: &[u8]) -> String {
    let body = &common::input_users(body)[..];
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id == functions::users::GetUsers::CONSTRUCTOR_ID {
        // The users asked for, in pyrofork's Python set order or in
        // pyrorust's ascending order: the same users.
        let mut q = functions::users::GetUsers::from_bytes(body).unwrap();
        q.id.sort_by_key(|u| match u {
            enums::InputUser::InputUser(u) => u.user_id,
            other => panic!("{other:?}"),
        });
        return hex::encode(q.to_bytes());
    }
    if id == functions::messages::SendMultiMedia::CONSTRUCTOR_ID {
        let mut q = functions::messages::SendMultiMedia::from_bytes(body).unwrap();
        for media in &mut q.multi_media {
            let enums::InputSingleMedia::InputSingleMedia(m) = media;
            m.random_id = 0;
        }
        return hex::encode(q.to_bytes());
    }
    hex::encode(common::input_channel(body))
}

fn parse_mode(name: &str) -> ParseMode {
    match name {
        "DEFAULT" => ParseMode::Default,
        "HTML" => ParseMode::Html,
        "MARKDOWN" => ParseMode::Markdown,
        "DISABLED" => ParseMode::Disabled,
        other => panic!("unknown parse mode {other}"),
    }
}

fn options(o: &Value) -> CopyMediaGroupOptions {
    let captions = match &o["captions"] {
        Value::Null => None,
        Value::String(first) => Some(GroupCaptions::First(first.clone())),
        Value::Array(each) => Some(GroupCaptions::Each(
            each.iter().map(|c| c.as_str().map(String::from)).collect(),
        )),
        other => panic!("captions {other}"),
    };
    CopyMediaGroupOptions {
        captions,
        parse_mode: o["parse_mode"].as_str().map(parse_mode),
        invert_media: o["invert_media"].as_bool(),
        ..CopyMediaGroupOptions::default()
    }
}

#[tokio::test]
async fn album_copies_match_pyrofork() {
    let v: Value = serde_json::from_str(include_str!("vectors/pyrofork_album_copy.json")).unwrap();
    let cases = v["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 25);
    let requests: HashSet<u32> = cases
        .iter()
        .flat_map(|c| c["requests"].as_array().unwrap())
        .map(|r| constructor(r.as_str().unwrap()))
        .collect();
    let queue: Arc<Mutex<VecDeque<Value>>> = Arc::default();
    let answers = queue.clone();
    let known = requests.clone();
    // Off while a client starts (its users.getUsers is its own).
    let armed = Arc::new(AtomicBool::new(false));
    let on = armed.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if !on.load(Ordering::SeqCst) || !known.contains(&id) {
            return None;
        }
        Some(vec![match answers.lock().unwrap().pop_front() {
            Some(Value::String(answer)) => Reply::Result(hex::decode(answer).unwrap()),
            Some(Value::Array(error)) => Reply::Error(
                error[0].as_i64().unwrap() as i32,
                error[1].as_str().unwrap().into(),
            ),
            // A request pyrofork doesn't make fails instead of waiting.
            _ => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    for case in cases {
        let name = case["case"].as_str().unwrap();
        let dir = WorkDir::new(&format!("album-copy-{}", name.replace(' ', "-")));
        armed.store(false, Ordering::SeqCst);
        let client = started(&server, &dir).await;
        armed.store(true, Ordering::SeqCst);
        let mut users = Vec::new();
        let mut chats = Vec::new();
        for peer in case["peers"].as_array().unwrap() {
            let bytes = hex::decode(peer.as_str().unwrap()).unwrap();
            match enums::User::from_bytes(&bytes) {
                Ok(u) => users.push(u),
                Err(_) => chats.push(enums::Chat::from_bytes(&bytes).unwrap()),
            }
        }
        client.fetch_peers(&users, &chats).unwrap();
        *queue.lock().unwrap() = case["answers"].as_array().unwrap().clone().into();
        let before = server.requests().len();
        let got = match client
            .copy_media_group(CHAT, CHAT, 1, options(&case["options"]))
            .await
        {
            Ok(_) => json!("ok"),
            Err(e) => json!(["error", e.rpc().map(|r| r.code)]),
        };
        assert_eq!(got, case["got"], "{name}");
        let sent: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| requests.contains(&r.constructor_id()))
            .map(|r| normalise(&r.body))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| normalise(&hex::decode(r.as_str().unwrap()).unwrap()))
            .collect();
        assert_eq!(sent, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
        client.stop().await;
    }
}
