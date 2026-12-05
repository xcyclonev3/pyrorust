//! The forum methods, compared byte for byte with every request pyrofork
//! makes and with what it gives or raises (tests/vectors/gen_forum_vectors.py).
//! The fake server gives pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::ForumTopic;
use pyrorust::ClientError;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, responder, started, WorkDir};

const FORUM: i64 = -1_000_000_000_400;
const REQUESTS: [u32; 5] = [
    functions::messages::EditForumTopic::CONSTRUCTOR_ID,
    functions::messages::CreateForumTopic::CONSTRUCTOR_ID,
    functions::messages::DeleteTopicHistory::CONSTRUCTOR_ID,
    functions::messages::GetForumTopics::CONSTRUCTOR_ID,
    functions::messages::GetForumTopicsByID::CONSTRUCTOR_ID,
];

fn forum() -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = 400;
    c.access_hash = Some(4);
    c.megagroup = true;
    c.forum = true;
    c.title = "Forum".into();
    enums::Chat::Channel(c)
}

/// The random id of messages.createForumTopic of 0.
fn normalise(body: &[u8]) -> Vec<u8> {
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id != functions::messages::CreateForumTopic::CONSTRUCTOR_ID {
        return body.to_vec();
    }
    let mut q = functions::messages::CreateForumTopic::from_bytes(body).unwrap();
    assert_ne!(q.random_id, 0);
    q.random_id = 0;
    pyrorust_tl::Serializable::to_bytes(&q)
}

fn value(r: Result<bool, ClientError>) -> Value {
    json!({"value": r.unwrap()})
}

fn topics(r: Result<Vec<ForumTopic>, ClientError>) -> Value {
    match r {
        Ok(t) => json!({"topics": t.iter().map(|t| json!([
            t.id,
            (!t.is_deleted).then_some(&t.title),
            t.is_deleted,
        ])).collect::<Vec<_>>()}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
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
            Some(answer) => match answer.strip_prefix("error:") {
                Some(error) => {
                    let (code, id) = error.split_once(':').unwrap();
                    Reply::Error(code.parse().unwrap(), id.to_string())
                }
                None => Reply::Result(hex::decode(answer).unwrap()),
            },
            // A request pyrofork doesn't make fails instead of waiting.
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("forums-golden");
    let client = started(&server, &dir).await;
    client.fetch_peers(&[], &[forum()]).unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_forums.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 21);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let got = match name {
            "close" => value(client.close_forum_topic(FORUM, 5).await),
            "reopen" => value(client.reopen_forum_topic(FORUM, 5).await),
            "edit" => value(
                client
                    .edit_forum_topic(FORUM, 5, Some("New"), Some(9))
                    .await,
            ),
            "edit nothing" => value(client.edit_forum_topic(FORUM, 5, None, None).await),
            "close general" => value(client.close_general_topic(FORUM).await),
            "reopen general" => value(client.reopen_general_topic(FORUM).await),
            "edit general" => value(client.edit_general_topic(FORUM, "General!").await),
            "hide general" => value(client.hide_general_topic(FORUM).await),
            "unhide general" => value(client.unhide_general_topic(FORUM).await),
            "create" | "create plain" => {
                let c = if name == "create" {
                    client
                        .create_forum_topic(FORUM, "New", Some(0xFF_D67E), Some(77))
                        .await
                } else {
                    client.create_forum_topic(FORUM, "Plain", None, None).await
                }
                .unwrap();
                json!({"created": [c.id, c.title, c.icon_color, c.custom_emoji_id]})
            }
            "delete" => value(client.delete_forum_topic(FORUM, 5).await),
            "delete fails" => value(client.delete_forum_topic(FORUM, 6).await),
            "topics" | "topics by creation" | "topics deleted only" => {
                topics(client.get_forum_topics(FORUM, 0).await)
            }
            "topics limit" => topics(client.get_forum_topics(FORUM, 2).await),
            "by id" => topics(client.get_forum_topics_by_id(FORUM, &[7, 8]).await),
            "by one id" => topics(client.get_forum_topics_by_id(FORUM, &[7]).await),
            "by no id" => topics(client.get_forum_topics_by_id(FORUM, &[]).await),
            "count" => json!({"count": client.get_forum_topics_count(FORUM).await.unwrap()}),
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
            .map(|r| hex::encode(normalise(&r.body)))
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
