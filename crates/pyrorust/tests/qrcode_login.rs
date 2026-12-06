//! QR code logins, compared byte for byte with every request pyrofork's
//! sign_in_qrcode makes, with what it gives (the token and the link it
//! shows) and with what it stores,
//! its move to another data center included.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::QrCodeLogin;
use pyrorust::{Client, ClientConfig};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{functions, Identifiable};
use serde_json::{json, Value};

use common::{config, responder, session_file, test_rsa_key, WorkDir};

const REQUESTS: [u32; 2] = [
    functions::auth::ExportLoginToken::CONSTRUCTOR_ID,
    functions::auth::ImportLoginToken::CONSTRUCTOR_ID,
];

#[tokio::test]
async fn logins_match_pyrofork() {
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
    let (rsa, d) = test_rsa_key();
    let server =
        FakeServer::start_with_key_exchange(TransportKind::Abridged, serve, rsa.clone(), d)
            .await
            .unwrap();
    let dir = WorkDir::new("qrcode-golden");
    session_file(&dir, None);
    // pyrofork's client of the vectors.
    let client = Client::new(ClientConfig {
        api_id: 1,
        api_hash: "x".into(),
        server_keys: vec![rsa],
        ..config(&server, &dir)
    });
    client.connect().await.unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_qrcode.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 5);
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
        let (got, links) = match client.sign_in_qrcode().await {
            Ok(QrCodeLogin::Token(t)) => (
                json!({"token": hex::encode(&t.token), "expires": t.expires}),
                json!([t.url()]),
            ),
            Ok(QrCodeLogin::Authorized(u)) => (json!([u.id, u.first_name]), json!([])),
            Err(e) => {
                assert!(
                    matches!(e, pyrorust::ClientError::UnexpectedAnswer(_)),
                    "{e:?}"
                );
                (json!("error: AttributeError"), json!([]))
            }
            _ => unreachable!("a variant this test doesn't know"),
        };
        let sent: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| hex::encode(&r.body))
            .collect();
        assert_eq!(json!(sent), case["requests"], "{name}: requests");
        assert_eq!(got, case["result"], "{name}: result");
        assert_eq!(links, case["links"], "{name}: links");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
        let stored = client
            .with_storage(|s| {
                (
                    s.dc_id().unwrap(),
                    s.user_id().unwrap(),
                    s.is_bot().unwrap().map(i32::from),
                )
            })
            .unwrap();
        assert_eq!(json!(stored), case["stored"], "{name}: stored");
    }
    assert_eq!(server.key_exchanges(), 2);
    client.stop().await;
}
