//! Copying messages (pyrofork `copy_message` / `Message.copy`): the send
//! requests of copied texts and their link previews, media, contacts,
//! locations, venues, dice, polls, games, stories and keyboards, compared
//! byte for byte with pyrofork's (tests/vectors/gen_copy_vectors.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::HashMap;

use pyrorust::parser::ParseMode;
use pyrorust::types::{
    InlineKeyboardButton, InlineKeyboardMarkup, MessageEntity, MessageEntityType, ReplyMarkup,
};
use pyrorust::{
    ClientError, CopyOptions, CopyReplyMarkup, GetMessagesOptions, MessageIds, PeerRef,
};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_storage::{PeerKind, PeerRecord};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

use common::{peer_user, raw_message, responder, started, updates, WorkDir, USER_ID};

const SENDS: [u32; 2] = [
    functions::messages::SendMessage::CONSTRUCTOR_ID,
    functions::messages::SendMedia::CONSTRUCTOR_ID,
];

/// Serves the messages of `answers` by id, knows no user but the bot itself
/// and users 997-999, and answers the sends with a new message.
fn serve(answers: HashMap<i32, Vec<u8>>) -> pyrorust_session::testing::Responder {
    responder(move |r: &ReceivedRequest| match r.constructor_id() {
        functions::messages::GetMessages::CONSTRUCTOR_ID => {
            let q = functions::messages::GetMessages::from_bytes(&r.body).unwrap();
            let [enums::InputMessage::InputMessageID(m)] = q.id.as_slice() else {
                panic!("unexpected getMessages {q:?}");
            };
            Some(vec![Reply::Result(answers[&m.id].clone())])
        }
        functions::users::GetUsers::CONSTRUCTOR_ID => {
            let q = functions::users::GetUsers::from_bytes(&r.body).unwrap();
            if q.id == [enums::InputUser::InputUserSelf] {
                None
            } else {
                // Telegram knows users 997-999 only.
                let found: Vec<enums::User> =
                    q.id.iter()
                        .filter_map(|u| match u {
                            enums::InputUser::InputUser(u) if (997..=999).contains(&u.user_id) => {
                                Some(u.user_id)
                            }
                            _ => None,
                        })
                        .map(|id| {
                            let enums::User::User(mut u) = common::raw_user(id, "F", None, false)
                            else {
                                unreachable!()
                            };
                            u.access_hash = Some(id * 10);
                            enums::User::User(u)
                        })
                        .collect();
                Some(vec![Reply::Result(found.to_bytes())])
            }
        }
        id if SENDS.contains(&id) => {
            let update = types::UpdateNewMessage {
                message: raw_message(100, peer_user(USER_ID), "", true),
                pts: 2,
                pts_count: 1,
            };
            Some(vec![Reply::Result(
                updates(vec![update.into()], vec![]).to_bytes(),
            )])
        }
        _ => None,
    })
}

fn sends(server: &FakeServer) -> Vec<ReceivedRequest> {
    server
        .requests()
        .into_iter()
        .filter(|r| SENDS.contains(&r.constructor_id()))
        .collect()
}

/// pyrofork sends an empty `quote_text` when there is no quote; pyrorust
/// leaves it out (D50).
fn without_empty_quote(reply_to: &mut Option<enums::InputReplyTo>) {
    if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = reply_to {
        if r.quote_text.as_deref() == Some("") {
            r.quote_text = None;
        }
    }
}

/// The request with its random ids 0, and D47 / D50 applied to pyrofork's.
fn normalized(body: &[u8], pyrofork: bool) -> Vec<u8> {
    let body = &if pyrofork {
        common::input_users(body)
    } else {
        body.to_vec()
    };
    match u32::from_le_bytes(body[..4].try_into().unwrap()) {
        functions::messages::SendMessage::CONSTRUCTOR_ID => {
            let mut q = functions::messages::SendMessage::from_bytes(body).unwrap();
            q.random_id = 0;
            if pyrofork {
                without_empty_quote(&mut q.reply_to);
            }
            q.to_bytes()
        }
        functions::messages::SendMedia::CONSTRUCTOR_ID => {
            let mut q = functions::messages::SendMedia::from_bytes(body).unwrap();
            q.random_id = 0;
            // A poll's id is random too.
            if let enums::InputMedia::InputMediaPoll(m) = &mut q.media {
                let enums::Poll::Poll(p) = &mut m.poll;
                p.id = 0;
            }
            if pyrofork {
                without_empty_quote(&mut q.reply_to);
            }
            q.to_bytes()
        }
        other => panic!("not a send: {other:#x}"),
    }
}

fn options(name: &str) -> CopyOptions {
    let o = CopyOptions::default;
    match name {
        "text_entities" => CopyOptions {
            reply_to_message_id: Some(42),
            disable_notification: true,
            protect_content: true,
            allow_paid_broadcast: true,
            ..o()
        },
        "text_preview_below" => CopyOptions {
            invert_media: Some(false),
            ..o()
        },
        "text_quote" => CopyOptions {
            reply_to_message_id: Some(42),
            quote_text: Some("<b>q</b> **r**".into()),
            parse_mode: Some(ParseMode::Html),
            ..o()
        },
        "photo_new_caption" => CopyOptions {
            caption: Some("<b>n</b> **m**".into()),
            parse_mode: Some(ParseMode::Html),
            has_spoiler: Some(false),
            reply_markup: CopyReplyMarkup::Remove,
            reply_to_message_id: Some(42),
            reply_to_chat_id: Some(PeerRef::Id(777)),
            message_thread_id: Some(7),
            disable_notification: true,
            schedule_date: Some(common::DATE + 60),
            protect_content: true,
            allow_paid_broadcast: true,
            invert_media: Some(true),
            ..o()
        },
        "photo_caption_entities" => CopyOptions {
            caption: Some("new".into()),
            caption_entities: Some(vec![MessageEntity::new(MessageEntityType::Bold, 0, 3)]),
            ..o()
        },
        "document_caption_removed" => CopyOptions {
            caption: Some(String::new()),
            ..o()
        },
        "sticker" => CopyOptions {
            caption: Some("ignored".into()),
            ..o()
        },
        "location_quote" => CopyOptions {
            reply_to_message_id: Some(3),
            quote_text: Some("<b>q</b>".into()),
            parse_mode: Some(ParseMode::Html),
            protect_content: true,
            disable_notification: true,
            ..o()
        },
        "photo_spoiler_set" => CopyOptions {
            has_spoiler: Some(true),
            ..o()
        },
        "photo_quote_original_markup" => CopyOptions {
            reply_to_message_id: Some(3),
            quote_text: Some("<b>q</b>".into()),
            parse_mode: Some(ParseMode::Html),
            ..o()
        },
        "contact" => CopyOptions {
            reply_to_message_id: Some(42),
            ..o()
        },
        "markup_set" => CopyOptions {
            reply_markup: CopyReplyMarkup::Set(ReplyMarkup::InlineKeyboard(InlineKeyboardMarkup {
                inline_keyboard: vec![vec![InlineKeyboardButton::callback("a", "d")]],
                force_reply: false,
            })),
            ..o()
        },
        "text_manual_preview" => CopyOptions {
            reply_to_message_id: Some(42),
            ..o()
        },
        "poll" => CopyOptions {
            disable_notification: true,
            ..o()
        },
        "poll_new_description" => CopyOptions {
            caption: Some("<b>new</b>".into()),
            parse_mode: Some(ParseMode::Html),
            ..o()
        },
        "game" => CopyOptions {
            reply_to_message_id: Some(42),
            protect_content: true,
            ..o()
        },
        "story" => CopyOptions {
            reply_to_message_id: Some(42),
            schedule_date: Some(common::DATE + 60),
            ..o()
        },
        _ => o(),
    }
}

async fn known_user(client: &pyrorust::Client) {
    client
        .with_storage(|s| {
            s.update_peers(&[PeerRecord {
                id: 777,
                access_hash: 5439,
                kind: PeerKind::User,
                username: None,
                phone_number: None,
            }])
        })
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn copies_match_pyrofork() {
    let v: serde_json::Value =
        serde_json::from_str(include_str!("vectors/pyrofork_copy.json")).unwrap();
    let cases = v["cases"].as_array().unwrap();
    let answers = cases
        .iter()
        .map(|c| {
            let id = i32::try_from(c["message_id"].as_i64().unwrap()).unwrap();
            (id, hex::decode(c["answer"].as_str().unwrap()).unwrap())
        })
        .collect();
    let server = FakeServer::start(TransportKind::Abridged, serve(answers))
        .await
        .unwrap();
    let dir = WorkDir::new("copy-golden");
    let client = started(&server, &dir).await;
    known_user(&client).await;
    let mut checked = 0;
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let id = i32::try_from(case["message_id"].as_i64().unwrap()).unwrap();
        let chat = if name == "text_preview" {
            PeerRef::Id(777)
        } else {
            PeerRef::Me
        };
        let before = sends(&server).len();
        if case["method"] == "copy" {
            let read = GetMessagesOptions {
                replies: 0,
                ..GetMessagesOptions::default()
            };
            let message = client
                .get_messages(777, MessageIds::Ids(vec![id]), read)
                .await
                .unwrap()
                .remove(0);
            message.copy(&client, chat, options(name)).await
        } else {
            client.copy_message(chat, 777, id, options(name)).await
        }
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let sent = sends(&server);
        assert_eq!(sent.len(), before + 1, "{name}: one request");
        let got = normalized(&sent[before].body, false);
        let want = normalized(
            &hex::decode(case["request"].as_str().unwrap()).unwrap(),
            true,
        );
        if got != want {
            let show = |b: &[u8]| match u32::from_le_bytes(b[..4].try_into().unwrap()) {
                functions::messages::SendMessage::CONSTRUCTOR_ID => {
                    format!(
                        "{:?}",
                        functions::messages::SendMessage::from_bytes(b).unwrap()
                    )
                }
                _ => format!(
                    "{:?}",
                    functions::messages::SendMedia::from_bytes(b).unwrap()
                ),
            };
            panic!("{name}:\n got {}\nwant {}", show(&got), show(&want));
        }
        checked += 1;
    }
    assert_eq!(checked, 41);
    client.stop().await;
}

/// A message of user 777 with this media / action.
fn answer(message: enums::Message) -> Vec<u8> {
    let messages: enums::messages::Messages = types::messages::Messages {
        messages: vec![message],
        topics: vec![],
        chats: vec![],
        users: vec![common::raw_user(777, "U", None, false)],
    }
    .into();
    messages.to_bytes()
}

#[tokio::test]
async fn what_cannot_be_copied_is_an_error() {
    let with_media = |id: i32, media: enums::MessageMedia| {
        let enums::Message::Message(mut m) = raw_message(id, peer_user(777), "", false) else {
            unreachable!()
        };
        m.media = Some(media);
        enums::Message::Message(m)
    };
    // pyrofork: "Widgets can't be copied".
    let widget = types::MessageMediaWidget {
        is_copy: false,
        can_query: false,
        background_query: false,
        width: 1,
        height: 1,
        payload: Vec::new(),
        public_data: None,
        public_data_hash: None,
        chat_data: None,
        widget_id: None,
    };
    let answers = HashMap::from([
        (
            1,
            answer(
                types::MessageService {
                    out: false,
                    mentioned: false,
                    media_unread: false,
                    reactions_are_possible: false,
                    silent: false,
                    post: false,
                    legacy: false,
                    id: 1,
                    from_id: None,
                    peer_id: peer_user(777),
                    saved_peer_id: None,
                    reply_to: None,
                    date: common::DATE,
                    action: enums::MessageAction::MessageActionHistoryClear,
                    reactions: None,
                    ttl_period: None,
                }
                .into(),
            ),
        ),
        (
            2,
            answer(
                types::MessageEmpty {
                    id: 2,
                    peer_id: None,
                }
                .into(),
            ),
        ),
        (3, answer(with_media(3, widget.into()))),
    ]);
    let server = FakeServer::start(TransportKind::Abridged, serve(answers))
        .await
        .unwrap();
    let dir = WorkDir::new("copy-errors");
    let client = started(&server, &dir).await;
    known_user(&client).await;
    for id in [1, 2, 3] {
        let result = client
            .copy_message(PeerRef::Me, 777, id, CopyOptions::default())
            .await;
        assert!(
            matches!(result, Err(ClientError::InvalidArgument(_))),
            "{id}: {result:?}"
        );
    }
    assert!(sends(&server).is_empty());
    client.stop().await;
}

/// pyrofork: a poll whose voters are public, which a channel refuses
/// (BROADCAST_PUBLIC_VOTERS_FORBIDDEN), is sent again as an anonymous poll
/// in which users can't add options.
#[tokio::test]
async fn a_poll_a_channel_refuses_is_sent_again_anonymous() {
    let v: serde_json::Value =
        serde_json::from_str(include_str!("vectors/pyrofork_copy.json")).unwrap();
    let poll = v["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "poll")
        .unwrap();
    let answer = hex::decode(poll["answer"].as_str().unwrap()).unwrap();
    let refused = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let first = refused.clone();
    let inner = serve(HashMap::from([(54, answer)]));
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if id == functions::messages::SendMedia::CONSTRUCTOR_ID
            && !first.swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            return Some(vec![Reply::Error(
                400,
                "BROADCAST_PUBLIC_VOTERS_FORBIDDEN".into(),
            )]);
        }
        Some(inner(r))
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("copy-poll-channel");
    let client = started(&server, &dir).await;
    known_user(&client).await;
    client
        .copy_message(PeerRef::Me, 777, 54, CopyOptions::default())
        .await
        .unwrap();
    let polls: Vec<(bool, bool)> = sends(&server)
        .iter()
        .map(|r| {
            let q = functions::messages::SendMedia::from_bytes(&r.body).unwrap();
            let enums::InputMedia::InputMediaPoll(m) = q.media else {
                panic!("not a poll")
            };
            let enums::Poll::Poll(p) = m.poll;
            (p.public_voters, p.open_answers)
        })
        .collect();
    assert_eq!(polls, [(true, true), (false, false)]);
    client.stop().await;
}
