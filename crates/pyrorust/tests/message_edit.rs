//! edit_message_reply_markup, edit_message_live_location,
//! stop_message_live_location and their inline message variants, compared
//! byte for byte with every request pyrofork makes and with what it gives
//! or raises (tests/vectors/gen_message_edit_vectors.py). The fake server
//! gives pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{InlineKeyboardButton, InlineKeyboardMarkup, Message};
use pyrorust::{ClientError, EditLiveLocationOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, updates, WorkDir};

const SUPERGROUP: i64 = -1_000_000_000_400;
const WRAP: u32 =
    functions::InvokeWithBusinessConnection::<functions::help::GetConfig>::CONSTRUCTOR_ID;
const READ: u32 = functions::account::GetBotBusinessConnection::CONSTRUCTOR_ID;
const REQUESTS: [u32; 4] = [
    functions::messages::EditMessage::CONSTRUCTOR_ID,
    functions::messages::EditInlineBotMessage::CONSTRUCTOR_ID,
    functions::messages::GetMessages::CONSTRUCTOR_ID,
    WRAP,
];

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

fn keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup {
        inline_keyboard: vec![vec![InlineKeyboardButton::callback("Go", "go")]],
        ..InlineKeyboardMarkup::default()
    }
}

fn message(r: Result<Option<Message>, ClientError>) -> Value {
    match r {
        Ok(m) => json!({"message": m.map(|m| json!([
            m.id,
            m.chat.as_ref().map(|c| c.id),
            m.text,
            m.business_connection_id,
            m.location.as_ref().map(|l| json!([l.latitude, l.longitude])),
            m.reply_to_message.as_ref().map(|r| json!([r.id, r.text])),
            m.reply_markup.is_some(),
        ]))}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

fn value(r: Result<bool, ClientError>) -> Value {
    match r {
        Ok(v) => json!({"value": v}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if id == READ {
            // The business connection's data center (D60's routing, which
            // pyrofork doesn't do): the client's own.
            let connection = types::BotBusinessConnection {
                disabled: false,
                connection_id: "bc1".into(),
                user_id: 4242,
                dc_id: 2,
                date: common::DATE,
                rights: None,
            };
            let update: enums::Update = types::UpdateBotBusinessConnect {
                connection: connection.into(),
                qts: 1,
            }
            .into();
            let owner = raw_user(4242, "Owner", None, false);
            return Some(vec![Reply::Result(
                updates(vec![update], vec![owner]).to_bytes(),
            )]);
        }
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
    let dir = WorkDir::new("message-edit-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(8, "Bob", None, false)], &[channel(400, 4)])
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_message_edit.json")).unwrap();
    let inline = vectors["inline_message_id"].as_str().unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let o = EditLiveLocationOptions::default();
        let got = match name {
            "reply markup" => message(
                client
                    .edit_message_reply_markup(8, 40, Some(keyboard()), None)
                    .await,
            ),
            "remove reply markup" => message(
                client
                    .edit_message_reply_markup(SUPERGROUP, 41, None, None)
                    .await,
            ),
            "reply markup no message" => {
                message(client.edit_message_reply_markup(8, 40, None, None).await)
            }
            "reply markup with a reply" => message(
                client
                    .edit_message_reply_markup(8, 42, Some(keyboard()), None)
                    .await,
            ),
            "reply markup business" => message(
                client
                    .edit_message_reply_markup(8, 40, Some(keyboard()), Some("bc1"))
                    .await,
            ),
            "live location" => message(
                client
                    .edit_message_live_location(
                        8,
                        40,
                        1.5,
                        2.5,
                        EditLiveLocationOptions {
                            live_period: Some(0),
                            horizontal_accuracy: Some(3.2),
                            heading: Some(0),
                            proximity_alert_radius: Some(50),
                            reply_markup: Some(keyboard()),
                            ..o
                        },
                    )
                    .await,
            ),
            "live location period and heading" => message(
                client
                    .edit_message_live_location(
                        SUPERGROUP,
                        41,
                        -1.25,
                        100.75,
                        EditLiveLocationOptions {
                            live_period: Some(120),
                            heading: Some(90),
                            horizontal_accuracy: Some(-1.0),
                            ..o
                        },
                    )
                    .await,
            ),
            "live location rounded accuracy" => message(
                client
                    .edit_message_live_location(
                        SUPERGROUP,
                        41,
                        1.5,
                        2.5,
                        EditLiveLocationOptions {
                            horizontal_accuracy: Some(0.4),
                            ..o
                        },
                    )
                    .await,
            ),
            "live location zeros" => message(
                client
                    .edit_message_live_location(
                        SUPERGROUP,
                        41,
                        1.5,
                        2.5,
                        EditLiveLocationOptions {
                            horizontal_accuracy: Some(0.0),
                            heading: Some(0),
                            live_period: Some(0),
                            ..o
                        },
                    )
                    .await,
            ),
            "live location forever" => message(
                client
                    .edit_message_live_location(
                        SUPERGROUP,
                        41,
                        1.5,
                        2.5,
                        EditLiveLocationOptions {
                            live_period: Some(0x7FFF_FFFF),
                            ..o
                        },
                    )
                    .await,
            ),
            "live location no alerts" => message(
                client
                    .edit_message_live_location(
                        SUPERGROUP,
                        41,
                        1.5,
                        2.5,
                        EditLiveLocationOptions {
                            proximity_alert_radius: Some(0),
                            ..o
                        },
                    )
                    .await,
            ),
            "live location business" => message(
                client
                    .edit_message_live_location(
                        8,
                        40,
                        1.5,
                        2.5,
                        EditLiveLocationOptions {
                            business_connection_id: Some("bc1".into()),
                            ..o
                        },
                    )
                    .await,
            ),
            "live location no message" => {
                message(client.edit_message_live_location(8, 40, 1.5, 2.5, o).await)
            }
            "stop live location" => {
                message(client.stop_message_live_location(8, 40, None, None).await)
            }
            "stop live location with keyboard" => message(
                client
                    .stop_message_live_location(SUPERGROUP, 41, Some(keyboard()), Some("bc1"))
                    .await,
            ),
            "inline live location" => value(
                client
                    .edit_inline_live_location(
                        inline,
                        1.5,
                        2.5,
                        EditLiveLocationOptions {
                            live_period: Some(60),
                            horizontal_accuracy: Some(1500.5),
                            reply_markup: Some(keyboard()),
                            ..o
                        },
                    )
                    .await,
            ),
            "stop inline live location" => {
                value(client.stop_inline_live_location(inline, None).await)
            }
            "inline with business" => value(
                client
                    .edit_inline_live_location(
                        inline,
                        1.5,
                        2.5,
                        EditLiveLocationOptions {
                            business_connection_id: Some("bc1".into()),
                            ..o
                        },
                    )
                    .await,
            ),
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
