//! TON Connect and on-ramp payments, compared byte for byte with every
//! request pyrofork makes and field by field with what it gives
//! (tests/vectors/gen_wallet_connect_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod story_json;
mod wallet_json;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::CreateOnRampPaymentSessionOptions;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{functions, Identifiable};
use serde_json::{json, Value};

use common::{responder, WorkDir};
use story_json::{client, is_get_me};
use wallet_json as w;

const REQUESTS: [u32; 15] = [
    functions::wallet::TonConnectCreateSession::CONSTRUCTOR_ID,
    functions::wallet::TonConnectGetSessions::CONSTRUCTOR_ID,
    functions::wallet::TonConnectRegisterKey::CONSTRUCTOR_ID,
    functions::wallet::TonConnectSubmitConnectResult::CONSTRUCTOR_ID,
    functions::wallet::TonConnectNextEventId::CONSTRUCTOR_ID,
    functions::wallet::TonConnectGetPending::CONSTRUCTOR_ID,
    functions::wallet::TonConnectClaimRequest::CONSTRUCTOR_ID,
    functions::wallet::TonConnectSubmitResponse::CONSTRUCTOR_ID,
    functions::wallet::TonConnectCloseSession::CONSTRUCTOR_ID,
    functions::payments::GetOnrampProviders::CONSTRUCTOR_ID,
    functions::payments::GetOnrampBaseCurrencies::CONSTRUCTOR_ID,
    functions::payments::GetOnrampAvailability::CONSTRUCTOR_ID,
    functions::payments::GetOnrampLimits::CONSTRUCTOR_ID,
    functions::payments::GetOnrampQuote::CONSTRUCTOR_ID,
    functions::payments::CreateOnrampSession::CONSTRUCTOR_ID,
];

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if !REQUESTS.contains(&id) || is_get_me(r) {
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
    let dir = WorkDir::new("wallet-connect-golden");
    let client = client(&server, &dir).await;
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_wallet_connect.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 25);
    let all = CreateOnRampPaymentSessionOptions {
        payment_method_name: Some("card".into()),
        base_currency: Some("USD".into()),
        cryptocurrency_amount: Some("3".into()),
        base_currency_amount: Some("10".into()),
        memo: Some("m".into()),
        theme: Some("dark".into()),
        success_return_url: Some("https://ok".into()),
        fail_return_url: Some("https://fail".into()),
    };
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let c = &client;
        let got = match name {
            "create session" => w::session(
                &c.create_ton_connect_session("dapp", "https://app.org/m.json")
                    .await
                    .unwrap(),
            ),
            "sessions" => {
                let sessions = c.get_ton_connect_sessions().await.unwrap();
                json!(sessions.iter().map(w::session).collect::<Vec<_>>())
            }
            "register key" => w::connect_challenge(
                &c.set_ton_connect_session_wallet_client_id(1, "wallet")
                    .await
                    .unwrap(),
            ),
            "connect result" => json!(c
                .send_ton_connect_session_connect_result(1, b"answer", b"body", true, Some("trace"))
                .await
                .unwrap()),
            "connect result plain" => json!(c
                .send_ton_connect_session_connect_result(1, b"a", b"b", false, Some(""))
                .await
                .unwrap()),
            "next event id" => json!(c.get_ton_connect_session_next_event_id(1).await.unwrap()),
            "session pending" => {
                w::requests(&c.get_ton_connect_session_pending_requests(1).await.unwrap())
            }
            "dapp pending" => w::requests(
                &c.get_ton_connect_dapp_pending_requests("dapp")
                    .await
                    .unwrap(),
            ),
            "claim" => json!(c
                .claim_ton_connect_request(1, 2, "req", true, Some(b"answer"))
                .await
                .unwrap()),
            "claim plain" => json!(c
                .claim_ton_connect_request(1, 2, "req", false, Some(b""))
                .await
                .unwrap()),
            "answer" => json!(c
                .answer_ton_connect_request(1, 2, b"body", Some("trace"))
                .await
                .unwrap()),
            "answer refused" => json!(c
                .answer_ton_connect_request(1, 2, b"body", Some(""))
                .await
                .unwrap()),
            "disconnect" => json!(c
                .disconnect_ton_connect_session(1, Some(b"bye"))
                .await
                .unwrap()),
            "disconnect plain" => json!(c
                .disconnect_ton_connect_session(1, Some(b""))
                .await
                .unwrap()),
            "providers" => {
                let providers = c.get_on_ramp_providers(None).await.unwrap();
                json!(providers.iter().map(w::provider).collect::<Vec<_>>())
            }
            "providers of" => {
                let providers = c.get_on_ramp_providers(Some("TON")).await.unwrap();
                json!(providers.iter().map(w::provider).collect::<Vec<_>>())
            }
            "base currencies" => json!(c
                .get_on_ramp_provider_base_currencies("ramp", "TON")
                .await
                .unwrap()),
            "availability" => w::availability(
                &c.get_on_ramp_payment_availability("ramp", "TON", Some("USD"))
                    .await
                    .unwrap(),
            ),
            "availability plain" => w::availability(
                &c.get_on_ramp_payment_availability("ramp", "TON", Some(""))
                    .await
                    .unwrap(),
            ),
            "limits" => w::limits(
                &c.get_on_ramp_payment_limits("ramp", "TON", "USD", Some("card"))
                    .await
                    .unwrap(),
            ),
            "limits plain" => w::limits(
                &c.get_on_ramp_payment_limits("ramp", "TON", "USD", None)
                    .await
                    .unwrap(),
            ),
            "quote" => w::quote(
                &c.get_on_ramp_payment_quote(
                    "ramp",
                    "TON",
                    "USD",
                    Some("3"),
                    Some("10"),
                    Some("card"),
                )
                .await
                .unwrap(),
            ),
            "quote plain" => w::quote(
                &c.get_on_ramp_payment_quote("ramp", "TON", "USD", Some(""), None, Some(""))
                    .await
                    .unwrap(),
            ),
            "payment session" => w::payment_session(
                &c.create_on_ramp_payment_session("ramp", "TON", "EQme", all.clone())
                    .await
                    .unwrap(),
            ),
            "payment session plain" => {
                let options = CreateOnRampPaymentSessionOptions {
                    memo: Some(String::new()),
                    ..CreateOnRampPaymentSessionOptions::default()
                };
                w::payment_session(
                    &c.create_on_ramp_payment_session("ramp", "TON", "EQme", options)
                        .await
                        .unwrap(),
                )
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
    }
}
