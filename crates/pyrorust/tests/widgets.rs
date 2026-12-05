//! The widget methods, compared byte for byte with every request pyrofork
//! makes and with what it gives or raises, and the HTML pyrofork reads from
//! compressed payloads (tests/vectors/gen_widget_vectors.py). The fake
//! server gives pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::methods::media::SendMediaOptions;
use pyrorust::parser::ParseMode;
use pyrorust::types::{decompress_widget_html, Message};
use pyrorust::{ClientError, WidgetOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{raw_user, responder, started, WorkDir};

const REQUESTS: [u32; 5] = [
    functions::messages::SendMedia::CONSTRUCTOR_ID,
    functions::messages::EditMessageWidgetData::CONSTRUCTOR_ID,
    functions::messages::EditInlineBotMessageWidgetData::CONSTRUCTOR_ID,
    functions::messages::EditWidgetData::CONSTRUCTOR_ID,
    functions::messages::SetBotWidgetQueryAnswer::CONSTRUCTOR_ID,
];

/// The random id of messages.sendMedia of 0, and pyrofork's empty quote
/// left out (D50).
fn normalise(body: &[u8]) -> Vec<u8> {
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id != functions::messages::SendMedia::CONSTRUCTOR_ID {
        return body.to_vec();
    }
    let mut q = functions::messages::SendMedia::from_bytes(body).unwrap();
    assert_ne!(q.random_id, 0);
    q.random_id = 0;
    if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = &mut q.reply_to {
        if r.quote_text.as_deref() == Some("") {
            r.quote_text = None;
        }
    }
    q.to_bytes()
}

fn message(r: Result<Message, ClientError>) -> Value {
    match r {
        Ok(m) => {
            let widget = m.widget.as_deref().map(|w| {
                json!([
                    w.html,
                    w.id,
                    w.width,
                    w.height,
                    w.public_data,
                    w.chat_data,
                    w.can_send_queries,
                    w.is_copy,
                ])
            });
            json!({"message": [
                m.id,
                m.chat.as_ref().map(|c| c.id),
                m.caption,
                m.media.map(|t| format!("{t:?}").to_uppercase()),
                widget,
            ]})
        }
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

fn value(r: Result<bool, ClientError>) -> Value {
    json!({"value": r.unwrap()})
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
    let dir = WorkDir::new("widgets-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(8, "Bob", None, false)], &[])
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_widgets.json")).unwrap();
    let inline_id = vectors["inline_message_id"].as_str().unwrap();
    let html = "<b>Widget</b> ünïcode";
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 14);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let caption = |text: &str| SendMediaOptions {
            caption: Some(text.into()),
            ..SendMediaOptions::default()
        };
        let got = match name {
            "send widget" => message(
                client
                    .send_widget(
                        8,
                        html,
                        WidgetOptions {
                            width: Some(300),
                            height: Some(200),
                            public_data: Some("pub".into()),
                            chat_data: Some("chat".into()),
                            allow_queries: true,
                            is_shared: true,
                        },
                        SendMediaOptions {
                            caption: Some("**hi**".into()),
                            parse_mode: Some(ParseMode::Markdown),
                            disable_notification: true,
                            reply_to_message_id: Some(5),
                            protect_content: true,
                            message_effect_id: Some(9),
                            ..SendMediaOptions::default()
                        },
                    )
                    .await,
            ),
            "send widget defaults" => message(
                client
                    .send_widget(
                        8,
                        "<i>x</i>",
                        WidgetOptions::default(),
                        SendMediaOptions::default(),
                    )
                    .await,
            ),
            "send widget empty" => message(
                client
                    .send_widget(8, "", WidgetOptions::default(), SendMediaOptions::default())
                    .await,
            ),
            "send widget unreadable" => message(
                client
                    .send_widget(
                        8,
                        "<i>x</i>",
                        WidgetOptions {
                            width: Some(10),
                            ..WidgetOptions::default()
                        },
                        SendMediaOptions::default(),
                    )
                    .await,
            ),
            "send shared" => message(
                client
                    .send_shared_widget(8, 77, Some("chat"), caption("cap"))
                    .await,
            ),
            "send shared plain" => message(
                client
                    .send_shared_widget(8, 78, None, SendMediaOptions::default())
                    .await,
            ),
            "edit data" => value(
                client
                    .edit_message_widget_data(8, 5, Some("pub"), None)
                    .await,
            ),
            "edit data both" => value(
                client
                    .edit_message_widget_data(8, 5, Some("pub"), Some("chat"))
                    .await,
            ),
            "edit data nothing" => value(client.edit_message_widget_data(8, 5, None, None).await),
            "edit inline" => value(
                client
                    .edit_inline_widget_data(inline_id, None, Some("chat"))
                    .await,
            ),
            "edit shared" => value(client.edit_shared_widget_data(77, "pub", Some(60)).await),
            "edit shared no cache" => value(client.edit_shared_widget_data(77, "", None).await),
            "answer" => value(client.answer_widget_query(123, Some("data")).await),
            "answer nothing" => value(client.answer_widget_query(124, None).await),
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
    assert!(client
        .edit_inline_widget_data("not an id", None, None)
        .await
        .is_err());
}

#[test]
fn widget_html_reads_as_pyrofork() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_widgets.json")).unwrap();
    let payloads = vectors["html"].as_array().unwrap();
    assert_eq!(payloads.len(), 24);
    for payload in payloads {
        let name = payload[0].as_str().unwrap();
        let html = decompress_widget_html(&hex::decode(payload[1].as_str().unwrap()).unwrap());
        let got = match &html {
            Some(h) if h.len() >= 1000 => json!({
                "repeat": &h[..1],
                "len": h.len(),
            }),
            other => json!(other),
        };
        if let Some(h) = &html {
            if h.len() >= 1000 {
                assert!(h.bytes().all(|b| b == h.as_bytes()[0]), "{name}");
            }
        }
        assert_eq!(got, payload[2], "{name}");
    }
}
