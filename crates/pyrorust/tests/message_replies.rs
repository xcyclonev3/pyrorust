//! pyrofork `Message`'s reply methods (D172), compared byte for byte with
//! the request each of pyrofork's bound methods makes
//! (tests/vectors/gen_message_reply_vectors.py). Every request is refused.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use pyrorust::methods::media::{DocumentAttributes, InputFile, SendMediaOptions};
use pyrorust::parser::ParseMode;
use pyrorust::types::{
    Chat, ChatAction, ChatType, InputMedia, InputMediaPhoto, InputPollOption, Message,
};
use pyrorust::{
    ContactAttributes, LocationAttributes, MessageReply, SendChatActionOptions, SendGameOptions,
    SendInlineBotResultOptions, SendMediaGroupOptions, SendOptions, SendPollOptions,
    SendWebPageOptions, VenueAttributes,
};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::Value;

use common::{golden, raw_user, responder, started, updates, WorkDir};

const SUPERGROUP: i64 = -1_000_000_000_400;
const WRAP: u32 =
    functions::InvokeWithBusinessConnection::<functions::help::GetConfig>::CONSTRUCTOR_ID;
const READ: u32 = functions::account::GetBotBusinessConnection::CONSTRUCTOR_ID;
const SEND_MESSAGE: u32 = functions::messages::SendMessage::CONSTRUCTOR_ID;
const SEND_MEDIA: u32 = functions::messages::SendMedia::CONSTRUCTOR_ID;
const SEND_ALBUM: u32 = functions::messages::SendMultiMedia::CONSTRUCTOR_ID;
const SEND_RESULT: u32 = functions::messages::SendInlineBotResult::CONSTRUCTOR_ID;
const SET_TYPING: u32 = functions::messages::SetTyping::CONSTRUCTOR_ID;
const REQUESTS: [u32; 6] = [
    SEND_MESSAGE,
    SEND_MEDIA,
    SEND_ALBUM,
    SEND_RESULT,
    SET_TYPING,
    WRAP,
];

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

/// pyrofork's empty quote (D50) left out of a reply.
fn no_empty_quote(reply_to: &mut Option<enums::InputReplyTo>) {
    if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = reply_to {
        if r.quote_text.as_deref() == Some("") {
            r.quote_text = None;
        }
    }
}

/// The request inside its business wrapper, with random ids (and a poll's
/// id) of 0 and
/// without pyrofork's empty quote (D50).
fn normalise(body: &[u8]) -> Vec<u8> {
    let at = [
        SEND_MESSAGE,
        SEND_MEDIA,
        SEND_ALBUM,
        SEND_RESULT,
        SET_TYPING,
    ]
    .iter()
    .filter_map(|id| body.windows(4).position(|w| w == id.to_le_bytes()))
    .min()
    .unwrap();
    let inner = &body[at..];
    let id = u32::from_le_bytes(inner[..4].try_into().unwrap());
    let normalised = match id {
        SEND_MESSAGE => {
            let mut q = functions::messages::SendMessage::from_bytes(inner).unwrap();
            q.random_id = 0;
            no_empty_quote(&mut q.reply_to);
            q.to_bytes()
        }
        SEND_MEDIA => {
            let mut q = functions::messages::SendMedia::from_bytes(inner).unwrap();
            q.random_id = 0;
            // A poll's id is random too.
            if let enums::InputMedia::InputMediaPoll(m) = &mut q.media {
                let enums::Poll::Poll(p) = &mut m.poll;
                p.id = 0;
            }
            no_empty_quote(&mut q.reply_to);
            q.to_bytes()
        }
        SEND_ALBUM => {
            let mut q = functions::messages::SendMultiMedia::from_bytes(inner).unwrap();
            for enums::InputSingleMedia::InputSingleMedia(m) in &mut q.multi_media {
                m.random_id = 0;
            }
            no_empty_quote(&mut q.reply_to);
            q.to_bytes()
        }
        SEND_RESULT => {
            let mut q = functions::messages::SendInlineBotResult::from_bytes(inner).unwrap();
            q.random_id = 0;
            no_empty_quote(&mut q.reply_to);
            q.to_bytes()
        }
        _ => inner.to_vec(),
    };
    let mut out = body[..at].to_vec();
    out.extend(normalised);
    out
}

fn message(chat: i64, kind: ChatType, thread: Option<i32>, business: Option<&str>) -> Message {
    Message {
        id: 10,
        chat: Some(Box::new(Chat::new(chat, kind))),
        message_thread_id: thread,
        business_connection_id: business.map(Into::into),
        ..Message::default()
    }
}

#[tokio::test]
async fn reply_requests_match_pyrofork() {
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if id == READ {
            // The business connection's data center (D60): the client's own.
            let read = functions::account::GetBotBusinessConnection::from_bytes(&r.body).unwrap();
            let connection = types::BotBusinessConnection {
                disabled: false,
                connection_id: read.connection_id,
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
        REQUESTS
            .contains(&id)
            .then(|| vec![Reply::Error(400, "REFUSED".into())])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("message-replies");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[
                raw_user(8, "Bob", None, false),
                raw_user(9, "Robot", None, true),
            ],
            &[supergroup()],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_message_replies.json")).unwrap();
    let photo_id = vectors["photo_id"].as_str().unwrap().to_string();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 35);

    let private = message(8, ChatType::Private, None, None);
    let bot = message(9, ChatType::Bot, None, None);
    let group = message(SUPERGROUP, ChatType::Supergroup, None, None);
    let topic = message(SUPERGROUP, ChatType::Supergroup, Some(3), None);
    let business = message(8, ChatType::Private, None, Some("bc1"));
    let url = |u: &str| InputFile::Url(u.into());
    let photo = || InputFile::FileId(photo_id.clone());
    let text = SendOptions::default;
    let media = SendMediaOptions::default;
    let default = MessageReply::default;
    let in_chat = |quote: Option<bool>| MessageReply {
        quote,
        reply_in_chat_id: Some(8.into()),
    };
    let album = || -> Vec<InputMedia> {
        vec![
            InputMediaPhoto::new(photo()).into(),
            InputMediaPhoto {
                caption: Some("c".into()),
                ..InputMediaPhoto::new(photo())
            }
            .into(),
        ]
    };
    let poll = || vec![InputPollOption::from("A"), InputPollOption::from("B")];

    for case in cases {
        let name = case["case"].as_str().unwrap();
        let before = server.requests().len();
        let refused = match name {
            "text private" => private.reply_text(&client, "hi", default(), text()).await,
            "text bot" => bot.reply_text(&client, "hi", default(), text()).await,
            "text supergroup" => group.reply_text(&client, "hi", default(), text()).await,
            "text no quote" => group.reply_text(&client, "hi", false, text()).await,
            "text quote private" => private.reply_text(&client, "hi", true, text()).await,
            "text other message" | "text other message no quote" => {
                let options = SendOptions {
                    reply_to_message_id: Some(11),
                    ..text()
                };
                let m = if name == "text other message" {
                    &group
                } else {
                    &private
                };
                m.reply_text(&client, "hi", default(), options).await
            }
            "text topic" => topic.reply_text(&client, "hi", default(), text()).await,
            "text topic no quote" => topic.reply_text(&client, "hi", false, text()).await,
            "text business" => business.reply_text(&client, "hi", default(), text()).await,
            "text business given" => {
                let options = SendOptions {
                    business_connection_id: Some("bc2".into()),
                    ..text()
                };
                business.reply_text(&client, "hi", default(), options).await
            }
            "text empty business" => {
                let m = message(8, ChatType::Private, None, Some(""));
                m.reply_text(&client, "hi", default(), text()).await
            }
            "text in chat" => group.reply_text(&client, "hi", in_chat(None), text()).await,
            "text in chat no quote" => {
                group
                    .reply_text(&client, "hi", in_chat(Some(false)), text())
                    .await
            }
            "text options" => {
                let options = SendOptions {
                    parse_mode: Some(ParseMode::Markdown),
                    disable_web_page_preview: true,
                    disable_notification: true,
                    quote_text: Some("q".into()),
                    protect_content: true,
                    allow_paid_broadcast: true,
                    message_effect_id: Some(77),
                    invert_media: true,
                    ..text()
                };
                group
                    .reply_text(&client, "**hi**", default(), options)
                    .await
            }
            "reply" => group.reply(&client, "hi", default(), text()).await,
            "photo" => {
                let options = SendMediaOptions {
                    caption: Some("c".into()),
                    ..media()
                };
                topic
                    .reply_photo(&client, url("https://e.org/p.jpg"), default(), options)
                    .await
            }
            "photo business" => {
                business
                    .reply_photo(&client, photo(), default(), media())
                    .await
            }
            "photo in chat" => {
                group
                    .reply_photo(&client, url("https://e.org/p.jpg"), in_chat(None), media())
                    .await
            }
            "document" => {
                group
                    .reply_document(
                        &client,
                        url("https://e.org/d.pdf"),
                        DocumentAttributes::default(),
                        default(),
                        media(),
                    )
                    .await
            }
            "cached media" => {
                group
                    .reply_cached_media(&client, &photo_id, default(), media())
                    .await
            }
            "cached media business" => {
                business
                    .reply_cached_media(&client, &photo_id, default(), media())
                    .await
            }
            "chat action" | "chat action business" => {
                let m = if name == "chat action" {
                    &topic
                } else {
                    &business
                };
                let done = m
                    .reply_chat_action(
                        &client,
                        ChatAction::Typing,
                        SendChatActionOptions::default(),
                    )
                    .await;
                assert!(done.is_err(), "{name}");
                Err(done.unwrap_err())
            }
            "contact" => {
                let attributes = ContactAttributes {
                    last_name: Some("Lee".into()),
                    ..ContactAttributes::default()
                };
                group
                    .reply_contact(&client, "+1555", "Ann", attributes, default(), media())
                    .await
            }
            "location" => {
                topic
                    .reply_location(
                        &client,
                        1.5,
                        -2.25,
                        LocationAttributes::default(),
                        default(),
                        media(),
                    )
                    .await
            }
            "venue" => {
                let venue = VenueAttributes {
                    title: "Cafe".into(),
                    address: "Street 1".into(),
                    ..VenueAttributes::default()
                };
                business
                    .reply_venue(&client, 1.5, -2.25, venue, default(), media())
                    .await
            }
            "game" | "game business" => {
                let (m, quote) = if name == "game" {
                    (&group, None)
                } else {
                    (&business, Some(true))
                };
                let sent = m
                    .reply_game(&client, "tetris", quote, SendGameOptions::default())
                    .await;
                sent.map(Option::unwrap_or_default)
            }
            "inline bot result" => topic
                .reply_inline_bot_result(
                    &client,
                    987_654_321,
                    "r1",
                    None,
                    SendInlineBotResultOptions::default(),
                )
                .await
                .map(Option::unwrap_or_default),
            "media group" => group
                .reply_media_group(
                    &client,
                    album(),
                    default(),
                    SendMediaGroupOptions::default(),
                )
                .await
                .map(|_| Message::default()),
            "media group business" => {
                let reply = MessageReply {
                    quote: None,
                    reply_in_chat_id: Some(SUPERGROUP.into()),
                };
                business
                    .reply_media_group(&client, album(), reply, SendMediaGroupOptions::default())
                    .await
                    .map(|_| Message::default())
            }
            "poll" => {
                topic
                    .reply_poll(&client, "Q?", poll(), default(), SendPollOptions::default())
                    .await
            }
            "web page" => group
                .reply_web_page(
                    &client,
                    Some("https://w.example"),
                    "see",
                    default(),
                    SendWebPageOptions::default(),
                )
                .await
                .map(Option::unwrap_or_default),
            "web page business" => business
                .reply_web_page(
                    &client,
                    Some("https://w.example"),
                    "",
                    true,
                    SendWebPageOptions::default(),
                )
                .await
                .map(Option::unwrap_or_default),
            other => panic!("unknown case {other}"),
        };
        assert!(refused.is_err(), "{name}: not refused");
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
    }
}

#[tokio::test]
async fn a_message_without_a_chat_is_refused() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("message-replies-no-chat");
    let client = started(&server, &dir).await;
    let before = server.requests().len();
    let lost = Message {
        id: 10,
        ..Message::default()
    };
    assert!(lost
        .reply_text(
            &client,
            "hi",
            MessageReply::default(),
            SendOptions::default()
        )
        .await
        .is_err());
    assert_eq!(server.requests().len(), before);
}
