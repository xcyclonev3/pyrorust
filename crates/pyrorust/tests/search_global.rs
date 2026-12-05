//! search_global, search_global_count, search_global_hashtag_messages and
//! search_global_hashtag_messages_count, compared byte for byte with every
//! request pyrofork makes and with what it gives
//! (tests/vectors/gen_search_global_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{Message, MessagesFilter};
use pyrorust::{ClientError, PeerRef, SearchGlobalOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_000_000_000_400;
const DATE: i32 = 1_700_000_000;

const REQUESTS: [u32; 2] = [
    functions::messages::SearchGlobal::CONSTRUCTOR_ID,
    functions::channels::SearchPosts::CONSTRUCTOR_ID,
];

fn channel(id: i64, access_hash: i64, megagroup: bool) -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = id;
    c.access_hash = Some(access_hash);
    c.megagroup = megagroup;
    c.broadcast = !megagroup;
    c.title = "Chat".into();
    enums::Chat::Channel(c)
}

fn messages(r: Result<Vec<Message>, ClientError>) -> Value {
    match r {
        Ok(list) => json!({"messages": list.iter().map(|m| json!([
            m.id,
            m.chat.as_ref().map(|c| c.id),
            m.text,
        ])).collect::<Vec<_>>()}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

fn count(r: Result<i32, ClientError>) -> Value {
    match r {
        Ok(value) => json!({"value": value}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

fn options(name: &str) -> SearchGlobalOptions {
    let o = SearchGlobalOptions::default();
    let hi = SearchGlobalOptions {
        query: "hi".into(),
        ..o.clone()
    };
    match name {
        "all at once" | "pages" | "count" => hi,
        "limit" => SearchGlobalOptions { limit: 3, ..o },
        "limit over a page" => SearchGlobalOptions { limit: 150, ..o },
        "groups only" => SearchGlobalOptions {
            groups_only: true,
            limit: 1,
            ..o
        },
        "every option" => SearchGlobalOptions {
            query: "x".into(),
            filter: MessagesFilter::Video,
            channels_only: true,
            groups_only: false,
            users_only: true,
            limit: 1,
            community: Some(PeerRef::from(SUPERGROUP)),
        },
        "count every option" => SearchGlobalOptions {
            query: "x".into(),
            filter: MessagesFilter::Pinned,
            channels_only: true,
            groups_only: false,
            users_only: true,
            // pyrofork's count has no limit.
            limit: 7,
            community: Some(PeerRef::from(SUPERGROUP)),
        },
        "community not a channel" | "count community not a channel" => SearchGlobalOptions {
            community: Some(PeerRef::from(8)),
            ..o
        },
        _ => o,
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
    let dir = WorkDir::new("search-global-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[
                raw_user(8, "Bob", None, false),
                raw_user(9, "Carol", None, false),
            ],
            &[channel(400, 4, true), channel(401, 4, false)],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_search_global.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 20);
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
            "hashtag" => messages(
                client
                    .search_global_hashtag_messages("news", 5, DATE, 0)
                    .await,
            ),
            "hashtag limit" => {
                messages(client.search_global_hashtag_messages("news", 0, 0, 2).await)
            }
            "hashtag all at once" => {
                messages(client.search_global_hashtag_messages("", 0, 0, 0).await)
            }
            "hashtag count" => count(client.search_global_hashtag_messages_count("news").await),
            "hashtag count empty" => count(client.search_global_hashtag_messages_count("").await),
            n if n.starts_with("count") => count(client.search_global_count(options(n)).await),
            n => messages(client.search_global(options(n)).await),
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
