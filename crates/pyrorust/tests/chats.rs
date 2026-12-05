//! Chats parsed as pyrofork's `Chat._parse_user_chat` and `Chat._parse_chat`
//! parse them, every field compared (tests/vectors/gen_chat_vectors.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust::types::{Chat, ChatColor, ChatType, ReplyColor};
use pyrorust_tl::{enums, Deserializable};
use serde_json::{json, Value};

fn kind(k: ChatType) -> &'static str {
    match k {
        ChatType::Private => "PRIVATE",
        ChatType::Bot => "BOT",
        ChatType::Group => "GROUP",
        ChatType::Supergroup => "SUPERGROUP",
        ChatType::Channel => "CHANNEL",
        ChatType::Forum => "FORUM",
        ChatType::Monoforum => "MONOFORUM",
        ChatType::Community => "COMMUNITY",
        _ => panic!("a new chat type"),
    }
}

fn color<C: Copy>(c: Option<ChatColor<C>>, value: impl Fn(C) -> i32) -> Value {
    match c {
        Some(c) => json!([c.color.map(value), c.background_emoji_id]),
        None => Value::Null,
    }
}

fn described(chat: Option<Chat>) -> Value {
    let Some(c) = chat else {
        return Value::Null;
    };
    json!({
        "id": c.id,
        "type": kind(c.kind),
        "flags": [
            c.is_verified, c.is_restricted, c.is_creator, c.is_scam, c.is_fake, c.is_support,
            c.is_join_request, c.is_join_to_send, c.is_slowmode_enabled, c.is_collapsed,
            c.has_protected_content
        ],
        "title": c.title,
        "username": c.username,
        "usernames": c.usernames.iter().map(|u| json!([
            u.username, u.editable, u.active, u.deletable, u.expired
        ])).collect::<Vec<_>>(),
        "first_name": c.first_name,
        "last_name": c.last_name,
        "photo": c.photo.as_ref().map(|p| json!([
            p.small_file_id, p.small_photo_unique_id, p.big_file_id, p.big_photo_unique_id,
            p.has_animation, p.is_personal, p.minithumbnail.as_ref().map(hex::encode)
        ])),
        "dc_id": c.dc_id,
        "members_count": c.members_count,
        "join_requests_count": c.join_requests_count,
        "restrictions": c.restrictions.iter().map(|r| json!([r.platform, r.reason, r.text]))
            .collect::<Vec<_>>(),
        "permissions": c.permissions.as_ref().map(|p| json!([
            p.can_send_messages, p.can_pin_messages, p.can_change_info
        ])),
        "reply_color": color(c.reply_color, ReplyColor::value),
        "profile_color": color(c.profile_color, pyrorust::types::ProfileColor::value),
        "subscription_until_date": c.subscription_until_date,
        "community_id": c.community_id,
    })
}

#[test]
fn chats_match_pyrofork() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("vectors/pyrofork_chats.json")).unwrap();
    for case in &cases {
        let name = case["case"].as_str().unwrap();
        let chat = if let Some(user) = case["user"].as_str() {
            Chat::from_raw_user(&enums::User::from_bytes(&hex::decode(user).unwrap()).unwrap())
        } else {
            let raw = hex::decode(case["raw"].as_str().unwrap()).unwrap();
            Chat::from_raw(&enums::Chat::from_bytes(&raw).unwrap())
        };
        if case["chat"] == "ValueError" {
            // pyrofork fails on a color its enum lacks; pyrorust keeps the value (D72).
            assert_eq!(
                chat.unwrap().reply_color.unwrap().color,
                Some(ReplyColor::Other(40)),
                "{name}"
            );
            continue;
        }
        assert_eq!(described(chat), case["chat"], "{name}");
    }
    assert_eq!(cases.len(), 19);
}

#[test]
fn colors_round_trip() {
    for v in 0..=22 {
        assert_eq!(ReplyColor::from_value(v).value(), v);
    }
    assert_eq!(ReplyColor::from_value(21), ReplyColor::Dynamic);
    assert_eq!(ReplyColor::from_value(22), ReplyColor::Other(22));
}

/// The private chat of a raw user keeps what the parsed user drops, and
/// from_peer uses it.
#[test]
fn peers_parse_their_raw_user() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("vectors/pyrofork_chats.json")).unwrap();
    let raw =
        enums::User::from_bytes(&hex::decode(cases[0]["user"].as_str().unwrap()).unwrap()).unwrap();
    let users = [(7, raw.clone())].into_iter().collect();
    let peer = enums::Peer::PeerUser(Box::new(pyrorust_tl::types::PeerUser { user_id: 7 }));
    let chat = Chat::from_peer(&peer, &users, &Default::default()).unwrap();
    assert_eq!(Some(chat.clone()), Chat::from_raw_user(&raw));
    assert!(chat.photo.is_some());
    assert_eq!(chat.restrictions.len(), 2);
}
