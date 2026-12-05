//! The stories of tests/stories.rs and tests/story_posts.rs as JSON, the
//! way gen_story_vectors.py describes pyrofork's.

#![allow(dead_code, clippy::unwrap_used, clippy::panic)]

use pyrorust::types::{Chat, ChatType, MediaArea, StoryItem, User};
use pyrorust::Client;
use pyrorust_session::testing::{FakeServer, ReceivedRequest};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable};
use serde_json::{json, Value};

use crate::common::{golden, raw_user, started, WorkDir};

/// Numbers as floats: Python's 2.0 and Rust's 2 are the same duration.
pub fn floats(v: Value) -> Value {
    match v {
        Value::Number(n) => json!(n.as_f64().unwrap()),
        Value::Array(a) => Value::Array(a.into_iter().map(floats).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, floats(v))).collect()),
        other => other,
    }
}

/// pyrofork's enum names: `TextLink` is `TEXT_LINK`.
pub fn upper(debug: String) -> String {
    let mut out = String::new();
    for (i, c) in debug.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

pub fn user(u: Option<&User>) -> Value {
    json!(u.map(|u| json!([u.id, u.first_name])))
}

pub fn chat(c: Option<&Chat>) -> Value {
    json!(c.map(|c| {
        let kind = match c.kind {
            ChatType::Private => "PRIVATE",
            ChatType::Bot => "BOT",
            ChatType::Group => "GROUP",
            ChatType::Supergroup => "SUPERGROUP",
            ChatType::Channel => "CHANNEL",
            _ => "OTHER",
        };
        json!([c.id, kind, c.title])
    }))
}

pub fn story(s: &StoryItem) -> Value {
    let s = match s {
        StoryItem::Deleted(d) => {
            return json!([
                "StoryDeleted",
                d.id,
                user(d.from_user.as_ref()),
                chat(d.sender_chat.as_ref())
            ])
        }
        StoryItem::Skipped(k) => {
            return json!([
                "StorySkipped",
                k.id,
                user(k.from_user.as_ref()),
                chat(k.sender_chat.as_ref()),
                k.date,
                k.expire_date,
                k.close_friends
            ])
        }
        StoryItem::Story(s) => s,
    };
    let photo = s.photo.as_ref().map(|p| {
        json!([
            "Photo",
            p.file_id,
            p.file_unique_id,
            p.width,
            p.height,
            null,
            null,
            p.ttl_seconds
        ])
    });
    let video = s.video.as_ref().map(|v| {
        json!([
            "Video",
            v.info.file_id,
            v.info.file_unique_id,
            v.width,
            v.height,
            v.duration,
            v.file_name,
            v.ttl_seconds
        ])
    });
    let animation = s.animation.as_ref().map(|a| {
        json!([
            "Animation",
            a.info.file_id,
            a.info.file_unique_id,
            a.width,
            a.height,
            a.duration,
            a.file_name,
            null
        ])
    });
    let forward = s.forward_from.as_ref().map(|f| {
        json!([
            user(f.user.as_ref()),
            f.sender_name,
            chat(f.chat.as_ref()),
            f.story_id,
            f.is_modified
        ])
    });
    let areas = s.media_areas.as_ref().map(|areas| {
        areas
            .iter()
            .map(|a| match a {
                Some(MediaArea::ChannelPost(p)) => {
                    let c = &p.coordinates;
                    json!([
                        [c.x, c.y, c.width, c.height, c.rotation],
                        chat(p.chat.as_ref()),
                        p.message_id
                    ])
                }
                Some(other) => panic!("{other:?}"),
                None => Value::Null,
            })
            .collect::<Vec<_>>()
    });
    let music = s.music.as_ref().map(|m| {
        json!([
            m.info.file_id,
            m.duration,
            m.performer,
            m.title,
            m.file_name
        ])
    });
    json!([
        "Story",
        s.id,
        user(s.from_user.as_ref()),
        chat(s.sender_chat.as_ref()),
        s.date,
        s.expire_date,
        s.media.map(|m| upper(format!("{m:?}"))),
        s.has_protected_content,
        photo,
        video,
        animation,
        s.edited,
        s.pinned,
        s.public,
        s.close_friends,
        s.contacts,
        s.selected_contacts,
        s.caption,
        s.caption_entities.as_ref().map(|e| e
            .iter()
            .map(|e| json!([upper(format!("{:?}", e.kind)), e.offset, e.length]))
            .collect::<Vec<_>>()),
        [json!(s.views.view_count), json!(s.views.recent_viewers)],
        s.privacy.map(|p| p.name()),
        forward,
        s.allowed_users,
        s.denied_users,
        areas,
        music
    ])
}

pub fn channel(id: i64, access_hash: i64) -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = id;
    c.access_hash = Some(access_hash);
    enums::Chat::Channel(c)
}

/// The client's own getUsers([inputUserSelf]) of start().
pub fn is_get_me(r: &ReceivedRequest) -> bool {
    r.constructor_id() == functions::users::GetUsers::CONSTRUCTOR_ID
        && r.body[12..16] == types::InputUserSelf::CONSTRUCTOR_ID.to_le_bytes()
}

/// pyrofork sends an InputPeer where the schema wants an InputUser or an
/// InputChannel (D47): the same fields.
pub fn normalise(body: &[u8]) -> Vec<u8> {
    let mut body = body.to_vec();
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    let at = match id {
        _ if id == functions::users::GetUsers::CONSTRUCTOR_ID => 12,
        _ if id == functions::channels::GetChannels::CONSTRUCTOR_ID => 12,
        _ if id == functions::channels::GetFullChannel::CONSTRUCTOR_ID => 4,
        _ if id == functions::channels::GetMessages::CONSTRUCTOR_ID => 4,
        _ => return body,
    };
    for (peer, input) in [
        (
            types::InputPeerUser::CONSTRUCTOR_ID,
            types::InputUser::CONSTRUCTOR_ID,
        ),
        (
            types::InputPeerChannel::CONSTRUCTOR_ID,
            types::InputChannel::CONSTRUCTOR_ID,
        ),
    ] {
        if body[at..at + 4] == peer.to_le_bytes() {
            body[at..at + 4].copy_from_slice(&input.to_le_bytes());
        }
    }
    body
}

pub async fn client(server: &FakeServer, dir: &WorkDir) -> Client {
    let client = started(server, dir).await;
    client
        .fetch_peers(
            &[
                raw_user(8, "Bob", Some("bob"), false),
                raw_user(9, "Cid", None, false),
                raw_user(10, "Dee", None, false),
            ],
            &[channel(400, 4), channel(500, 5), channel(600, 6)],
        )
        .unwrap();
    client
}
