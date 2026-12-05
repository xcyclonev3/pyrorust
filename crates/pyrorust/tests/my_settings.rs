//! set_my_settings, compared byte for byte with every request pyrofork makes
//! and with what it gives or raises, `me` included
//! (tests/vectors/gen_my_settings_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::{ClientError, PeerRef, SetMySettingsOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{functions, Identifiable};
use serde_json::{json, Value};

use common::{responder, started, WorkDir};

const REQUESTS: [u32; 1] = [functions::bots::SetBotSettings::CONSTRUCTOR_ID];

fn options(name: &str) -> SetMySettingsOptions {
    let o = SetMySettingsOptions::default();
    match name {
        "nothing" => o,
        "nothing for a bot" => SetMySettingsOptions {
            bot: Some(PeerRef::from(7)),
            ..o
        },
        "inline" => SetMySettingsOptions {
            supports_inline_queries: Some(true),
            inline_query_placeholder: Some("Search…".into()),
            ..o
        },
        "every setting" => SetMySettingsOptions {
            supports_inline_queries: Some(false),
            inline_query_placeholder: Some(String::new()),
            needs_inline_query_location: Some(true),
            inline_feedback_share_denominator: Some(100),
            can_join_groups: Some(false),
            can_read_all_group_messages: Some(true),
            can_connect_to_business: Some(false),
            can_manage_bots: Some(true),
            supports_guest_queries: Some(false),
            supports_join_request_queries: Some(true),
            has_topics_enabled: Some(false),
            allows_users_to_create_topics: Some(true),
            has_topic_sidebar: Some(false),
            can_communicate_with_bots: Some(true),
            callback_query_mode: Some("default".into()),
            bot: None,
        },
        "auto mode" => SetMySettingsOptions {
            can_join_groups: Some(true),
            callback_query_mode: Some("auto".into()),
            ..o
        },
        "inline mode" => SetMySettingsOptions {
            callback_query_mode: Some("inline".into()),
            ..o
        },
        "no feedback" => SetMySettingsOptions {
            inline_feedback_share_denominator: Some(0),
            ..o
        },
        "feedback 1000" => SetMySettingsOptions {
            inline_feedback_share_denominator: Some(1000),
            ..o
        },
        "bad denominator" => SetMySettingsOptions {
            inline_feedback_share_denominator: Some(5),
            ..o
        },
        "bad mode" => SetMySettingsOptions {
            callback_query_mode: Some("never".into()),
            ..o
        },
        // The bot 8 is known from the answer of "inline mode" only.
        "owned bot" => SetMySettingsOptions {
            inline_feedback_share_denominator: Some(1),
            bot: Some(PeerRef::from(8)),
            ..o
        },
        "owned bot answering self" => SetMySettingsOptions {
            can_manage_bots: Some(false),
            bot: Some(PeerRef::from(8)),
            ..o
        },
        other => panic!("unknown case {other}"),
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
    let dir = WorkDir::new("my-settings-golden");
    let client = started(&server, &dir).await;
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_my_settings.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 12);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let me = client.me();
        let mut got = match client.set_my_settings(options(name)).await {
            Ok(value) => json!({"value": value}),
            Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
            Err(e) => panic!("{name}: unexpected error {e:?}"),
        };
        let now = client.me();
        got["me"] = if now == me {
            Value::Null
        } else {
            let now = now.unwrap();
            json!([now.id, now.first_name, now.username])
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
