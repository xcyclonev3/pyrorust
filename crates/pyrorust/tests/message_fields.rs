//! Message fields beyond those of tests/messages.rs, compared with pyrofork's
//! `Message._parse` (tests/vectors/gen_message_field_vectors.py): the simple
//! service payloads of every MessageAction constructor and of targeted
//! cases, and the reply, sender tag, summary language, effect and guest
//! caller fields of messages.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::HashMap;

use pyrorust::types::{ChatJoinType, Message, MessageSender};
use pyrorust_tl::{enums, Deserializable};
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
        match &m.guest_bot_caller {
            Some(MessageSender::User(u)) => json!(["user", u.id]),
            Some(MessageSender::Chat(c)) => json!(["chat", c.id]),
            None => Value::Null,
        },
    );
    put("reply_to_message_id", json!(m.reply_to_message_id));
    Value::Object(out)
}

/// Where pyrorust differs on purpose (D155).
fn expected_difference(case: &str) -> Option<Value> {
    match case {
        // pyrofork's [None]: a user that isn't there is left out.
        "joined by link without sender" => {
            Some(json!({"chat_join_type": "BY_LINK", "new_chat_members": []}))
        }
        _ => None,
    }
}

#[test]
fn message_fields_parse_like_pyrofork() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_message_fields.json")).unwrap();
    let users: HashMap<i64, enums::User> = vectors["users"]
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
        .collect();
    let chats: HashMap<i64, enums::Chat> = vectors["chats"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let chat: enums::Chat = read(c.as_str().unwrap());
            let enums::Chat::Channel(ch) = &chat else {
                panic!("not a channel")
            };
            (ch.id, chat)
        })
        .collect();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 187);
    let mut compared = 0;
    for case in cases {
        let name = case["case"].as_str().unwrap();
        if case.get("error").is_some() {
            // pyrofork fails on it; tests/messages.rs checks what pyrorust does.
            continue;
        }
        let raw: enums::Message = read(case["raw"].as_str().unwrap());
        let got = describe(&Message::from_raw(&raw, &users, &chats));
        let want = expected_difference(name).unwrap_or_else(|| case["fields"].clone());
        assert_eq!(got, want, "{name}");
        compared += 1;
    }
    assert!(compared > 170, "{compared}");
}
