//! Ephemeral messages (pyrofork send_ephemeral_message,
//! edit_ephemeral_message, edit_ephemeral_message_caption,
//! delete_ephemeral_message, report_ephemeral_message,
//! request_ephemeral_callback_answer and the bound methods of
//! EphemeralMessage), compared byte for byte with every request pyrofork
//! makes, uploads included, and with what it gives. The fake server gives pyrofork's
//! answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use pyrorust::dispatcher::{RawUpdate, Update};
use pyrorust::methods::media::InputFile;
use pyrorust::parser::ParseMode;
use pyrorust::types::{
    AnyWebPage, EphemeralMessage, InlineButtonAction, InlineKeyboardButton, InlineKeyboardMarkup,
    InputMedia, InputMediaPhoto, InputRichMessage, MessageEntity, MessageEntityType, ReplyMarkup,
    ReportResult, RichMessageSource,
};
use pyrorust::{
    ClientError, EditEphemeralMessageCaptionOptions, EditEphemeralMessageOptions, PeerRef,
    SendEphemeralMessageOptions, EPHEMERAL_CALLBACK_ANSWER_TIMEOUT,
};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const CHAT: i64 = -1_001_234_567_890;

/// The requests of these methods, answered from the vectors.
const REQUESTS: [u32; 6] = [
    functions::ephemeral::SendMessage::CONSTRUCTOR_ID,
    functions::ephemeral::EditMessage::CONSTRUCTOR_ID,
    functions::ephemeral::DeleteMessage::CONSTRUCTOR_ID,
    functions::ephemeral::ReportMessage::CONSTRUCTOR_ID,
    functions::ephemeral::GetCallbackAnswer::CONSTRUCTOR_ID,
    functions::messages::UploadMedia::CONSTRUCTOR_ID,
];

fn fixed_file(id: i64) -> enums::InputFile {
    types::InputFile {
        id,
        parts: 1,
        name: "f".into(),
        md5_checksum: String::new(),
    }
    .into()
}

/// A request as the generator records it: random ids 0, no empty quote and (for pyrorust's
/// requests, `ours`) uploads replaced by the fixed files.
fn normalise(body: &[u8], ours: bool) -> Vec<u8> {
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id == functions::ephemeral::SendMessage::CONSTRUCTOR_ID {
        let mut q = functions::ephemeral::SendMessage::from_bytes(body).unwrap();
        q.random_id = 0;
        if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = &mut q.reply_to {
            if r.quote_text.as_deref() == Some("") {
                r.quote_text = None;
            }
        }
        return q.to_bytes();
    }
    if ours && id == functions::messages::UploadMedia::CONSTRUCTOR_ID {
        let mut q = functions::messages::UploadMedia::from_bytes(body).unwrap();
        if let enums::InputMedia::InputMediaUploadedPhoto(m) = &mut q.media {
            m.file = fixed_file(1);
        }
        return q.to_bytes();
    }
    body.to_vec()
}

fn channel(id: i64, access_hash: i64) -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = id;
    c.access_hash = Some(access_hash);
    c.megagroup = true;
    c.title = "Group".into();
    enums::Chat::Channel(c)
}

/// `OptionRequired` as pyrofork names it: `OPTION_REQUIRED`.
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

/// An ephemeral message as the generator describes it.
fn ephemeral(m: &EphemeralMessage) -> Value {
    json!({"ephemeral": described(m)})
}

fn described(m: &EphemeralMessage) -> Value {
    let buttons = m.reply_markup.as_ref().map(|markup| match markup {
        ReplyMarkup::InlineKeyboard(k) => k
            .inline_keyboard
            .iter()
            .flatten()
            .map(|b| match &b.action {
                InlineButtonAction::Callback { data, .. } => {
                    json!([b.text, String::from_utf8_lossy(data)])
                }
                other => panic!("{other:?}"),
            })
            .collect::<Vec<_>>(),
        other => panic!("{other:?}"),
    });
    json!([
        m.id,
        m.chat.id,
        upper_snake(&format!("{:?}", m.chat.kind)),
        m.chat.title,
        m.receiver.as_ref().map(|u| u.id),
        // Deleted messages have no date.
        (m.date != 0).then_some(m.date),
        m.from_user.as_ref().map(|u| u.id),
        m.sender_chat.as_ref().map(|c| c.id),
        m.message_thread_id,
        m.reply_to_message_id,
        m.reply_to_ephemeral_message_id,
        m.anchor_message_id,
        m.chat_instance,
        m.outgoing,
        m.has_protected_content,
        m.text,
        m.entities
            .iter()
            .map(|e| json!([upper_snake(&format!("{:?}", e.kind)), e.offset, e.length]))
            .collect::<Vec<_>>(),
        m.caption,
        m.media.map(|k| upper_snake(&format!("{k:?}"))),
        m.has_media_spoiler,
        m.invert_media,
        m.photo.as_ref().map(|p| p.file_id.clone()),
        buttons,
        m.web_page_preview.as_ref().map(|w| match &w.webpage {
            AnyWebPage::WebPage(p) => p.url.clone(),
            AnyWebPage::Empty(p) => p.url.clone().unwrap_or_default(),
            _ => unreachable!("a variant this test doesn't know"),
        }),
    ])
}

/// The first update of a recorded `updates`, with its users and chats.
fn raw_update(hex_updates: &str) -> RawUpdate {
    let enums::Updates::Updates(u) =
        enums::Updates::from_bytes(&hex::decode(hex_updates).unwrap()).unwrap()
    else {
        panic!("not updates")
    };
    RawUpdate {
        update: u.updates[0].clone(),
        users: u
            .users
            .iter()
            .map(|user| match user {
                enums::User::User(x) => (x.id, user.clone()),
                enums::User::UserEmpty(x) => (x.id, user.clone()),
            })
            .collect(),
        chats: u
            .chats
            .iter()
            .map(|chat| match chat {
                enums::Chat::Channel(c) => (c.id, chat.clone()),
                other => panic!("{other:?}"),
            })
            .collect(),
    }
}

/// An update as the dispatcher parses it: pyrofork's handler and update.
fn dispatched(update: Option<Update>) -> Value {
    let (handler, parsed) = match update {
        None => ("NoneType", Value::Null),
        Some(Update::EphemeralMessage(m)) => ("EphemeralMessageHandler", ephemeral(&m)),
        Some(Update::EditedEphemeralMessage(m)) => ("EditedEphemeralMessageHandler", ephemeral(&m)),
        Some(Update::DeletedEphemeralMessages(list)) => (
            "DeletedEphemeralMessagesHandler",
            json!({"deleted": list.iter().map(described).collect::<Vec<_>>()}),
        ),
        Some(Update::CallbackQuery(q)) => (
            "CallbackQueryHandler",
            json!({"query": [
                q.id.to_string(),
                q.from_user.as_ref().map(|u| u.id),
                hex::encode(q.data.unwrap()),
                q.chat_instance.map(|c| c.to_string()),
                q.message.is_none(),
                described(q.ephemeral_message.as_ref().unwrap()),
            ]}),
        ),
        Some(other) => panic!("{other:?}"),
    };
    json!({"handler": handler, "parsed": parsed})
}

fn message(r: Result<Option<EphemeralMessage>, ClientError>) -> Value {
    match r {
        Ok(Some(m)) => ephemeral(&m),
        Ok(None) => json!({"value": null}),
        Err(e) => error(e),
    }
}

fn value(r: Result<bool, ClientError>) -> Value {
    match r {
        Ok(v) => json!({"value": v}),
        Err(e) => error(e),
    }
}

fn report(r: Result<ReportResult, ClientError>) -> Value {
    let r = r.unwrap();
    json!({"report": [
        upper_snake(&format!("{:?}", r.kind)),
        r.title,
        r.options
            .iter()
            .map(|o| json!([hex::encode(&o.id), o.text]))
            .collect::<Vec<_>>(),
        r.option_id.map(hex::encode),
        r.is_text_optional,
    ]})
}

fn error(e: ClientError) -> Value {
    match e {
        ClientError::InvalidArgument(_) => json!({"error": "ValueError"}),
        other => panic!("unexpected error {other:?}"),
    }
}

/// The first ephemeral message of a recorded answer, parsed with its users
/// and chats.
fn parsed(hex_updates: &str) -> EphemeralMessage {
    let enums::Updates::Updates(u) =
        enums::Updates::from_bytes(&hex::decode(hex_updates).unwrap()).unwrap()
    else {
        panic!("not updates")
    };
    let users: HashMap<i64, enums::User> = u
        .users
        .iter()
        .map(|user| match user {
            enums::User::User(x) => (x.id, user.clone()),
            enums::User::UserEmpty(x) => (x.id, user.clone()),
        })
        .collect();
    let chats: HashMap<i64, enums::Chat> = u
        .chats
        .iter()
        .map(|chat| match chat {
            enums::Chat::Channel(c) => (c.id, chat.clone()),
            other => panic!("{other:?}"),
        })
        .collect();
    let enums::Update::UpdateNewEphemeralMessage(update) = &u.updates[0] else {
        panic!("not a new ephemeral message")
    };
    EphemeralMessage::from_raw(&update.message, &users, &chats).unwrap()
}

fn keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup {
        inline_keyboard: vec![vec![InlineKeyboardButton::callback("ok", "ok")]],
        force_reply: false,
    }
}

fn rich(source: RichMessageSource) -> InputRichMessage {
    InputRichMessage {
        source,
        ..InputRichMessage::blocks(vec![])
    }
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if id == functions::upload::SaveFilePart::CONSTRUCTOR_ID {
            return Some(vec![Reply::Result(true.to_bytes())]);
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
    let dir = WorkDir::new("ephemeral-golden");
    std::fs::write(dir.0.join("photo.jpg"), b"x").unwrap();
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[
                raw_user(7, "Receiver", None, false),
                raw_user(99, "Sender", None, false),
            ],
            &[channel(1_234_567_890, 99)],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_ephemeral.json")).unwrap();
    let photo_id = || InputFile::FileId(vectors["files"]["photo"].as_str().unwrap().into());
    let photo_file = || InputFile::Path(dir.0.join("photo.jpg"));
    let bound = |name: &str| parsed(vectors["parsed"][name].as_str().unwrap());
    let dispatch =
        |name: &str| Update::parse(&raw_update(vectors["dispatched"][name].as_str().unwrap()));
    let query = |name: &str| match dispatch(name) {
        Some(Update::CallbackQuery(q)) => q,
        other => panic!("{other:?}"),
    };
    let text = |t: &str| SendEphemeralMessageOptions {
        text: Some(t.into()),
        ..SendEphemeralMessageOptions::default()
    };
    let edit_text = |t: &str| EditEphemeralMessageOptions {
        text: Some(t.into()),
        ..EditEphemeralMessageOptions::default()
    };
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 55);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        let send = |receiver: PeerRef, o: SendEphemeralMessageOptions| {
            let client = client.clone();
            async move { message(client.send_ephemeral_message(CHAT, receiver, o).await) }
        };
        let edit = |o: EditEphemeralMessageOptions| {
            let client = client.clone();
            async move { message(client.edit_ephemeral_message(CHAT, 7, 5, o).await) }
        };
        let caption = |c: &'static str, o: EditEphemeralMessageCaptionOptions| {
            let client = client.clone();
            async move {
                message(
                    client
                        .edit_ephemeral_message_caption(CHAT, 7, 5, c, o)
                        .await,
                )
            }
        };
        let got = match name {
            "text" => {
                send(
                    7.into(),
                    SendEphemeralMessageOptions {
                        parse_mode: Some(ParseMode::Html),
                        reply_to_ephemeral_message_id: Some(4),
                        callback_query_id: Some(123),
                        replace_callback_query_message: true,
                        protect_content: true,
                        reply_markup: Some(ReplyMarkup::InlineKeyboard(keyboard())),
                        ..text("<b>hi</b>")
                    },
                )
                .await
            }
            "reply in topic" => {
                send(
                    7.into(),
                    SendEphemeralMessageOptions {
                        reply_to_message_id: Some(10),
                        message_thread_id: Some(3),
                        ..text("hi")
                    },
                )
                .await
            }
            "reply to ephemeral 0" => {
                send(
                    7.into(),
                    SendEphemeralMessageOptions {
                        reply_to_ephemeral_message_id: Some(0),
                        reply_to_message_id: Some(10),
                        ..text("hi")
                    },
                )
                .await
            }
            "thread only" => {
                send(
                    7.into(),
                    SendEphemeralMessageOptions {
                        message_thread_id: Some(3),
                        ..text("hi")
                    },
                )
                .await
            }
            "photo id" => {
                send(
                    7.into(),
                    SendEphemeralMessageOptions {
                        media: Some(InputMedia::Photo(InputMediaPhoto {
                            caption: Some("pic".into()),
                            has_spoiler: true,
                            ..InputMediaPhoto::new(photo_id())
                        })),
                        invert_media: true,
                        ..SendEphemeralMessageOptions::default()
                    },
                )
                .await
            }
            "photo upload" => {
                send(
                    7.into(),
                    SendEphemeralMessageOptions {
                        media: Some(InputMedia::Photo(InputMediaPhoto::new(photo_file()))),
                        ..SendEphemeralMessageOptions::default()
                    },
                )
                .await
            }
            "rich" => {
                send(
                    7.into(),
                    SendEphemeralMessageOptions {
                        rich_message: Some(rich(RichMessageSource::Html {
                            text: "<p>rich</p>".into(),
                            media: vec![],
                        })),
                        ..SendEphemeralMessageOptions::default()
                    },
                )
                .await
            }
            "force reply" => {
                send(
                    7.into(),
                    SendEphemeralMessageOptions {
                        reply_markup: Some(ReplyMarkup::ForceReply {
                            selective: true,
                            placeholder: None,
                        }),
                        ..text("x")
                    },
                )
                .await
            }
            "self" => send(PeerRef::Me, text("x")).await,
            "channel receiver" => send(CHAT.into(), text("x")).await,
            "nothing" => send(7.into(), SendEphemeralMessageOptions::default()).await,
            "text and media" => {
                send(
                    7.into(),
                    SendEphemeralMessageOptions {
                        media: Some(InputMedia::Photo(InputMediaPhoto::new(photo_id()))),
                        ..text("a")
                    },
                )
                .await
            }
            "no update"
            | "edit answered"
            | "update short"
            | "welcome template"
            | "no chat"
            | "full"
            | "media"
            | "web page"
            | "unknown chat and receiver"
            | "of a channel"
            | "second update"
            | "combined" => send(7.into(), text("x")).await,
            "edit text" => edit(edit_text("new **text**")).await,
            "edit markup" => {
                edit(EditEphemeralMessageOptions {
                    reply_markup: Some(keyboard()),
                    ..EditEphemeralMessageOptions::default()
                })
                .await
            }
            "edit media" => {
                edit(EditEphemeralMessageOptions {
                    media: Some(InputMedia::Photo(InputMediaPhoto {
                        caption: Some("c".into()),
                        ..InputMediaPhoto::new(photo_file())
                    })),
                    invert_media: true,
                    ..EditEphemeralMessageOptions::default()
                })
                .await
            }
            "edit rich" => {
                edit(EditEphemeralMessageOptions {
                    rich_message: Some(rich(RichMessageSource::Markdown {
                        text: "*r*".into(),
                        media: vec![],
                    })),
                    ..EditEphemeralMessageOptions::default()
                })
                .await
            }
            "edit text and rich" => {
                edit(EditEphemeralMessageOptions {
                    rich_message: Some(rich(RichMessageSource::Markdown {
                        text: "r".into(),
                        media: vec![],
                    })),
                    ..edit_text("a")
                })
                .await
            }
            "edit answered new" => edit(edit_text("x")).await,
            "edit caption" => {
                caption(
                    "<i>cap</i>",
                    EditEphemeralMessageCaptionOptions {
                        invert_media: true,
                        reply_markup: Some(keyboard()),
                        ..EditEphemeralMessageCaptionOptions::default()
                    },
                )
                .await
            }
            "edit caption entities" => {
                caption(
                    "cap",
                    EditEphemeralMessageCaptionOptions {
                        caption_entities: Some(vec![MessageEntity::new(
                            MessageEntityType::Bold,
                            0,
                            3,
                        )]),
                        ..EditEphemeralMessageCaptionOptions::default()
                    },
                )
                .await
            }
            "delete" => value(client.delete_ephemeral_message(CHAT, 7, 5).await),
            "delete refused" => value(client.delete_ephemeral_message(CHAT, "me", 6).await),
            "report options" => report(client.report_ephemeral_message(CHAT, 5, b"", "").await),
            "report comment" => report(client.report_ephemeral_message(CHAT, 5, b"1", "").await),
            "reported" => report(
                client
                    .report_ephemeral_message(CHAT, 5, b"2", "details")
                    .await,
            ),
            "callback answer" | "callback answer bytes" => {
                let (id, data): (i32, &[u8]) = if name == "callback answer" {
                    (5, b"ok")
                } else {
                    (6, b"\x00\xff")
                };
                let answer = client
                    .request_ephemeral_callback_answer(
                        CHAT,
                        id,
                        data,
                        EPHEMERAL_CALLBACK_ANSWER_TIMEOUT,
                    )
                    .await
                    .unwrap();
                json!({"answer": hex::encode(answer.to_bytes())})
            }
            "bound reply" => message(
                bound("full")
                    .reply(
                        &client,
                        SendEphemeralMessageOptions {
                            protect_content: true,
                            ..text("thanks")
                        },
                    )
                    .await,
            ),
            "bound reply of a channel" => {
                message(bound("of a channel").reply(&client, text("x")).await)
            }
            "bound edit" => message(
                bound("full")
                    .edit(
                        &client,
                        EditEphemeralMessageOptions {
                            reply_markup: Some(keyboard()),
                            ..edit_text("changed")
                        },
                    )
                    .await,
            ),
            "bound delete" => value(bound("full").delete(&client).await),
            "query reply" => message(
                query("query")
                    .reply_with_ephemeral_message(
                        &client,
                        SendEphemeralMessageOptions {
                            replace_callback_query_message: true,
                            ..text("details")
                        },
                    )
                    .await,
            ),
            "query reply plain" => message(
                query("query without chat instance")
                    .reply_with_ephemeral_message(
                        &client,
                        SendEphemeralMessageOptions {
                            protect_content: true,
                            ..text("x")
                        },
                    )
                    .await,
            ),
            other => match other.strip_prefix("dispatch ") {
                Some(update) => dispatched(dispatch(update)),
                None => panic!("unknown case {other}"),
            },
        };
        assert_eq!(got, want, "{name}");
        let requests: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| hex::encode(normalise(&r.body, true)))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(normalise(&hex::decode(r.as_str().unwrap()).unwrap(), false)))
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}

/// pyrofork test_messages_replying_to_ephemeral_messages: the replied id of
/// a reply to an ephemeral message is not taken for a message of the chat.
#[test]
fn messages_replying_to_ephemeral_messages() {
    let parse = |reply_to_ephemeral: bool| {
        let enums::Message::Message(mut m) =
            common::raw_message(8, common::peer_user(7), "hi", false)
        else {
            panic!("not a message")
        };
        m.reply_to = Some(
            types::MessageReplyHeader {
                reply_to_scheduled: false,
                forum_topic: false,
                quote: false,
                reply_to_ephemeral,
                reply_to_msg_id: Some(5),
                reply_to_peer_id: None,
                reply_from: None,
                reply_media: None,
                reply_to_top_id: None,
                quote_text: None,
                quote_entities: None,
                quote_offset: None,
                todo_item_id: None,
                poll_option: None,
                quote_rich: None,
            }
            .into(),
        );
        let users = HashMap::from([(7, raw_user(7, "A", None, false))]);
        let message = pyrorust::types::Message::from_raw(
            &enums::Message::Message(m),
            &users,
            &HashMap::new(),
        );
        (
            message.reply_to_message_id,
            message.reply_to_ephemeral_message_id,
        )
    };
    assert_eq!(parse(true), (None, Some(5)));
    assert_eq!(parse(false), (Some(5), None));
}
