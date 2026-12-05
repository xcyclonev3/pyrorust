//! get_active_sessions and dismiss_web_token, compared byte for byte with
//! every request pyrofork makes and field by field with what it gives
//! (tests/vectors/gen_session_vectors.py). The fake server gives pyrofork's
//! answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod story_json;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{ActiveSession, ActiveSessions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{functions, Identifiable};
use serde_json::{json, Value};

use common::{responder, WorkDir};
use story_json::client;

const REQUESTS: [u32; 2] = [
    functions::account::GetAuthorizations::CONSTRUCTOR_ID,
    functions::auth::CancelWebTokenAuthorization::CONSTRUCTOR_ID,
];

fn session(s: &ActiveSession) -> Value {
    json!({
        "id": s.id,
        "device_model": s.device_model,
        "platform": s.platform,
        "system_version": s.system_version,
        "api_id": s.api_id,
        "application_name": s.application_name,
        "application_version": s.application_version,
        "log_in_date": s.log_in_date,
        "last_active_date": s.last_active_date,
        "ip_address": s.ip_address,
        "location": s.location,
        "country": s.country,
        "is_current": s.is_current,
        "is_password_pending": s.is_password_pending,
        "is_unconfirmed": s.is_unconfirmed,
        "can_accept_secret_chats": s.can_accept_secret_chats,
        "can_accept_calls": s.can_accept_calls,
        "is_official_application": s.is_official_application,
    })
}

fn sessions(s: &ActiveSessions) -> Value {
    json!({
        "inactive_session_ttl_days": s.inactive_session_ttl_days,
        "active_sessions": s.active_sessions.iter().map(session).collect::<Vec<_>>(),
    })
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
    let dir = WorkDir::new("sessions-golden");
    let client = client(&server, &dir).await;
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_sessions.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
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
            "sessions" | "no sessions" => sessions(&client.get_active_sessions().await.unwrap()),
            "dismiss" => json!(client.dismiss_web_token("token-1").await.unwrap()),
            "dismiss refused" => json!(client.dismiss_web_token("").await.unwrap()),
            other => panic!("unknown case {other}"),
        };
        let sent: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| hex::encode(&r.body))
            .collect();
        assert_eq!(json!(sent), case["requests"], "{name}: requests");
        assert_eq!(got, case["result"], "{name}: result");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}
