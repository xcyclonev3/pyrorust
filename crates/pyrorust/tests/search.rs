//! search_messages and search_messages_count, every MessagesFilter
//! included, compared byte for byte with every request pyrofork makes and
//! with what it gives (tests/vectors/gen_search_vectors.py). The fake
//! server gives pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::MessagesFilter;
use pyrorust::{PeerRef, SearchMessagesOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_000_000_000_400;

const REQUESTS: [u32; 1] = [functions::messages::Search::CONSTRUCTOR_ID];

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

fn filter(name: &str) -> MessagesFilter {
    match name {
        "EMPTY" => MessagesFilter::Empty,
        "PHOTO" => MessagesFilter::Photo,
        "VIDEO" => MessagesFilter::Video,
        "PHOTO_VIDEO" => MessagesFilter::PhotoVideo,
        "DOCUMENT" => MessagesFilter::Document,
        "URL" => MessagesFilter::Url,
        "ANIMATION" => MessagesFilter::Animation,
        "VOICE_NOTE" => MessagesFilter::VoiceNote,
        "VIDEO_NOTE" => MessagesFilter::VideoNote,
        "AUDIO_VIDEO_NOTE" => MessagesFilter::AudioVideoNote,
        "AUDIO" => MessagesFilter::Audio,
        "CHAT_PHOTO" => MessagesFilter::ChatPhoto,
        "PHONE_CALL" => MessagesFilter::PhoneCall,
        "MENTION" => MessagesFilter::Mention,
        "LOCATION" => MessagesFilter::Location,
        "CONTACT" => MessagesFilter::Contact,
        "PINNED" => MessagesFilter::Pinned,
        "POLL" => MessagesFilter::Poll,
        other => panic!("unknown filter {other}"),
    }
}

/// The chat and options of a case.
fn call(name: &str) -> (i64, SearchMessagesOptions) {
    let o = SearchMessagesOptions::default();
    let hi = SearchMessagesOptions {
        query: "hi".into(),
        ..o.clone()
    };
    let in_topic = SearchMessagesOptions {
        query: "x".into(),
        from_user: Some(PeerRef::from(9)),
        thread_id: Some(4),
        ..o.clone()
    };
    match name {
        "search" => (8, hi),
        // pyrofork's search_messages_count has no offset nor limit.
        "count" => (
            8,
            SearchMessagesOptions {
                offset: 5,
                limit: 3,
                ..hi
            },
        ),
        "search limit" => (8, SearchMessagesOptions { limit: 2, ..hi }),
        "search pages" | "count all" | "count not modified" => (8, o),
        "search limit over a page" => (8, SearchMessagesOptions { limit: 150, ..o }),
        "search every option" => (
            SUPERGROUP,
            SearchMessagesOptions {
                offset: 5,
                filter: MessagesFilter::Photo,
                limit: 3,
                ..in_topic
            },
        ),
        "search nothing" => (
            8,
            SearchMessagesOptions {
                query: "none".into(),
                ..o
            },
        ),
        "count channel" => (SUPERGROUP, in_topic),
        _ => match name.strip_prefix("filter ") {
            Some(f) => (
                8,
                SearchMessagesOptions {
                    filter: filter(f),
                    ..o
                },
            ),
            None => panic!("unknown case {name}"),
        },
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
    let dir = WorkDir::new("search-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[
                raw_user(8, "Bob", None, false),
                raw_user(9, "Carol", None, false),
            ],
            &[channel(400, 4)],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_search.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 28);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let (chat, options) = call(name);
        let got = if name.starts_with("search") {
            let messages = client.search_messages(chat, options).await.unwrap();
            json!({"messages": messages.iter().map(|m| json!([
                m.id,
                m.chat.as_ref().map(|c| c.id),
                m.text,
            ])).collect::<Vec<_>>()})
        } else {
            json!({"value": client.search_messages_count(chat, options).await.unwrap()})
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
