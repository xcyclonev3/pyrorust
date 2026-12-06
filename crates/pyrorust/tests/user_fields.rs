//! Users parsed field by field as pyrofork's `User._parse`, the bot and username flags of pyrofork
//! tests/test_feature_fields.py among them.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust::types::{ChatColor, ProfileColor, ReplyColor, User, UserStatus};
use pyrorust_tl::{enums, Deserializable};
use serde_json::{json, Value};

fn color<C: Copy>(c: Option<ChatColor<C>>, value: impl Fn(C) -> i32) -> Value {
    match c {
        Some(c) => json!([c.color.map(value), c.background_emoji_id]),
        None => Value::Null,
    }
}

fn status(s: Option<UserStatus>) -> Value {
    json!(s.map(|s| match s {
        UserStatus::Online => "ONLINE",
        UserStatus::Offline => "OFFLINE",
        UserStatus::Recently => "RECENTLY",
        UserStatus::LastWeek => "LAST_WEEK",
        UserStatus::LastMonth => "LAST_MONTH",
        UserStatus::LongAgo => "LONG_AGO",
        _ => unreachable!("a variant this test doesn't know"),
    }))
}

fn described(u: Option<User>) -> Value {
    let Some(u) = u else { return Value::Null };
    let e = u.emoji_status.as_deref();
    json!({
        "id": u.id,
        "flags": [u.is_self, u.is_contact, u.is_mutual_contact, u.is_deleted, u.is_bot,
                  u.is_verified, u.is_restricted, u.is_scam, u.is_fake, u.is_support,
                  u.is_premium, u.is_frozen, u.is_contacts_only, u.is_bot_business],
        "names": [u.first_name, u.last_name, u.username, u.language_code, u.phone_number],
        "usernames": u.usernames.iter()
            .map(|n| json!([n.username, n.editable, n.active, n.deletable, n.expired]))
            .collect::<Vec<_>>(),
        "status": [status(u.status), u.last_online_date, u.next_offline_date],
        "dc_id": u.dc_id,
        "photo": u.photo.as_ref().map(|p| json!([
            p.small_file_id, p.small_photo_unique_id, p.big_file_id, p.big_photo_unique_id,
            p.has_animation, p.is_personal])),
        "emoji_status": e.map(|e| json!([
            e.custom_emoji_id, e.gift_id, e.until_date, e.title, e.name,
            e.pattern_custom_emoji_id, e.center_color, e.edge_color, e.pattern_color,
            e.text_color])),
        "restrictions": u.restrictions.iter().map(|r| json!([r.platform, r.reason, r.text]))
            .collect::<Vec<_>>(),
        "reply_color": color(u.reply_color, ReplyColor::value),
        "profile_color": color(u.profile_color, ProfileColor::value),
        "active_users": u.active_users,
        "frozen_icon": u.frozen_icon,
        "community_id": u.community_id,
        "bot": [u.has_topics, u.allows_users_to_create_topics, u.can_manage_bots,
                u.supports_guest_queries, u.is_guard_bot, u.can_join_groups,
                u.can_read_all_group_messages, u.supports_inline_queries,
                u.inline_query_placeholder, u.needs_inline_query_location, u.has_main_web_app,
                u.has_topic_sidebar],
    })
}

#[test]
fn users_match_pyrofork() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("vectors/pyrofork_user_fields.json")).unwrap();
    assert_eq!(cases.len(), 13);
    for case in &cases {
        let raw =
            enums::User::from_bytes(&hex::decode(case["raw"].as_str().unwrap()).unwrap()).unwrap();
        assert_eq!(
            described(User::from_raw(&raw)),
            case["user"],
            "{}",
            case["case"]
        );
    }
}
