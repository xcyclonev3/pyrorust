//! set_chat_draft_message and send_text_message_draft, compared byte for
//! byte with every request pyrofork makes and with what it gives or raises
//! (tests/vectors/gen_draft_vectors.py). The fake server gives pyrofork's
//! answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::parser::ParseMode;
use pyrorust::types::{InputPageBlock, InputRichMessage, MessageEntity, MessageEntityType};
use pyrorust::{ClientError, SendTextMessageDraftOptions, SetChatDraftOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_000_000_000_400;
const REQUESTS: [u32; 2] = [
    functions::messages::SaveDraft::CONSTRUCTOR_ID,
    functions::messages::SetTyping::CONSTRUCTOR_ID,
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

/// pyrofork replies with an empty `quote_text`; pyrorust leaves it out (D50).
fn normalise(body: &[u8]) -> Vec<u8> {
    if body[..4] != functions::messages::SaveDraft::CONSTRUCTOR_ID.to_le_bytes() {
        return body.to_vec();
    }
    let mut q = functions::messages::SaveDraft::from_bytes(body).unwrap();
    if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = &mut q.reply_to {
        if r.quote_text.as_deref() == Some("") {
            r.quote_text = None;
        }
    }
    q.to_bytes()
}

fn value(r: Result<bool, ClientError>) -> Value {
    match r {
        Ok(v) => json!({"value": v}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

fn text(t: &str) -> SetChatDraftOptions {
    SetChatDraftOptions {
        text: Some(t.into()),
        ..SetChatDraftOptions::default()
    }
}

fn divider() -> Option<InputRichMessage> {
    Some(InputRichMessage::blocks(vec![InputPageBlock::Divider]))
}

fn bold() -> Option<Vec<MessageEntity>> {
    Some(vec![MessageEntity::new(MessageEntityType::Bold, 0, 2)])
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
    let dir = WorkDir::new("drafts-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(8, "Bob", None, false)], &[channel(400, 4)])
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_drafts.json")).unwrap();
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
        let got = match name {
            "draft" => value(client.set_chat_draft_message(8, text("**hi** there")).await),
            "draft every option" => value(
                client
                    .set_chat_draft_message(
                        SUPERGROUP,
                        SetChatDraftOptions {
                            parse_mode: Some(ParseMode::Html),
                            message_thread_id: Some(3),
                            reply_to_message_id: Some(4),
                            disable_web_page_preview: true,
                            invert_media: true,
                            message_effect_id: Some(77),
                            ..text("<b>x</b> **y**")
                        },
                    )
                    .await,
            ),
            "draft entities" => value(
                client
                    .set_chat_draft_message(
                        8,
                        SetChatDraftOptions {
                            entities: bold(),
                            ..text("**hi**")
                        },
                    )
                    .await,
            ),
            "draft empty entities" => value(
                client
                    .set_chat_draft_message(
                        8,
                        SetChatDraftOptions {
                            entities: Some(vec![]),
                            ..text("**hi**")
                        },
                    )
                    .await,
            ),
            "draft thread" => value(
                client
                    .set_chat_draft_message(
                        SUPERGROUP,
                        SetChatDraftOptions {
                            message_thread_id: Some(3),
                            ..text("t")
                        },
                    )
                    .await,
            ),
            "clear draft" => value(
                client
                    .set_chat_draft_message(8, SetChatDraftOptions::default())
                    .await,
            ),
            "rich draft" => value(
                client
                    .set_chat_draft_message(
                        8,
                        SetChatDraftOptions {
                            rich_message: divider(),
                            reply_to_message_id: Some(5),
                            ..SetChatDraftOptions::default()
                        },
                    )
                    .await,
            ),
            "rich draft empty text" => value(
                client
                    .set_chat_draft_message(
                        8,
                        SetChatDraftOptions {
                            rich_message: divider(),
                            ..text("")
                        },
                    )
                    .await,
            ),
            "text and rich draft" => value(
                client
                    .set_chat_draft_message(
                        8,
                        SetChatDraftOptions {
                            rich_message: divider(),
                            ..text("x")
                        },
                    )
                    .await,
            ),
            "text draft" => value(
                client
                    .send_text_message_draft(
                        8,
                        99,
                        Some("**Thinking**..."),
                        SendTextMessageDraftOptions::default(),
                    )
                    .await,
            ),
            "text draft every option" => value(
                client
                    .send_text_message_draft(
                        SUPERGROUP,
                        -5,
                        Some("<i>a</i> **b**"),
                        SendTextMessageDraftOptions {
                            parse_mode: Some(ParseMode::Html),
                            message_thread_id: Some(3),
                            can_stop: true,
                            keep_on_stop: true,
                            ..SendTextMessageDraftOptions::default()
                        },
                    )
                    .await,
            ),
            "text draft entities" => value(
                client
                    .send_text_message_draft(
                        8,
                        1,
                        Some("ab"),
                        SendTextMessageDraftOptions {
                            entities: bold(),
                            ..SendTextMessageDraftOptions::default()
                        },
                    )
                    .await,
            ),
            "text draft empty" => value(
                client
                    .send_text_message_draft(8, 2, None, SendTextMessageDraftOptions::default())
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
