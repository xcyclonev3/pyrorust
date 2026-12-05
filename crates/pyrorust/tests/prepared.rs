//! save_prepared_inline_message, save_prepared_keyboard_button and
//! get_prepared_keyboard_button, compared byte for byte with every request
//! pyrofork makes and with what it gives or raises
//! (tests/vectors/gen_prepared_vectors.py). The fake server gives pyrofork's
//! answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{
    InlineQueryResult, InlineQueryResultArticle, InputTextMessageContent, KeyboardButton,
    KeyboardButtonKind, PreparedInlineMessage,
};
use pyrorust::ClientError;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{functions, Identifiable};
use serde_json::{json, Value};

use common::{raw_user, responder, started, WorkDir};

const REQUESTS: [u32; 3] = [
    functions::messages::SavePreparedInlineMessage::CONSTRUCTOR_ID,
    functions::bots::RequestWebViewButton::CONSTRUCTOR_ID,
    functions::bots::GetRequestedWebViewButton::CONSTRUCTOR_ID,
];

/// pyrofork's inputPeerUser in the InputUser of the requests (D47, same
/// fields, other constructor id).
fn normalise(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    let mut out = body.to_vec();
    for i in 0..body.len().saturating_sub(3) {
        if body[i..i + 4] == INPUT_PEER_USER {
            out[i..i + 4].copy_from_slice(&INPUT_USER);
        }
    }
    out
}

fn prepared(r: Result<PreparedInlineMessage, ClientError>) -> Value {
    match r {
        Ok(p) => json!({"prepared": [p.id, p.expiration_date]}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

fn button(b: KeyboardButton) -> Value {
    json!({"button": [
        b.text,
        b.kind == KeyboardButtonKind::RequestContact,
        b.kind == KeyboardButtonKind::RequestLocation,
        match b.kind {
            KeyboardButtonKind::WebApp(url) => Some(url),
            _ => None,
        },
    ]})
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
    let dir = WorkDir::new("prepared-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[
                raw_user(7, "Bot", Some("a_bot"), true),
                raw_user(9, "Ann", None, false),
                raw_user(10, "Ben", None, false),
            ],
            &[],
        )
        .unwrap();
    let article: InlineQueryResult = InlineQueryResultArticle {
        id: Some("7".into()),
        title: "Title".into(),
        input_message_content: Some(InputTextMessageContent::new("**hi**").into()),
        description: Some("d".into()),
        ..InlineQueryResultArticle::default()
    }
    .into();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_prepared.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 13);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let save = |users, bots, groups, channels| {
            client.save_prepared_inline_message(9, &article, users, bots, groups, channels)
        };
        let got = match name {
            "inline every chat" => prepared(save(true, true, true, true).await),
            "inline users" => prepared(save(true, false, false, false).await),
            "inline bots" => prepared(save(false, true, false, false).await),
            "inline groups" => prepared(save(false, false, true, false).await),
            "inline channels" => prepared(save(false, false, false, true).await),
            "inline all but channels" => prepared(save(true, true, true, false).await),
            "inline no chat" => prepared(save(false, false, false, false).await),
            "save text button" | "save contact button" | "save web app button" => {
                let (user, b) = match name {
                    "save text button" => (9, KeyboardButton::from("Hi")),
                    "save contact button" => (
                        9,
                        KeyboardButton::new("Phone", KeyboardButtonKind::RequestContact),
                    ),
                    _ => (
                        10,
                        KeyboardButton::new(
                            "App",
                            KeyboardButtonKind::WebApp("https://example.com/app".into()),
                        ),
                    ),
                };
                json!({"id": client.save_prepared_keyboard_button(user, &b).await.unwrap()})
            }
            "get text button" => {
                button(client.get_prepared_keyboard_button(7, "r1").await.unwrap())
            }
            "get location button" => {
                button(client.get_prepared_keyboard_button(7, "r2").await.unwrap())
            }
            "get web app button" => {
                button(client.get_prepared_keyboard_button(7, "r3").await.unwrap())
            }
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
