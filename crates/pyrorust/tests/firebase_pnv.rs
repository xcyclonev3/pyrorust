//! Firebase phone number verification logins, compared byte for byte with
//! every request pyrofork makes, field by field with what it gives and with
//! the account it stores, and the
//! move to the account's data center.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use pyrorust::types::{AuthorizationResult, FirebasePnvIntent, TermsOfService};
use pyrorust::{Client, ClientConfig};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{config, responder, session_file, test_rsa_key, WorkDir, BOT_ID};

const REQUESTS: [u32; 3] = [
    functions::auth::InitFirebasePnvLogin::CONSTRUCTOR_ID,
    functions::auth::FinishFirebasePnvLogin::CONSTRUCTOR_ID,
    functions::auth::FirebasePnvSignUp::CONSTRUCTOR_ID,
];

fn intent(i: &FirebasePnvIntent) -> Value {
    json!({"nonce": i.nonce, "digital_credential_payload": i.digital_credential_payload})
}

fn terms(t: &TermsOfService) -> Value {
    json!({
        "id": t.id,
        "text": t.text,
        "entities": t.entities.as_ref().map(|e| e
            .iter()
            .map(|e| {
                let kind = match format!("{:?}", e.kind).as_str() {
                    "Bold" => "BOLD",
                    "TextLink" => "TEXT_LINK",
                    other => panic!("{other}"),
                };
                json!([kind, e.offset, e.length])
            })
            .collect::<Vec<_>>()),
    })
}

fn authorization(r: &AuthorizationResult) -> Value {
    match r {
        AuthorizationResult::Authorized(u) => json!([u.id, u.first_name]),
        AuthorizationResult::SignUpRequired(Some(t)) => terms(t),
        AuthorizationResult::SignUpRequired(None) => json!(false),
        _ => unreachable!("a variant this test doesn't know"),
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
    let dir = WorkDir::new("firebase-golden");
    session_file(&dir, Some(BOT_ID));
    // pyrofork's client of the vectors.
    let client = Client::new(ClientConfig {
        api_id: 1,
        api_hash: "x".into(),
        ..config(&server, &dir)
    });
    client.start().await.unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_firebase.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 9);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        client
            .with_storage(|s| {
                s.set_user_id(None).unwrap();
                s.set_is_bot(None).unwrap();
            })
            .unwrap();
        let before = server.requests().len();
        let c = &client;
        let got = match name {
            "intent" => intent(&c.init_firebase_pnv_login(None).await.unwrap()),
            "intent except" => intent(&c.init_firebase_pnv_login(Some(&[1, -2])).await.unwrap()),
            "intent except none" => intent(&c.init_firebase_pnv_login(Some(&[])).await.unwrap()),
            "finish" => authorization(&c.finish_firebase_pnv_login("g-token").await.unwrap()),
            "finish terms" | "finish plain terms" => {
                authorization(&c.finish_firebase_pnv_login("g").await.unwrap())
            }
            "finish no terms" => authorization(&c.finish_firebase_pnv_login("").await.unwrap()),
            "sign up" => authorization(&c.firebase_pnv_sign_up("New", "User", true).await.unwrap()),
            "sign up short" => {
                authorization(&c.firebase_pnv_sign_up("New", "", false).await.unwrap())
            }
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
        let stored = client
            .with_storage(|s| (s.user_id().unwrap(), s.is_bot().unwrap()))
            .unwrap();
        // pyrofork stores is_bot as 0.
        let stored = json!([stored.0, stored.1.map(i32::from)]);
        assert_eq!(stored, case["stored"], "{name}: stored");
    }
}

/// As send_code: PHONE_MIGRATE_X moves to DC X with a new key, then asks
/// again.
#[tokio::test]
async fn phone_migrate_moves_the_login() {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let (rsa, d) = test_rsa_key();
    let server = FakeServer::start_with_key_exchange(
        TransportKind::Abridged,
        responder(move |r| {
            (r.constructor_id() == functions::auth::InitFirebasePnvLogin::CONSTRUCTOR_ID).then(
                || {
                    if seen.fetch_add(1, Ordering::SeqCst) == 0 {
                        vec![Reply::Error(303, "PHONE_MIGRATE_5".into())]
                    } else {
                        let intent: enums::auth::FirebasePnvIntent =
                            types::auth::FirebasePnvIntent {
                                nonce: "n".into(),
                                digital_credential_payload: "p".into(),
                            }
                            .into();
                        vec![Reply::Result(intent.to_bytes())]
                    }
                },
            )
        }),
        rsa.clone(),
        d,
    )
    .await
    .unwrap();
    let dir = WorkDir::new("firebase-migrate");
    session_file(&dir, None);
    let client = Client::new(ClientConfig {
        server_keys: vec![rsa],
        ..config(&server, &dir)
    });
    client.connect().await.unwrap();
    let intent = client.init_firebase_pnv_login(None).await.unwrap();
    assert_eq!(intent.nonce, "n");
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(server.key_exchanges(), 1);
    assert_eq!(client.with_storage(|s| s.dc_id()).unwrap().unwrap(), 5);
    client.stop().await;
}
