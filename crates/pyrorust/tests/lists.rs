//! Lists read page by page, the scenarios of pyrofork tests/test_lists.py:
//! dialogs, folders, global searches and forum topics, with an odd item at
//! the end of a page, short, empty and repeated pages, peers Telegram doesn't
//! know and chats that can't be opened; then what Telegram sends without its
//! users. Compared byte for byte with every request pyrofork makes and with
//! what it gives (tests/vectors/gen_list_vectors.py): the fake server gives
//! pyrofork's answers, its errors among them, in order, to a client with a
//! new storage for each list.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use pyrorust::dispatcher::{RawUpdate, Update};
use pyrorust::types::{Dialog, Folder, ForumTopic, Message};
use pyrorust::ClientError;
use pyrorust::SearchGlobalOptions;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, Deserializable};
use serde_json::{json, Value};

use common::{responder, started, WorkDir};

fn vectors() -> Value {
    serde_json::from_str(include_str!("vectors/pyrofork_lists.json")).unwrap()
}

fn read<T: Deserializable>(hex_str: &Value) -> T {
    T::from_bytes(&hex::decode(hex_str.as_str().unwrap()).unwrap()).unwrap()
}

/// The constructor of a request.
fn constructor(hex_str: &str) -> u32 {
    let bytes = hex::decode(&hex_str[..8]).unwrap();
    u32::from_le_bytes(bytes.try_into().unwrap())
}

fn dialogs(r: Result<Vec<Dialog>, ClientError>) -> Value {
    json!(r
        .unwrap()
        .iter()
        .map(|d| json!([d.chat.id, d.top_message.as_ref().map(|m| m.id)]))
        .collect::<Vec<_>>())
}

fn found(r: Result<Vec<Message>, ClientError>) -> Value {
    json!(r
        .unwrap()
        .iter()
        .map(|m| json!([m.id, m.empty, m.chat.as_ref().map(|c| c.id)]))
        .collect::<Vec<_>>())
}

fn topics(r: Result<Vec<ForumTopic>, ClientError>) -> Value {
    json!(r.unwrap().iter().map(|t| t.id).collect::<Vec<_>>())
}

fn folders(r: Result<Vec<Folder>, ClientError>) -> Value {
    json!(r
        .unwrap()
        .iter()
        .map(|f| {
            let color = format!("{:?}", f.color);
            // pyrofork's enum names: NoColor -> NO_COLOR.
            let mut name = String::new();
            for (i, ch) in color.chars().enumerate() {
                if ch.is_uppercase() && i > 0 {
                    name.push('_');
                }
                name.push(ch.to_ascii_uppercase());
            }
            json!([
                f.id,
                f.included_chats.iter().map(|c| c.id).collect::<Vec<_>>(),
                name
            ])
        })
        .collect::<Vec<_>>())
}

#[tokio::test]
async fn lists_match_pyrofork() {
    let v = vectors();
    let cases = v["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    // The requests of the lists, answered from the vectors.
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
        let dir = WorkDir::new(&format!("lists-{}", name.replace(' ', "-")));
        armed.store(false, Ordering::SeqCst);
        let client = started(&server, &dir).await;
        armed.store(true, Ordering::SeqCst);
        let peers: Vec<enums::Chat> = case["peers"].as_array().unwrap().iter().map(read).collect();
        client.fetch_peers(&[], &peers).unwrap();
        *queue.lock().unwrap() = case["answers"].as_array().unwrap().clone().into();
        let before = server.requests().len();
        let got = match case["call"].as_str().unwrap() {
            "dialogs" => dialogs(client.get_dialogs(0).await),
            "dialogs limit" => dialogs(client.get_dialogs(2).await),
            "folders" => folders(client.get_folders(None).await),
            "search" => found(
                client
                    .search_global(SearchGlobalOptions {
                        query: "x".into(),
                        ..SearchGlobalOptions::default()
                    })
                    .await,
            ),
            "hashtag" => found(client.search_global_hashtag_messages("#x", 0, 0, 0).await),
            "topics" => topics(client.get_forum_topics(-1_000_000_000_005_i64, 0).await),
            other => panic!("no Rust call for {other}"),
        };
        assert_eq!(got, case["got"], "{name}");
        let sent: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| requests.contains(&r.constructor_id()))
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
        client.stop().await;
    }
}

#[test]
fn what_comes_without_its_users() {
    let v = vectors();
    let parsed = v["parsed"].as_array().unwrap();
    assert_eq!(parsed.len(), 4);
    for case in parsed {
        let name = case["case"].as_str().unwrap();
        let users: HashMap<i64, enums::User> = case["users"]
            .as_array()
            .unwrap()
            .iter()
            .map(|u| {
                let u: enums::User = read(u);
                let enums::User::User(raw) = &u else { panic!() };
                (raw.id, u)
            })
            .collect();
        let chats: HashMap<i64, enums::Chat> = case["chats"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                let c: enums::Chat = read(c);
                let id = match &c {
                    enums::Chat::Chat(x) => x.id,
                    enums::Chat::Channel(x) => x.id,
                    other => panic!("{other:?}"),
                };
                (id, c)
            })
            .collect();
        let got = if name == "member update" {
            let raw = RawUpdate {
                update: read(&case["raw"]),
                users,
                chats,
            };
            let Some(Update::ChatMemberUpdated(u)) = Update::parse(&raw) else {
                panic!("{name}: no member update")
            };
            json!([
                u.chat.id,
                u.from_user.id,
                u.new_chat_member
                    .as_ref()
                    .unwrap()
                    .user
                    .as_ref()
                    .unwrap()
                    .id
            ])
        } else {
            let m = Message::from_raw(&read(&case["raw"]), &users, &chats);
            match name {
                "new members" => json!(m
                    .new_chat_members
                    .unwrap()
                    .iter()
                    .map(|u| json!([u.id, u.first_name]))
                    .collect::<Vec<_>>()),
                _ => json!([
                    m.from_user.as_ref().map(|u| u.id),
                    m.sender_chat.as_ref().map(|c| c.id),
                    m.chat.as_ref().map(|c| c.id)
                ]),
            }
        };
        assert_eq!(got, case["got"], "{name}");
    }
}
