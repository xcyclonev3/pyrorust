//! `Message.topic` against pyrofork (`gen_message_topic_vectors.py`): the
//! topics of the answers of the methods that read messages, and the topic
//! the client reads once for the messages of a topic from updates (kept
//! until a "topic edited" message, read again after a deleted message, a
//! failed read kept as none), and where each message is for the topic
//! filter, read or not. The requests are byte-identical.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use pyrorust::{filters, GetMessagesOptions, MessageIds, RawUpdate, SendOptions, Update};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{input_channel, responder, started, WorkDir};

const CHAT: i64 = -1_000_000_000_500;

fn read<T: Deserializable>(hex_data: &str) -> T {
    T::from_bytes(&hex::decode(hex_data).unwrap()).unwrap()
}

/// pyrofork's requests, with the inputChannel pyrorust sends (D58).
fn requests(case: &Value) -> Value {
    json!(case["requests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| hex::encode(input_channel(&hex::decode(r.as_str().unwrap()).unwrap())))
        .collect::<Vec<_>>())
}

fn topic(m: &pyrorust::types::Message) -> Value {
    json!(m.topic.as_ref().map(|t| json!([
        t.id,
        (!t.is_deleted).then(|| t.title.clone()),
        t.is_deleted
    ])))
}

/// What the fake server answers to channels.getMessages, in order, and the
/// requests it got.
#[derive(Default)]
struct Answers {
    queue: VecDeque<String>,
    requests: Vec<String>,
}

#[tokio::test]
async fn topics_match_pyrofork() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_message_topics.json")).unwrap();
    let answers: Arc<Mutex<Answers>> = Arc::default();
    let seen = answers.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r| {
            (r.constructor_id() == functions::channels::GetMessages::CONSTRUCTOR_ID).then(|| {
                let mut answers = seen.lock().unwrap();
                answers.requests.push(hex::encode(&r.body));
                // A request pyrofork doesn't send fails the step below.
                let answer = answers
                    .queue
                    .pop_front()
                    .unwrap_or_else(|| "CHANNEL_PRIVATE".into());
                if answer == "CHANNEL_PRIVATE" {
                    vec![Reply::Error(400, answer)]
                } else {
                    vec![Reply::Result(hex::decode(answer).unwrap())]
                }
            })
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("message-topics");
    let client = started(&server, &dir).await;
    let forum: enums::Chat = read(vectors["chats"][0].as_str().unwrap());
    let user: enums::User = read(vectors["users"][0].as_str().unwrap());
    client
        .fetch_peers(std::slice::from_ref(&user), std::slice::from_ref(&forum))
        .unwrap();

    let steps = vectors["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 22);
    let users: HashMap<i64, enums::User> = [(7, user)].into_iter().collect();
    let chats: HashMap<i64, enums::Chat> = [(500, forum)].into_iter().collect();
    for step in steps {
        let name = step["case"].as_str().unwrap();
        let queue: VecDeque<String> = if step["kind"] == "answer" {
            [step["answer"].as_str().unwrap().into()].into()
        } else {
            step["answers"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a.as_str().unwrap().into())
                .collect()
        };
        {
            let mut answers = answers.lock().unwrap();
            answers.requests.clear();
            answers.queue = queue;
        }
        if step["kind"] == "answer" {
            let ids = step["ids"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| i32::try_from(i.as_i64().unwrap()).unwrap())
                .collect();
            let messages = client
                .get_messages(
                    CHAT,
                    MessageIds::Ids(ids),
                    GetMessagesOptions {
                        replies: 0,
                        ..GetMessagesOptions::default()
                    },
                )
                .await
                .unwrap();
            let got: Vec<Value> = messages.iter().map(topic).collect();
            assert_eq!(json!(got), step["topics"], "{name}");
        } else {
            let update = RawUpdate {
                update: read(step["update"].as_str().unwrap()),
                users: users.clone(),
                chats: chats.clone(),
            };
            let Some(Update::NewMessage(m)) = client.parse_update(&update).await else {
                panic!("{name}: no message")
            };
            assert_eq!(topic(&m), step["topic"], "{name}");
            // Where the update says the message is, read or not, and the
            // topic filter of the general topic, topic 10 and both.
            let filters: Vec<bool> = [vec![1], vec![10], vec![1, 10]]
                .into_iter()
                .map(|t| filters::topic(t).check(&m))
                .collect();
            let place = json!([m.is_topic_message, m.message_thread_id, filters]);
            assert_eq!(place, step["where"], "{name}");
        }
        let answers = answers.lock().unwrap();
        assert_eq!(json!(answers.requests), requests(step), "{name}");
        assert!(answers.queue.is_empty(), "{name}: all answers asked");
    }
    client.stop().await;
}

/// pyrofork: a sent message doesn't read its topic, only messages of
/// updates do.
#[tokio::test]
async fn a_sent_message_reads_no_topic() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_message_topics.json")).unwrap();
    let forum: enums::Chat = read(vectors["chats"][0].as_str().unwrap());
    let step = vectors["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["case"] == "first message of a topic")
        .unwrap();
    let update: enums::Update = read(step["update"].as_str().unwrap());
    let sent: enums::Updates = types::Updates {
        updates: vec![update],
        users: vec![],
        chats: vec![forum.clone()],
        date: 1,
        seq: 0,
    }
    .into();
    let reads = Arc::new(Mutex::new(0));
    let counted = reads.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r| {
            if r.constructor_id() == functions::channels::GetMessages::CONSTRUCTOR_ID {
                *counted.lock().unwrap() += 1;
            }
            (r.constructor_id() == functions::messages::SendMessage::CONSTRUCTOR_ID)
                .then(|| vec![Reply::Result(sent.to_bytes())])
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("message-topics-sent");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[], std::slice::from_ref(&forum))
        .unwrap();
    let m = client
        .send_message(CHAT, "hi", SendOptions::default())
        .await
        .unwrap();
    assert_eq!(m.message_thread_id, Some(10));
    assert!(m.topic.is_none());
    assert_eq!(*reads.lock().unwrap(), 0, "nothing read");
    client.stop().await;
}

/// pyrofork test_the_topic_filter_in_a_group_without_topics: a message of a
/// supergroup without topics is in no topic, not even the general one.
#[test]
fn a_group_without_topics_has_no_general_topic() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_message_topics.json")).unwrap();
    let enums::Chat::Channel(mut group) = read(vectors["chats"][0].as_str().unwrap()) else {
        panic!("not a channel")
    };
    group.forum = false;
    let id = group.id;
    let user: enums::User = read(vectors["users"][0].as_str().unwrap());
    let step = vectors["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["case"] == "not in a topic")
        .unwrap();
    let enums::Update::UpdateNewChannelMessage(u) = read(step["update"].as_str().unwrap()) else {
        panic!("not a channel message")
    };
    let users: HashMap<i64, enums::User> = [(7, user)].into_iter().collect();
    let chats: HashMap<i64, enums::Chat> =
        [(id, enums::Chat::Channel(group))].into_iter().collect();
    let m = pyrorust::types::Message::from_raw(&u.message, &users, &chats);
    assert!(!m.is_topic_message);
    assert!(!filters::topic([1]).check(&m));
}
