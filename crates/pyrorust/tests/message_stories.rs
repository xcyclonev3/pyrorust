//! The stories of messages (pyrofork `MessageStory._parse`), compared byte
//! for byte with every request pyrofork makes to read them with
//! get_messages, by a bot and by a user, and field by field with what it
//! reads (tests/vectors/gen_message_story_vectors.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod story_json;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use pyrorust::types::Message;
use pyrorust::{Client, GetMessagesOptions, MessageIds};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{functions, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{raw_user, responder, WorkDir};
use story_json::{chat, client, floats, is_get_me, normalise, story, user};

const REQUESTS: [u32; 7] = [
    functions::messages::GetMessages::CONSTRUCTOR_ID,
    functions::channels::GetMessages::CONSTRUCTOR_ID,
    functions::stories::GetStoriesByID::CONSTRUCTOR_ID,
    functions::users::GetUsers::CONSTRUCTOR_ID,
    functions::channels::GetChannels::CONSTRUCTOR_ID,
    functions::channels::GetFullChannel::CONSTRUCTOR_ID,
    functions::messages::GetFullChat::CONSTRUCTOR_ID,
];

fn described(m: &Message) -> Value {
    let media = m.media.map(|t| format!("{t:?}").to_uppercase());
    let s = m.story.as_ref().map(|s| match &s.story {
        Some(item) => story(item),
        None => json!([
            "MessageStory",
            user(s.from_user.as_ref()),
            chat(s.sender_chat.as_ref()),
            s.story_id
        ]),
    });
    json!([m.id, media, s])
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let as_user = Arc::new(AtomicBool::new(false));
    let (answers, user_mode) = (queue.clone(), as_user.clone());
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if is_get_me(r) {
            // The account: a user from the second client on.
            return user_mode.load(Ordering::SeqCst).then(|| {
                vec![Reply::Result(
                    vec![raw_user(7000, "Me", None, false)].to_bytes(),
                )]
            });
        }
        if !REQUESTS.contains(&id) {
            return None;
        }
        Some(vec![match answers.lock().unwrap().pop_front() {
            Some(answer) => match answer.strip_prefix("error:") {
                Some(error) => {
                    let (code, name) = error.split_once(':').unwrap();
                    Reply::Error(code.parse().unwrap(), name.into())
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
    let (bot_dir, user_dir) = (
        WorkDir::new("message-stories-bot"),
        WorkDir::new("message-stories-user"),
    );
    let bot = client(&server, &bot_dir).await;
    as_user.store(true, Ordering::SeqCst);
    let account: Client = client(&server, &user_dir).await;
    assert!(!account.me().unwrap().is_bot);
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_message_stories.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 10);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        let client = if case["bot"].as_bool().unwrap() {
            &bot
        } else {
            &account
        };
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let (chat, ids) = match name {
            "two messages" => (-1_000_000_000_400, vec![40, 41]),
            _ => (8, vec![40]),
        };
        let messages = client
            .get_messages(chat, MessageIds::Ids(ids), GetMessagesOptions::default())
            .await
            .unwrap();
        let got: Vec<Value> = messages.iter().map(described).collect();
        assert_eq!(
            floats(json!(got)),
            floats(case["messages"].clone()),
            "{name}"
        );
        let requests: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()) && !is_get_me(r))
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

/// The story of a message in an update is read too (pyrofork parses update
/// messages with `Message._parse`).
#[tokio::test]
async fn updates_read_their_story() {
    use pyrorust::dispatcher::{RawUpdate, Update};
    use pyrorust_tl::{enums, types};
    use std::collections::HashMap;

    let serve = responder(move |r: &ReceivedRequest| {
        (r.constructor_id() == functions::users::GetUsers::CONSTRUCTOR_ID && !is_get_me(r)).then(
            || {
                vec![Reply::Result(
                    vec![raw_user(9, "Cid", None, false)].to_bytes(),
                )]
            },
        )
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("message-stories-update");
    let client = client(&server, &dir).await;
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_message_stories.json")).unwrap();
    // The message of "user unknown": a story of user 9, who isn't in it.
    let case = vectors["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["case"] == "user unknown")
        .unwrap();
    let answer = hex::decode(case["answers"][0].as_str().unwrap()).unwrap();
    let enums::messages::Messages::Messages(answer) =
        pyrorust_tl::Deserializable::from_bytes(&answer).unwrap()
    else {
        panic!("not messages")
    };
    let message = answer.messages[0].clone();
    let raw = RawUpdate {
        update: types::UpdateNewMessage {
            message,
            pts: 1,
            pts_count: 1,
        }
        .into(),
        users: HashMap::from([(8, raw_user(8, "Bob", None, false))]),
        chats: HashMap::new(),
    };
    let Some(Update::NewMessage(m)) = client.parse_update(&raw).await else {
        panic!("no message")
    };
    let story = m.story.unwrap();
    assert_eq!(
        (story.from_user.map(|u| u.first_name), story.story_id),
        (Some(Some("Cid".to_string())), 5)
    );
}

/// The story a message of an update replies to (pyrofork `reply_to_story`):
/// read with get_stories by a bot or a user, none when it can't be.
#[tokio::test]
async fn replied_stories_match_pyrofork() {
    use pyrorust::dispatcher::{RawUpdate, Update};
    use std::collections::HashMap;

    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let as_user = Arc::new(AtomicBool::new(false));
    let (answers, user_mode) = (queue.clone(), as_user.clone());
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if is_get_me(r) {
            return user_mode.load(Ordering::SeqCst).then(|| {
                vec![Reply::Result(
                    vec![raw_user(7000, "Me", None, false)].to_bytes(),
                )]
            });
        }
        if !REQUESTS.contains(&id) {
            return None;
        }
        Some(vec![match answers.lock().unwrap().pop_front() {
            Some(answer) => match answer.strip_prefix("error:") {
                Some(error) => {
                    let (code, name) = error.split_once(':').unwrap();
                    Reply::Error(code.parse().unwrap(), name.into())
                }
                None => Reply::Result(hex::decode(answer).unwrap()),
            },
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let (bot_dir, user_dir) = (
        WorkDir::new("replied-stories-bot"),
        WorkDir::new("replied-stories-user"),
    );
    let bot = client(&server, &bot_dir).await;
    as_user.store(true, Ordering::SeqCst);
    let account: Client = client(&server, &user_dir).await;
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_message_stories.json")).unwrap();
    let cases = vectors["replies"].as_array().unwrap();
    assert_eq!(cases.len(), 5);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        let client = if case["bot"].as_bool().unwrap() {
            &bot
        } else {
            &account
        };
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let raw = RawUpdate {
            update: pyrorust_tl::Deserializable::from_bytes(
                &hex::decode(case["update"].as_str().unwrap()).unwrap(),
            )
            .unwrap(),
            users: HashMap::from([(8, raw_user(8, "Bob", None, false))]),
            chats: HashMap::new(),
        };
        let Some(Update::NewMessage(m)) = client.parse_update(&raw).await else {
            panic!("{name}: no message")
        };
        let got = json!(m.reply_to_story.as_deref().map(story));
        assert_eq!(floats(got), floats(case["story"].clone()), "{name}");
        let requests: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()) && !is_get_me(r))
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
