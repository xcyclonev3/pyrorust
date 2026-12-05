//! pyrofork `Message`'s other bound methods (D173), compared byte for byte
//! with the first request each of pyrofork's makes, refused
//! (tests/vectors/gen_message_bound_vectors.py); and pyrofork's
//! `Message.link` and deprecated `forward_*` accessors.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use pyrorust::methods::media::InputFile;
use pyrorust::types::{
    Chat, ChatType, InlineKeyboardButton, InlineKeyboardMarkup, InputMediaPhoto, Message,
    MessageOrigin, ReplyMarkup, User,
};
use pyrorust::{EditMessageMediaOptions, ForwardOptions, SendOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, input_channel, raw_user, responder, started, updates, WorkDir};

const SUPERGROUP: i64 = -1_000_000_000_400;
const WRAP: u32 =
    functions::InvokeWithBusinessConnection::<functions::help::GetConfig>::CONSTRUCTOR_ID;
const READ: u32 = functions::account::GetBotBusinessConnection::CONSTRUCTOR_ID;
const FORWARD: u32 = functions::messages::ForwardMessages::CONSTRUCTOR_ID;
const CHANNEL_GET: u32 = functions::channels::GetMessages::CONSTRUCTOR_ID;
const CHANNEL_DELETE: u32 = functions::channels::DeleteMessages::CONSTRUCTOR_ID;
const REQUESTS: [u32; 13] = [
    WRAP,
    functions::messages::EditMessage::CONSTRUCTOR_ID,
    FORWARD,
    CHANNEL_DELETE,
    functions::messages::DeleteMessages::CONSTRUCTOR_ID,
    functions::messages::SendReaction::CONSTRUCTOR_ID,
    functions::messages::SendVote::CONSTRUCTOR_ID,
    CHANNEL_GET,
    functions::messages::UpdatePinnedMessage::CONSTRUCTOR_ID,
    functions::messages::TranscribeAudio::CONSTRUCTOR_ID,
    functions::messages::TranslateText::CONSTRUCTOR_ID,
    functions::messages::SummarizeText::CONSTRUCTOR_ID,
    functions::messages::GetMessages::CONSTRUCTOR_ID,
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

/// The random ids of a forward of 0, and the inputChannel of channels.*
/// requests (D57).
fn normalise(body: &[u8]) -> Vec<u8> {
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    match id {
        FORWARD => {
            let mut q = functions::messages::ForwardMessages::from_bytes(body).unwrap();
            q.random_id.iter_mut().for_each(|r| *r = 0);
            q.to_bytes()
        }
        CHANNEL_GET | CHANNEL_DELETE => input_channel(body),
        _ => body.to_vec(),
    }
}

fn message(chat: i64, kind: ChatType, business: Option<&str>) -> Message {
    Message {
        id: 10,
        chat: Some(Box::new(Chat::new(chat, kind))),
        business_connection_id: business.map(Into::into),
        ..Message::default()
    }
}

fn keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup {
        inline_keyboard: vec![vec![InlineKeyboardButton::callback("Go", "go")]],
        ..InlineKeyboardMarkup::default()
    }
}

#[tokio::test]
async fn bound_requests_match_pyrofork() {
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
    let dir = WorkDir::new("message-bound");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(8, "Bob", None, false)], &[supergroup()])
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_message_bound.json")).unwrap();
    let photo_id = vectors["photo_id"].as_str().unwrap().to_string();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 32);

    let group = message(SUPERGROUP, ChatType::Supergroup, None);
    let private = message(8, ChatType::Private, None);
    let business = message(8, ChatType::Private, Some("bc1"));
    let text = SendOptions::default;
    let bc2 = || SendOptions {
        business_connection_id: Some("bc2".into()),
        ..text()
    };
    let photo = || InputMediaPhoto::new(InputFile::FileId(photo_id.clone()));

    for case in cases {
        let name = case["case"].as_str().unwrap();
        let before = server.requests().len();
        let refused = match name {
            "edit text" => {
                let options = SendOptions {
                    disable_web_page_preview: true,
                    ..text()
                };
                group.edit_text(&client, "**hi**", options).await.is_err()
            }
            "edit" => {
                let options = SendOptions {
                    reply_markup: Some(ReplyMarkup::InlineKeyboard(keyboard())),
                    ..text()
                };
                group.edit(&client, "hi", options).await.is_err()
            }
            "edit text business" => business.edit_text(&client, "hi", text()).await.is_err(),
            "edit text business given" => business.edit_text(&client, "hi", bc2()).await.is_err(),
            "edit caption" => {
                let options = SendOptions {
                    invert_media: true,
                    ..text()
                };
                group.edit_caption(&client, "c", options).await.is_err()
            }
            "edit caption business" => business.edit_caption(&client, "c", text()).await.is_err(),
            "edit media" => {
                let media = InputMediaPhoto {
                    caption: Some("p".into()),
                    ..photo()
                };
                group
                    .edit_media(&client, media, EditMessageMediaOptions::default())
                    .await
                    .is_err()
            }
            "edit media business" => business
                .edit_media(&client, photo(), EditMessageMediaOptions::default())
                .await
                .is_err(),
            "edit reply markup" => group
                .edit_reply_markup(&client, Some(keyboard()), None)
                .await
                .is_err(),
            "edit reply markup none" => private
                .edit_reply_markup(&client, None, None)
                .await
                .is_err(),
            "edit reply markup business" => business
                .edit_reply_markup(&client, Some(keyboard()), None)
                .await
                .is_err(),
            "edit reply markup business given" => business
                .edit_reply_markup(&client, Some(keyboard()), Some("bc2"))
                .await
                .is_err(),
            "forward" => group
                .forward(&client, 8, ForwardOptions::default())
                .await
                .is_err(),
            "forward options" => {
                let options = ForwardOptions {
                    message_thread_id: Some(3),
                    disable_notification: true,
                    protect_content: true,
                    drop_author: true,
                    remove_caption: true,
                    ..ForwardOptions::default()
                };
                private.forward(&client, SUPERGROUP, options).await.is_err()
            }
            "delete" => group.delete(&client, true).await.is_err(),
            "delete private" => private.delete(&client, true).await.is_err(),
            "delete no revoke" => private.delete(&client, false).await.is_err(),
            "react" => group.react(&client, "🔥", false).await.is_err(),
            "react big" => private.react(&client, "👍", true).await.is_err(),
            "react retract" => group.react(&client, "", false).await.is_err(),
            "retract vote" => group.retract_vote(&client).await.is_err(),
            "vote" => group.vote(&client, &[1]).await.is_err(),
            "pin" => group.pin(&client, false, false).await.is_err(),
            "pin options" => business.pin(&client, true, true).await.is_err(),
            "pin silent" => private.pin(&client, true, false).await.is_err(),
            "unpin" => business.unpin(&client).await.is_err(),
            "transcribe" => group.transcribe(&client).await.is_err(),
            "translate" => group.translate(&client, "en", None).await.is_err(),
            "translate tone" => private
                .translate(&client, "de", Some("formal"))
                .await
                .is_err(),
            "summarize" => group.summarize(&client, None, None).await.is_err(),
            "summarize options" => private
                .summarize(&client, Some("en"), Some("formal"))
                .await
                .is_err(),
            "get media group" => group.get_media_group(&client).await.is_err(),
            other => panic!("unknown case {other}"),
        };
        assert!(refused, "{name}: not refused");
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

fn chat_type(name: &str) -> ChatType {
    match name {
        "PRIVATE" => ChatType::Private,
        "BOT" => ChatType::Bot,
        "GROUP" => ChatType::Group,
        "SUPERGROUP" => ChatType::Supergroup,
        "CHANNEL" => ChatType::Channel,
        "FORUM" => ChatType::Forum,
        "MONOFORUM" => ChatType::Monoforum,
        other => panic!("unknown chat type {other}"),
    }
}

#[test]
fn links_match_pyrofork() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_message_bound.json")).unwrap();
    let links = vectors["links"].as_array().unwrap();
    assert_eq!(links.len(), 16);
    for link in links {
        let chat = Chat {
            username: link[2].as_str().map(Into::into),
            ..Chat::new(
                link[0].as_i64().unwrap(),
                chat_type(link[1].as_str().unwrap()),
            )
        };
        let message = Message {
            id: 10,
            chat: Some(Box::new(chat)),
            message_thread_id: link[3].as_i64().map(|t| t as i32),
            from_user: link[4].as_i64().map(|id| User {
                id,
                ..User::default()
            }),
            ..Message::default()
        };
        assert_eq!(message.link().as_deref(), link[5].as_str(), "{link}");
    }
    // pyrofork's AttributeErrors: no chat, a private chat without a sender.
    assert_eq!(Message::default().link(), None);
    let alone = message(8, ChatType::Private, None);
    assert_eq!(alone.link(), None);
}

#[test]
#[allow(deprecated)]
fn deprecated_forward_accessors_match_pyrofork() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_message_bound.json")).unwrap();
    let forwards = vectors["forwards"].as_array().unwrap();
    assert_eq!(forwards.len(), 6);
    let date = 1_700_000_000;
    let bob = User {
        id: 8,
        first_name: Some("Bob".into()),
        ..User::default()
    };
    let chat = Chat::new(SUPERGROUP, ChatType::Supergroup);
    for want in forwards {
        let origin = match want["origin"].as_str().unwrap() {
            "user" => Some(MessageOrigin::User {
                date,
                sender_user: Some(bob.clone()),
            }),
            "hidden user" => Some(MessageOrigin::HiddenUser {
                date,
                sender_user_name: "Ann".into(),
            }),
            "chat" => Some(MessageOrigin::Chat {
                date,
                sender_chat: Some(chat.clone()),
                author_signature: Some("sig".into()),
            }),
            "channel" => Some(MessageOrigin::Channel {
                date,
                chat: Some(chat.clone()),
                message_id: 77,
                author_signature: Some("post".into()),
            }),
            "import" => Some(MessageOrigin::Import {
                date,
                sender_user_name: Some("Old".into()),
            }),
            "none" => None,
            other => panic!("unknown origin {other}"),
        };
        let m = Message {
            id: 10,
            forward_origin: origin.map(Box::new),
            ..Message::default()
        };
        let got = json!({
            "origin": want["origin"],
            "from": m.forward_from().map(|u| u.id),
            "sender_name": m.forward_sender_name(),
            "from_chat": m.forward_from_chat().map(|c| c.id),
            "from_message_id": m.forward_from_message_id(),
            "signature": m.forward_signature(),
            "has_date": m.forward_date() == Some(date),
        });
        assert_eq!(&got, want);
    }
}

#[tokio::test]
async fn a_message_without_a_chat_is_refused() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("message-bound-no-chat");
    let client = started(&server, &dir).await;
    let before = server.requests().len();
    let lost = Message {
        id: 10,
        ..Message::default()
    };
    assert!(lost.delete(&client, true).await.is_err());
    assert!(lost.pin(&client, false, false).await.is_err());
    assert!(lost
        .edit_text(&client, "hi", SendOptions::default())
        .await
        .is_err());
    assert_eq!(server.requests().len(), before);
}
