//! send_web_page, compared byte for byte with every request pyrofork makes
//! and with what it gives or raises (tests/vectors/gen_web_page_vectors.py).
//! The fake server gives pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::parser::ParseMode;
use pyrorust::types::{
    InlineKeyboardButton, InlineKeyboardMarkup, Message, MessageEntity, MessageEntityType,
    ReplyMarkup,
};
use pyrorust::{ClientError, SendWebPageOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, updates, WorkDir};

const SUPERGROUP: i64 = -1_000_000_000_400;
const WRAP: u32 =
    functions::InvokeWithBusinessConnection::<functions::help::GetConfig>::CONSTRUCTOR_ID;
const READ: u32 = functions::account::GetBotBusinessConnection::CONSTRUCTOR_ID;
const REQUESTS: [u32; 2] = [functions::messages::SendMedia::CONSTRUCTOR_ID, WRAP];

fn supergroup() -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = 400;
    c.access_hash = Some(4);
    c.megagroup = true;
    c.title = "Super".into();
    enums::Chat::Channel(c)
}

/// The random id of 0 (in messages.sendMedia, wrapped or not) and
/// pyrofork's empty quote (D50).
fn normalise(body: &[u8]) -> Vec<u8> {
    let send = functions::messages::SendMedia::CONSTRUCTOR_ID.to_le_bytes();
    let at = body.windows(4).position(|w| w == send).unwrap();
    let mut q = functions::messages::SendMedia::from_bytes(&body[at..]).unwrap();
    assert_ne!(q.random_id, 0);
    q.random_id = 0;
    if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = &mut q.reply_to {
        if r.quote_text.as_deref() == Some("") {
            r.quote_text = None;
        }
    }
    let mut out = body[..at].to_vec();
    out.extend(q.to_bytes());
    out
}

/// pyrofork's enum names (`TEXT_LINK`) of pyrorust's (`TextLink`).
fn upper_snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

fn describe(m: &Message) -> Value {
    json!([
        m.id,
        m.chat.as_ref().map(|c| c.id),
        m.text,
        (!m.entities.is_empty()).then(|| m
            .entities
            .iter()
            .map(|e| json!([
                upper_snake(&format!("{:?}", e.kind)),
                e.offset,
                e.length,
                e.url
            ]))
            .collect::<Vec<_>>()),
        m.outgoing,
        m.scheduled,
        m.business_connection_id,
        m.reply_markup.is_some(),
    ])
}

fn message(r: Result<Option<Message>, ClientError>) -> Value {
    match r {
        Ok(m) => json!({"message": m.as_ref().map(describe)}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

fn keyboard() -> ReplyMarkup {
    ReplyMarkup::InlineKeyboard(InlineKeyboardMarkup {
        inline_keyboard: vec![vec![InlineKeyboardButton::callback("Go", "go")]],
        ..InlineKeyboardMarkup::default()
    })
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
    let dir = WorkDir::new("web-page-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(8, "Bob", None, false)], &[supergroup()])
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_web_page.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 17);
    let none = SendWebPageOptions::default;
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
            "url" => message(
                client
                    .send_web_page(8, Some("https://example.com/a"), "", none())
                    .await,
            ),
            "first url" => message(
                client
                    .send_web_page(
                        8,
                        None,
                        "see https://example.org/x?y=1. and http://b.co",
                        none(),
                    )
                    .await,
            ),
            "first url http" => message(
                client
                    .send_web_page(8, None, "at http://plain.example/p", none())
                    .await,
            ),
            "first url bare domain" => message(
                client
                    .send_web_page(8, None, "go to https://example.com", none())
                    .await,
            ),
            "text link" => message(
                client
                    .send_web_page(
                        8,
                        None,
                        "[here](https://link.example/p) https://later.example/q",
                        none(),
                    )
                    .await,
            ),
            "url and text" => message(
                client
                    .send_web_page(
                        8,
                        Some("https://given.example"),
                        "**bold** https://other.example/z",
                        none(),
                    )
                    .await,
            ),
            "entities" => {
                let mut link = MessageEntity::new(MessageEntityType::TextLink, 0, 5);
                link.url = Some("https://ent.example".into());
                message(
                    client
                        .send_web_page(
                            8,
                            None,
                            "click https://no.example",
                            SendWebPageOptions {
                                entities: Some(vec![link]),
                                ..none()
                            },
                        )
                        .await,
                )
            }
            "no url" => message(client.send_web_page(8, None, "nothing here", none()).await),
            "nothing" => message(client.send_web_page(8, None, "", none()).await),
            "large" | "small" => {
                let large = name == "large";
                let (url, text) = if large {
                    ("https://l.example", "")
                } else {
                    ("https://s.example", "x")
                };
                message(
                    client
                        .send_web_page(
                            8,
                            Some(url),
                            text,
                            SendWebPageOptions {
                                large_media: Some(large),
                                ..none()
                            },
                        )
                        .await,
                )
            }
            "every option" => message(
                client
                    .send_web_page(
                        SUPERGROUP,
                        None,
                        "<b>x</b> **y** https://e.example/1",
                        SendWebPageOptions {
                            parse_mode: Some(ParseMode::Html),
                            invert_media: true,
                            disable_notification: true,
                            message_thread_id: Some(3),
                            reply_to_message_id: Some(4),
                            quote_text: Some("**q**".into()),
                            quote_parse_mode: Some(ParseMode::Markdown),
                            schedule_date: Some(1_800_000_000),
                            protect_content: true,
                            allow_paid_broadcast: true,
                            message_effect_id: Some(77),
                            reply_markup: Some(keyboard()),
                            ..none()
                        },
                    )
                    .await,
            ),
            "story reply" => message(
                client
                    .send_web_page(
                        8,
                        Some("https://st.example"),
                        "",
                        SendWebPageOptions {
                            reply_to_story_id: Some(5),
                            ..none()
                        },
                    )
                    .await,
            ),
            "short sent" => message(
                client
                    .send_web_page(
                        8,
                        None,
                        "**hi** https://s.example/a",
                        SendWebPageOptions {
                            reply_markup: Some(keyboard()),
                            ..none()
                        },
                    )
                    .await,
            ),
            "business" | "business plain update" => message(
                client
                    .send_web_page(
                        8,
                        Some("https://b.example"),
                        "",
                        SendWebPageOptions {
                            business_connection_id: Some("bc1".into()),
                            ..none()
                        },
                    )
                    .await,
            ),
            "no message" => message(
                client
                    .send_web_page(8, Some("https://n.example"), "", none())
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
