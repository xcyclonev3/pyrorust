//! Message fields beyond those of tests/messages.rs, compared with pyrofork's
//! `Message._parse` (tests/vectors/gen_message_field_vectors.py): the simple
//! service payloads of every MessageAction constructor and of targeted
//! cases, and the reply, sender tag, summary language, effect and guest
//! caller fields of messages.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::HashMap;

use pyrorust::types::{
    BotAllowed, Chat, ChatJoinType, ChatType, Document, Message, MessageSender, PollOption,
    RequestedChats, TextQuote, User,
};
use pyrorust::{RawUpdate, Update};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::FakeServer;
use pyrorust_tl::{enums, types, Deserializable};

use common::{responder, started, WorkDir, BOT_ID};
use serde_json::{json, Map, Value};

fn read<T: Deserializable>(hex_data: &str) -> T {
    T::from_bytes(&hex::decode(hex_data).unwrap()).unwrap()
}

fn join_type(t: ChatJoinType) -> &'static str {
    match t {
        ChatJoinType::ByAdd => "BY_ADD",
        ChatJoinType::ByLink => "BY_LINK",
        ChatJoinType::ByRequest => "BY_REQUEST",
        ChatJoinType::ByCommunity => "BY_COMMUNITY",
        other => panic!("unknown join type {other:?}"),
    }
}

fn user(u: &Option<User>) -> Value {
    json!(u.as_ref().map(|u| u.id))
}

fn chat_type(t: ChatType) -> &'static str {
    match t {
        ChatType::Community => "COMMUNITY",
        ChatType::Group => "GROUP",
        ChatType::Channel => "CHANNEL",
        other => panic!("unexpected chat type {other:?}"),
    }
}

fn chat(c: &Chat) -> Value {
    let kind = chat_type(c.kind);
    json!(["chat", c.id, kind, c.title])
}

fn document(d: &Option<Document>) -> Value {
    json!(d
        .as_ref()
        .map(|d| json!([d.info.file_unique_id, d.file_name])))
}

fn poll_option(o: &PollOption) -> Value {
    json!([o.text, o.voter_count, o.data.as_ref().map(hex::encode)])
}

fn bot_allowed(b: &BotAllowed) -> Value {
    json!([
        b.attach_menu,
        b.from_request,
        b.domain,
        b.app.as_ref().map(|a| json!([
            a.id,
            a.short_name,
            a.title,
            a.description,
            a.photo.as_ref().map(|p| p.file_unique_id.clone()),
            document(&a.document),
        ])),
        user(&b.inviter),
    ])
}

fn photo(p: &Option<pyrorust::types::Photo>) -> Value {
    json!(p.as_ref().map(|p| p.file_unique_id.clone()))
}

fn quote(q: &TextQuote) -> Value {
    json!([
        q.text,
        q.entities.as_ref().map(|e| e
            .iter()
            .map(|e| json!([format!("{:?}", e.kind).to_uppercase(), e.offset, e.length]))
            .collect::<Vec<_>>()),
        q.position,
        q.is_manual,
    ])
}

fn shared(r: &RequestedChats) -> Value {
    json!([
        r.button_id,
        r.chats.as_ref().map(|c| c
            .iter()
            .map(|c| json!([
                c.chat_id,
                chat_type(c.chat_type),
                c.name,
                c.username,
                photo(&c.photo)
            ]))
            .collect::<Vec<_>>()),
        r.users.as_ref().map(|u| u
            .iter()
            .map(|u| json!([
                u.user_id,
                u.first_name,
                u.last_name,
                u.username,
                photo(&u.photo)
            ]))
            .collect::<Vec<_>>()),
    ])
}

/// The fields as the generator describes them: those set, users by id.
fn describe(m: &Message) -> Value {
    let mut out = Map::new();
    let mut put = |name: &str, value: Value| {
        if !value.is_null() && value != json!(false) {
            out.insert(name.to_string(), value);
        }
    };
    put(
        "new_chat_members",
        json!(m
            .new_chat_members
            .as_ref()
            .map(|u| u.iter().map(|u| u.id).collect::<Vec<_>>())),
    );
    put("chat_join_type", json!(m.chat_join_type.map(join_type)));
    put("chat_joined_by_request", json!(m.chat_joined_by_request));
    put(
        "left_chat_member",
        json!(m.left_chat_member.as_ref().map(|u| u.id)),
    );
    put("new_chat_title", json!(m.new_chat_title));
    put("delete_chat_photo", json!(m.delete_chat_photo));
    put("migrate_to_chat_id", json!(m.migrate_to_chat_id));
    put("migrate_from_chat_id", json!(m.migrate_from_chat_id));
    put("group_chat_created", json!(m.group_chat_created));
    put("channel_chat_created", json!(m.channel_chat_created));
    put("boosts_applied", json!(m.boosts_applied));
    put("contact_registered", json!(m.contact_registered));
    put("screenshot_taken", json!(m.screenshot_taken));
    put("paid_messages_waived", json!(m.paid_messages_waived));
    put("general_topic_hidden", json!(m.general_topic_hidden));
    put("general_topic_unhidden", json!(m.general_topic_unhidden));
    put("forum_topic_closed", json!(m.forum_topic_closed));
    put("forum_topic_reopened", json!(m.forum_topic_reopened));
    put("video_chat_started", json!(m.video_chat_started));
    put(
        "chat_removed_from_community",
        json!(m.chat_removed_from_community),
    );
    put("sender_tag", json!(m.sender_tag));
    put("summary_language_code", json!(m.summary_language_code));
    put("effect_id", json!(m.effect_id));
    put("reply_to_story_id", json!(m.reply_to_story_id));
    put("reply_to_story_user_id", json!(m.reply_to_story_user_id));
    put("reply_to_story_chat_id", json!(m.reply_to_story_chat_id));
    put("reply_to_chat_id", json!(m.reply_to_chat_id));
    put(
        "reply_to_poll_option_data",
        json!(m.reply_to_poll_option_data.as_ref().map(hex::encode)),
    );
    put(
        "guest_bot_caller",
        match m.guest_bot_caller.as_deref() {
            Some(MessageSender::User(u)) => json!(["user", u.id]),
            Some(MessageSender::Chat(c)) => json!(["chat", c.id]),
            None => Value::Null,
        },
    );
    put("reply_to_message_id", json!(m.reply_to_message_id));
    put(
        "forum_topic_created",
        json!(m.forum_topic_created.as_ref().map(|t| json!([
            t.id,
            t.title,
            t.icon_color,
            t.custom_emoji_id
        ]))),
    );
    put(
        "forum_topic_edited",
        json!(m.forum_topic_edited.as_deref().map(|t| json!([
            t.title,
            t.icon_color,
            t.custom_emoji_id,
            t.is_closed,
            t.is_hidden
        ]))),
    );
    put(
        "video_chat_scheduled",
        json!(m.video_chat_scheduled.map(|v| json!([v.start_date]))),
    );
    put(
        "video_chat_ended",
        json!(m.video_chat_ended.map(|v| json!([v.duration]))),
    );
    put(
        "video_chat_members_invited",
        json!(m.video_chat_members_invited.as_ref().map(|v| json!([v
            .users
            .iter()
            .map(|u| u.id)
            .collect::<Vec<_>>()]))),
    );
    put(
        "web_app_data",
        json!(m
            .web_app_data
            .as_ref()
            .map(|w| json!([w.data, w.button_text]))),
    );
    put(
        "chat_theme_updated",
        json!(m.chat_theme_updated.as_deref().map(|t| json!([t.emoticon]))),
    );
    put(
        "bot_allowed",
        json!(m.bot_allowed.as_deref().map(bot_allowed)),
    );
    put(
        "giveaway_launched",
        json!(m.giveaway_launched.map(|g| json!([g.stars]))),
    );
    put(
        "poll_option_added",
        json!(m.poll_option_added.as_deref().map(poll_option)),
    );
    put(
        "poll_option_deleted",
        json!(m.poll_option_deleted.as_deref().map(poll_option)),
    );
    put(
        "chat_added_to_community",
        json!(m.chat_added_to_community.as_deref().map(chat)),
    );
    put(
        "chat_joined_from_community",
        json!(m.chat_joined_from_community.as_deref().map(chat)),
    );
    put(
        "managed_bot_created",
        json!(m
            .managed_bot_created
            .as_deref()
            .map(|b| json!([user(&b.bot), user(&b.manager_bot)]))),
    );
    put(
        "chat_owner_left",
        json!(m
            .chat_owner_left
            .as_ref()
            .map(|o| json!([user(&o.new_owner)]))),
    );
    put(
        "chat_owner_changed",
        json!(m
            .chat_owner_changed
            .as_ref()
            .map(|o| json!([user(&o.new_owner)]))),
    );
    put(
        "chat_has_protected_content_toggled",
        json!(m.chat_has_protected_content_toggled.map(|t| json!([
            t.request_message_id,
            t.old_has_protected_content,
            t.new_has_protected_content
        ]))),
    );
    put(
        "chat_has_protected_content_disable_requested",
        json!(m
            .chat_has_protected_content_disable_requested
            .map(|r| json!([r.is_expired]))),
    );
    put(
        "game_high_score",
        json!(m
            .game_high_score
            .as_deref()
            .map(|g| json!([user(&g.user), g.score, g.position]))),
    );
    put("quote", json!(m.quote.as_deref().map(quote)));
    put("chats_shared", json!(m.chats_shared.as_deref().map(shared)));
    Value::Object(out)
}

/// pyrofork's expected fields, with what pyrorust does on purpose: the
/// flags of a bot invite are false, not None, and a chat theme has its emoji
/// (D156).
fn expected(case: &Value) -> Value {
    let mut fields = case["fields"].clone();
    if let Some(Value::Array(b)) = fields.get_mut("bot_allowed") {
        for flag in &mut b[..2] {
            if flag.is_null() {
                *flag = json!(false);
            }
        }
    }
    if let Some(theme) = fields.get_mut("chat_theme_updated") {
        *theme = json!([case["theme_emoticon"]]);
    }
    fields
}

/// Where pyrorust differs on purpose (D155).
fn expected_difference(case: &str) -> Option<Value> {
    match case {
        // pyrofork's [None]: a user that isn't there is left out.
        "joined by link without sender" => {
            Some(json!({"chat_join_type": "BY_LINK", "new_chat_members": []}))
        }
        // pyrofork's Str(None): the text "None" (D157).
        "quote without offset and text" => {
            Some(json!({"quote": [null, null, 0, true], "reply_to_message_id": 4}))
        }
        _ => None,
    }
}

fn vectors() -> Value {
    serde_json::from_str(include_str!("vectors/pyrofork_message_fields.json")).unwrap()
}

fn users(vectors: &Value) -> HashMap<i64, enums::User> {
    vectors["users"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            let user: enums::User = read(u.as_str().unwrap());
            let id = match &user {
                enums::User::User(u) => u.id,
                enums::User::UserEmpty(u) => u.id,
            };
            (id, user)
        })
        .collect()
}

/// pyrofork's manager bot of a message the bot receives is `client.me`: the
/// client fills it in (the parser has no client).
#[tokio::test]
async fn the_manager_bot_of_a_received_message_is_the_client() {
    let vectors = vectors();
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("managed-bot-created");
    let client = started(&server, &dir).await;
    for (case, manager) in [("managed bot received", BOT_ID), ("managed bot sent", 7)] {
        let raw = vectors["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["case"] == case)
            .unwrap();
        let update = RawUpdate {
            update: types::UpdateNewMessage {
                message: read(raw["raw"].as_str().unwrap()),
                pts: 1,
                pts_count: 1,
            }
            .into(),
            users: users(&vectors),
            chats: HashMap::new(),
        };
        let Some(Update::NewMessage(m)) = client.parse_update(&update).await else {
            panic!("no message")
        };
        let created = m.managed_bot_created.unwrap();
        assert_eq!(created.bot.map(|b| b.id), Some(7), "{case}");
        assert_eq!(created.manager_bot.map(|b| b.id), Some(manager), "{case}");
    }
    client.stop().await;
}

#[test]
fn message_fields_parse_like_pyrofork() {
    let vectors = vectors();
    let users = users(&vectors);
    let chats: HashMap<i64, enums::Chat> = vectors["chats"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let chat: enums::Chat = read(c.as_str().unwrap());
            let id = match &chat {
                enums::Chat::Channel(c) => c.id,
                enums::Chat::Community(c) => c.id,
                _ => panic!("not a channel or community"),
            };
            (id, chat)
        })
        .collect();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 236);
    let mut compared = 0;
    for case in cases {
        let name = case["case"].as_str().unwrap();
        if case.get("error").is_some() {
            // pyrofork fails on it; tests/messages.rs checks what pyrorust does.
            continue;
        }
        let raw: enums::Message = read(case["raw"].as_str().unwrap());
        let got = describe(&Message::from_raw(&raw, &users, &chats));
        let want = expected_difference(name).unwrap_or_else(|| expected(case));
        assert_eq!(got, want, "{name}");
        compared += 1;
    }
    assert!(compared > 200, "{compared}");
}

/// The rare payloads are boxed: a big Message overflows the stack of the
/// deep futures that carry it in debug builds (D156).
#[test]
fn a_message_stays_small() {
    let size = std::mem::size_of::<Message>();
    assert!(size <= 4000, "Message is {size} bytes");
}

/// pyrofork `RequestedUser.full_name`: the names that are set, or none.
#[test]
fn requested_users_have_full_names() {
    let user = |first: Option<&str>, last: Option<&str>| pyrorust::types::RequestedUser {
        user_id: 7,
        first_name: first.map(str::to_string),
        last_name: last.map(str::to_string),
        username: None,
        photo: None,
    };
    assert_eq!(
        user(Some("A"), Some("B")).full_name().as_deref(),
        Some("A B")
    );
    assert_eq!(user(None, Some("B")).full_name().as_deref(), Some("B"));
    assert_eq!(user(Some(""), Some("B")).full_name().as_deref(), Some("B"));
    assert_eq!(user(Some("A"), None).full_name().as_deref(), Some("A"));
    assert_eq!(user(None, None).full_name(), None);
}
