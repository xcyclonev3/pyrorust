//! Bound methods of chats, users, gifts and queries (D182), compared byte
//! for byte with the first request each of pyrofork's makes, refused
//! (tests/vectors/gen_object_bound_vectors.py); and pyrofork's
//! `Chat.full_name` and `User.mention`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::HashSet;

use pyrorust::methods::media::InputFile;
use pyrorust::parser::ParseMode;
use pyrorust::types::{
    CallbackQuery, Chat, ChatPrivileges, ChatType, EphemeralMessage, Gift, InlineKeyboardButton,
    InlineKeyboardMarkup, InlineQuery, InputMediaPhoto, Message, User,
};
use pyrorust::{
    AnswerCallbackOptions, AnswerInlineQueryOptions, CallbackEditOptions, GetChatMembersOptions,
    InputChatPermissions,
};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::Value;

use common::{golden, raw_user, responder, started, updates, WorkDir};

const SUPERGROUP: i64 = -1_000_000_000_400;
const READ: u32 = functions::account::GetBotBusinessConnection::CONSTRUCTOR_ID;

fn vectors() -> Value {
    serde_json::from_str(include_str!("vectors/pyrofork_object_bound.json")).unwrap()
}

/// The constructor of a request.
fn constructor(hex_str: &str) -> u32 {
    let bytes = hex::decode(&hex_str[..8]).unwrap();
    u32::from_le_bytes(bytes.try_into().unwrap())
}

/// pyrofork sends `resolve_peer`'s InputPeer* where the schema wants an
/// InputChannel / InputUser; pyrorust sends those (D57). Same fields, other
/// constructor ids: both sides are compared with the InputPeer* ids. And
/// pyrofork's bare InputPeer of messages.markDialogUnread, whose
/// InputDialogPeer pyrorust sends (D74).
fn normalise(body: &[u8]) -> String {
    const INPUT_DIALOG_PEER: [u8; 4] = 0xfcaa_feb7_u32.to_le_bytes();
    const SWAPS: [(u32, u32); 3] = [
        (0xf35a_ec28, 0x27bc_bbfc), // inputChannel → inputPeerChannel
        (0xf211_58c6, 0xdde8_a54c), // inputUser → inputPeerUser
        (0xf7c1_b13f, 0x7da0_7ec9), // inputUserSelf → inputPeerSelf
    ];
    let mut out = body.to_vec();
    if body[..4] == functions::messages::MarkDialogUnread::CONSTRUCTOR_ID.to_le_bytes()
        && body[8..12] != INPUT_DIALOG_PEER
    {
        // flags, peer
        out.splice(8..8, INPUT_DIALOG_PEER);
    }
    for i in (4..out.len().saturating_sub(3)).step_by(4) {
        for (from, to) in SWAPS {
            if out[i..i + 4] == from.to_le_bytes() {
                out[i..i + 4].copy_from_slice(&to.to_le_bytes());
            }
        }
    }
    hex::encode(out)
}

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
    c.username = Some("grp".into());
    enums::Chat::Channel(c)
}

/// Another public supergroup, "grp2".
fn other_group() -> enums::Chat {
    let enums::Chat::Channel(mut c) = supergroup() else {
        panic!("not a channel")
    };
    c.id = 401;
    c.access_hash = Some(5);
    c.username = Some("grp2".into());
    enums::Chat::Channel(c)
}

fn keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup {
        inline_keyboard: vec![vec![InlineKeyboardButton::callback("Go", "go")]],
        ..InlineKeyboardMarkup::default()
    }
}

fn query(message: Option<Message>, inline: Option<&str>) -> CallbackQuery {
    CallbackQuery {
        id: 123,
        from_user: Some(bob()),
        chat_instance: Some(1),
        message: message.map(Box::new),
        inline_message_id: inline.map(Into::into),
        data: Some(b"go".to_vec()),
        ..CallbackQuery::default()
    }
}

fn bob() -> User {
    User {
        id: 8,
        first_name: Some("Bob".into()),
        ..User::default()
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

#[tokio::test]
async fn bound_requests_match_pyrofork() {
    let v = vectors();
    let cases = v["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 53);
    let requests: HashSet<u32> = cases
        .iter()
        .flat_map(|c| c["requests"].as_array().unwrap())
        .map(|r| constructor(r.as_str().unwrap()))
        .collect();
    let known = requests.clone();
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
        known
            .contains(&id)
            .then(|| vec![Reply::Error(400, "REFUSED".into())])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("object-bound");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[
                raw_user(8, "Bob", None, false),
                raw_user(9, "Cy", None, false),
            ],
            &[supergroup(), other_group()],
        )
        .unwrap();
    let photo_id = v["photo_id"].as_str().unwrap().to_string();
    let inline_id = v["inline_message_id"].as_str().unwrap().to_string();

    let group = Chat {
        username: Some("grp".into()),
        ..Chat::new(SUPERGROUP, ChatType::Supergroup)
    };
    let plain_group = Chat::new(SUPERGROUP, ChatType::Supergroup);
    let private = Chat::new(8, ChatType::Private);
    let user = bob();
    let gift = Gift {
        id: 77,
        message_id: Some(5),
        ..Gift::default()
    };
    let in_group = query(Some(message(SUPERGROUP, ChatType::Supergroup, None)), None);
    let in_business = query(Some(message(8, ChatType::Private, Some("bc1"))), None);
    let inline = query(None, Some(&inline_id));
    // An ephemeral message is edited before the message under it.
    let in_ephemeral = CallbackQuery {
        ephemeral_message: Some(Box::new(EphemeralMessage {
            receiver: Some(bob()),
            ..EphemeralMessage::deleted(3, Chat::new(SUPERGROUP, ChatType::Supergroup))
        })),
        ..query(Some(message(SUPERGROUP, ChatType::Supergroup, None)), None)
    };
    let inline_query = InlineQuery {
        id: 456,
        from_user: bob(),
        query: "q".into(),
        offset: String::new(),
        chat_type: Some(ChatType::Private),
        location: None,
    };
    let photo = || InputMediaPhoto {
        caption: Some("p".into()),
        ..InputMediaPhoto::new(InputFile::FileId(photo_id.clone()))
    };
    let edit = CallbackEditOptions::default;
    let until = 1_800_000_000;

    for case in cases {
        let name = case["case"].as_str().unwrap();
        let before = server.requests().len();
        let refused = match name {
            "chat archive" => group.archive(&client).await.is_err(),
            "chat unarchive" => private.unarchive(&client).await.is_err(),
            "chat set title" => group.set_title(&client, "T").await.is_err(),
            "chat set description" => group.set_description(&client, "D").await.is_err(),
            "chat ban member" => group.ban_member(&client, 8, 0, false).await.is_err(),
            "chat ban member until" => group.ban_member(&client, 8, until, true).await.is_err(),
            "chat unban member" => group.unban_member(&client, 8).await.is_err(),
            "chat restrict member" => {
                let permissions = InputChatPermissions {
                    can_send_messages: Some(true),
                    ..InputChatPermissions::default()
                };
                group
                    .restrict_member(&client, 8, permissions, 0)
                    .await
                    .is_err()
            }
            // pyrofork's ChatPermissions() without arguments denies all.
            "chat restrict member until" => {
                let permissions = InputChatPermissions {
                    all_perms: Some(false),
                    ..InputChatPermissions::default()
                };
                group
                    .restrict_member(&client, 8, permissions, until)
                    .await
                    .is_err()
            }
            "chat promote member" => group.promote_member(&client, 8, None, None).await.is_err(),
            "chat promote member title" => {
                let privileges = ChatPrivileges {
                    can_pin_messages: true,
                    ..ChatPrivileges::default()
                };
                group
                    .promote_member(&client, 8, Some(privileges), Some("Boss"))
                    .await
                    .is_err()
            }
            "chat join" => group.join(&client).await.is_err(),
            "chat join by id" => plain_group.join(&client).await.is_err(),
            // By its username, whichever chat that is.
            "chat join other username" => {
                let chat = Chat {
                    username: Some("grp2".into()),
                    ..Chat::new(SUPERGROUP, ChatType::Supergroup)
                };
                chat.join(&client).await.is_err()
            }
            "chat leave" => group.leave(&client).await.is_err(),
            "chat export invite link" => group.export_invite_link(&client).await.is_err(),
            "chat get member" => group.get_member(&client, 8).await.is_err(),
            "chat get members" => group
                .get_members(&client, GetChatMembersOptions::default())
                .await
                .is_err(),
            "chat get members query" => {
                let options = GetChatMembersOptions {
                    query: "bo".into(),
                    limit: 5,
                    ..GetChatMembersOptions::default()
                };
                group.get_members(&client, options).await.is_err()
            }
            "chat add members" => group.add_members(&client, [8, 9], 100).await.is_err(),
            "chat mark unread" => group.mark_unread(&client).await.is_err(),
            "chat set protected content" => {
                group.set_protected_content(&client, true).await.is_err()
            }
            "chat unpin all messages" => group.unpin_all_messages(&client).await.is_err(),
            "user archive" => user.archive(&client).await.is_err(),
            "user unarchive" => user.unarchive(&client).await.is_err(),
            "user block" => user.block(&client).await.is_err(),
            "user unblock" => user.unblock(&client).await.is_err(),
            "user common chats" => user.get_common_chats(&client).await.is_err(),
            "gift show" => gift.show(&client).await.is_err(),
            "gift hide" => gift.hide(&client).await.is_err(),
            "gift convert" => gift.convert(&client).await.is_err(),
            "gift upgrade" => gift.upgrade(&client).await.is_err(),
            "gift transfer" => gift.transfer(&client, 9).await.is_err(),
            "gift wear" => gift.wear(&client).await.is_err(),
            "inline answer" => {
                let options = AnswerInlineQueryOptions {
                    cache_time: 10,
                    is_personal: true,
                    next_offset: "n".into(),
                    ..AnswerInlineQueryOptions::default()
                };
                inline_query.answer(&client, vec![], options).await.is_err()
            }
            "callback answer" => in_group
                .answer(&client, AnswerCallbackOptions::default())
                .await
                .is_err(),
            "callback answer options" => {
                let options = AnswerCallbackOptions {
                    text: Some("hi".into()),
                    show_alert: true,
                    url: Some("https://u.example".into()),
                    cache_time: 5,
                };
                in_group.answer(&client, options).await.is_err()
            }
            "callback edit text" => {
                let options = CallbackEditOptions {
                    disable_web_page_preview: true,
                    reply_markup: Some(keyboard()),
                    ..edit()
                };
                in_group
                    .edit_message_text(&client, "**t**", options)
                    .await
                    .is_err()
            }
            "callback edit text business" => in_business
                .edit_message_text(&client, "t", edit())
                .await
                .is_err(),
            "callback edit text inline" => {
                let options = CallbackEditOptions {
                    reply_markup: Some(keyboard()),
                    ..edit()
                };
                inline
                    .edit_message_text(&client, "t", options)
                    .await
                    .is_err()
            }
            // pyrofork's edit_message_caption has link previews on.
            "callback edit caption" => {
                let options = CallbackEditOptions {
                    disable_web_page_preview: true,
                    ..edit()
                };
                in_group
                    .edit_message_caption(&client, "c", options)
                    .await
                    .is_err()
            }
            // pyrofork's edit_message_caption takes a business connection
            // and drops it: the message's.
            "callback edit caption business given" => in_business
                .edit_message_caption(&client, "c", edit())
                .await
                .is_err(),
            "callback edit media" => in_group
                .edit_message_media(&client, photo(), Some(keyboard()), None)
                .await
                .is_err(),
            "callback edit media business given" => in_business
                .edit_message_media(&client, photo(), None, Some("bc2"))
                .await
                .is_err(),
            "callback edit media inline" => inline
                .edit_message_media(&client, photo(), None, None)
                .await
                .is_err(),
            "callback edit reply markup" => in_group
                .edit_message_reply_markup(&client, Some(keyboard()), None)
                .await
                .is_err(),
            "callback edit reply markup business" => in_business
                .edit_message_reply_markup(&client, Some(keyboard()), None)
                .await
                .is_err(),
            "callback edit reply markup business given" => in_business
                .edit_message_reply_markup(&client, None, Some("bc2"))
                .await
                .is_err(),
            "callback edit reply markup inline" => inline
                .edit_message_reply_markup(&client, Some(keyboard()), None)
                .await
                .is_err(),
            "callback edit text ephemeral" => {
                let options = CallbackEditOptions {
                    reply_markup: Some(keyboard()),
                    ..edit()
                };
                in_ephemeral
                    .edit_message_text(&client, "**t**", options)
                    .await
                    .is_err()
            }
            "callback edit caption ephemeral" => in_ephemeral
                .edit_message_caption(&client, "c", edit())
                .await
                .is_err(),
            "callback edit media ephemeral" => in_ephemeral
                .edit_message_media(&client, photo(), None, None)
                .await
                .is_err(),
            "callback edit reply markup ephemeral" => in_ephemeral
                .edit_message_reply_markup(&client, Some(keyboard()), None)
                .await
                .is_err(),
            other => panic!("unknown case {other}"),
        };
        assert!(refused, "{name}: not refused");
        let sent: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| requests.contains(&r.constructor_id()))
            .map(|r| normalise(&r.body))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| normalise(&hex::decode(r.as_str().unwrap()).unwrap()))
            .collect();
        assert_eq!(sent, expected, "{name}");
    }
    client.stop().await;
}

#[tokio::test]
async fn a_gift_without_its_message_is_refused_before_a_request() {
    // pyrofork sends a message id of None and fails on it; pyrorust says so
    // first.
    let gift = Gift {
        id: 77,
        ..Gift::default()
    };
    let serve = responder(|_: &ReceivedRequest| None);
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("object-bound-gift");
    let client = started(&server, &dir).await;
    let before = server.requests().len();
    for refused in [
        gift.show(&client).await.is_err(),
        gift.hide(&client).await.is_err(),
        gift.convert(&client).await.is_err(),
        gift.upgrade(&client).await.is_err(),
        gift.transfer(&client, 9).await.is_err(),
    ] {
        assert!(refused);
    }
    assert_eq!(server.requests().len(), before);
    // A query without a message or a chat: nothing to edit.
    let alone = query(None, None);
    assert!(alone
        .edit_message_reply_markup(&client, None, None)
        .await
        .is_err());
    let chatless = query(Some(Message::default()), None);
    assert!(chatless
        .edit_message_text(&client, "t", CallbackEditOptions::default())
        .await
        .is_err());
    assert_eq!(server.requests().len(), before);
    client.stop().await;
}

#[test]
fn full_names_match_pyrofork() {
    let v = vectors();
    let names = v["full_names"].as_array().unwrap();
    assert_eq!(names.len(), 7);
    let text = |x: &Value| x.as_str().map(String::from);
    for name in names {
        let chat = Chat {
            first_name: text(&name[0]),
            last_name: text(&name[1]),
            title: text(&name[2]),
            ..Chat::new(1, ChatType::Private)
        };
        assert_eq!(chat.full_name(), text(&name[3]), "{name}");
    }
}

#[test]
fn mentions_match_pyrofork() {
    let v = vectors();
    let mentions = v["mentions"].as_array().unwrap();
    assert_eq!(mentions.len(), 16);
    for mention in mentions {
        let user = User {
            id: 8,
            first_name: mention[0].as_str().map(String::from),
            ..User::default()
        };
        let style = match mention[1].as_str().unwrap() {
            "DEFAULT" => ParseMode::Default,
            "HTML" => ParseMode::Html,
            "MARKDOWN" => ParseMode::Markdown,
            "DISABLED" => ParseMode::Disabled,
            other => panic!("unknown style {other}"),
        };
        assert_eq!(
            user.mention(style),
            mention[2].as_str().unwrap(),
            "{mention}"
        );
        assert_eq!(
            user.mention_as("x <y>", style),
            mention[3].as_str().unwrap(),
            "{mention}"
        );
    }
}
