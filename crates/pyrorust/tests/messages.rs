//! Message parsing against pyrofork's Message._parse (vectors:
//! tests/vectors/pyrofork_messages.jsonl.gz, made by gen_message_vectors.py):
//! every media and service constructor of the schema, documents of each kind,
//! and messages with the optional fields set.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::HashMap;
use std::io::Read;

use pyrorust::types::{Message, MessageMediaType, MessageServiceType, ReplyMarkup};
use pyrorust_tl::{enums, Deserializable};
use serde_json::Value;

use common::raw_user;

fn vectors() -> Vec<Value> {
    let gz = include_bytes!("vectors/pyrofork_messages.jsonl.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(&gz[..])
        .read_to_string(&mut text)
        .unwrap();
    text.lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn media_name(m: MessageMediaType) -> &'static str {
    use MessageMediaType as T;
    match m {
        T::Audio => "AUDIO",
        T::Document => "DOCUMENT",
        T::Photo => "PHOTO",
        T::Sticker => "STICKER",
        T::Video => "VIDEO",
        T::Animation => "ANIMATION",
        T::Voice => "VOICE",
        T::VideoNote => "VIDEO_NOTE",
        T::Contact => "CONTACT",
        T::Location => "LOCATION",
        T::Venue => "VENUE",
        T::Poll => "POLL",
        T::WebPagePreview => "WEB_PAGE_PREVIEW",
        T::Dice => "DICE",
        T::Game => "GAME",
        T::Giveaway => "GIVEAWAY",
        T::GiveawayResult => "GIVEAWAY_RESULT",
        T::Story => "STORY",
        T::Invoice => "INVOICE",
        T::PaidMedia => "PAID_MEDIA",
        T::Todo => "TODO",
        T::Widget => "WIDGET",
        _ => "?",
    }
}

/// pyrofork's enum names: the Rust variant in SCREAMING_SNAKE_CASE.
fn service_name(s: MessageServiceType) -> String {
    let debug = format!("{s:?}");
    let mut out = String::new();
    for (i, c) in debug.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

fn thumbs(list: &[pyrorust::types::Thumbnail]) -> Option<Value> {
    (!list.is_empty()).then(|| {
        list.iter()
            .map(|t| {
                serde_json::json!([t.file_id, t.file_unique_id, t.width, t.height, t.file_size])
            })
            .collect()
    })
}

/// The media object as gen_message_vectors.py writes it (None fields left out).
fn media_object(m: &Message) -> Value {
    use serde_json::{json, Map};
    let mut o = Map::new();
    let mut put = |k: &str, v: Value| {
        if !v.is_null() {
            o.insert(k.into(), v);
        }
    };
    let doc = |put: &mut dyn FnMut(&str, Value), i: &pyrorust::types::DocumentInfo| {
        put("file_id", json!(i.file_id));
        put("file_unique_id", json!(i.file_unique_id));
        put("mime_type", json!(i.mime_type));
        put("file_size", json!(i.file_size));
        put("date", json!(i.date));
        put("thumbs", thumbs(&i.thumbs).unwrap_or(Value::Null));
    };
    if let Some(p) = &m.photo {
        put("kind", json!("photo"));
        put("file_id", json!(p.file_id));
        put("file_unique_id", json!(p.file_unique_id));
        put("width", json!(p.width));
        put("height", json!(p.height));
        put("file_size", json!(p.file_size));
        put("date", json!(p.date));
        put("thumbs", thumbs(&p.thumbs).unwrap_or(Value::Null));
        if let Some(v) = &p.live_video {
            put(
                "live_video",
                json!([
                    v.info.file_id,
                    v.info.file_unique_id,
                    v.width,
                    v.height,
                    v.duration,
                    v.file_name,
                    v.supports_streaming
                ]),
            );
        }
    } else if let Some(d) = &m.document {
        put("kind", json!("document"));
        doc(&mut put, &d.info);
        put("file_name", json!(d.file_name));
    } else if let Some(v) = &m.video {
        put("kind", json!("video"));
        doc(&mut put, &v.info);
        put("width", json!(v.width));
        put("height", json!(v.height));
        put("duration", json!(v.duration));
        put("file_name", json!(v.file_name));
        put("supports_streaming", json!(v.supports_streaming));
    } else if let Some(v) = &m.video_note {
        put("kind", json!("video_note"));
        doc(&mut put, &v.info);
        put("length", json!(v.length));
        put("duration", json!(v.duration));
    } else if let Some(a) = &m.animation {
        put("kind", json!("animation"));
        doc(&mut put, &a.info);
        put("width", json!(a.width));
        put("height", json!(a.height));
        put("duration", json!(a.duration));
        put("file_name", json!(a.file_name));
    } else if let Some(a) = &m.audio {
        put("kind", json!("audio"));
        doc(&mut put, &a.info);
        put("duration", json!(a.duration));
        put("performer", json!(a.performer));
        put("title", json!(a.title));
        put("file_name", json!(a.file_name));
    } else if let Some(v) = &m.voice {
        put("kind", json!("voice"));
        doc(&mut put, &v.info);
        put("duration", json!(v.duration));
    } else if let Some(s) = &m.sticker {
        put("kind", json!("sticker"));
        doc(&mut put, &s.info);
        put("width", json!(s.width));
        put("height", json!(s.height));
        put("is_animated", json!(s.is_animated));
        put("is_video", json!(s.is_video));
        put("emoji", json!(s.emoji));
        put("custom_emoji_id", json!(s.custom_emoji_id));
        put("file_name", json!(s.file_name));
    } else if let Some(c) = &m.contact {
        put("kind", json!("contact"));
        put("phone_number", json!(c.phone_number));
        put("first_name", json!(c.first_name));
        put("last_name", json!(c.last_name));
        put("vcard", json!(c.vcard));
        put("user_id", json!(c.user_id));
    } else if let Some(l) = &m.location {
        put("kind", json!("location"));
        put("longitude", json!(l.longitude));
        put("latitude", json!(l.latitude));
    } else if let Some(v) = &m.venue {
        put("kind", json!("venue"));
        put("title", json!(v.title));
        put("address", json!(v.address));
        put("foursquare_id", json!(v.foursquare_id));
        o.insert(
            "location".into(),
            v.location
                .as_ref()
                .map_or(Value::Null, |l| json!([l.longitude, l.latitude])),
        );
    } else if let Some(d) = &m.dice {
        put("kind", json!("dice"));
        put("emoji", json!(d.emoji));
        put("value", json!(d.value));
    } else {
        return Value::Null;
    }
    Value::Object(o)
}

/// JSON equality with numbers compared as numbers (pyrofork mixes 0 and 0.0).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

/// Deliberate differences from pyrofork, by case (D42).
fn expected_difference(case: &str) -> Option<(&'static str, Value)> {
    match case {
        // pyrofork assigns INVOICE to the wrong variable and reports no media.
        "types.messageMediaInvoice set" | "types.messageMediaInvoice unset" => {
            Some(("media", Value::from("INVOICE")))
        }
        // pyrofork only sets it once the replied message was read (replies > 0).
        "game score reply" => Some(("service", Value::from("GAME_HIGH_SCORE"))),
        _ => None,
    }
}

#[test]
fn messages_parse_like_pyrofork() {
    let users = HashMap::from([(7, raw_user(7, "A", Some("a7"), false))]);
    let rows = vectors();
    assert_eq!(rows.len(), 255);
    let mut compared = 0;
    for row in &rows {
        let case = row["case"].as_str().unwrap();
        let raw = enums::Message::from_bytes(&hex::decode(row["raw"].as_str().unwrap()).unwrap())
            .unwrap();
        let chats: HashMap<i64, enums::Chat> = row["chats"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                let chat =
                    enums::Chat::from_bytes(&hex::decode(c.as_str().unwrap()).unwrap()).unwrap();
                let enums::Chat::Channel(ch) = &chat else {
                    panic!("only channels in the vectors")
                };
                (ch.id, chat)
            })
            .collect();
        // Inputs pyrofork itself fails on must still parse here, without panicking.
        let m = Message::from_raw(&raw, &users, &chats);
        if row.get("error").is_some() {
            continue;
        }
        compared += 1;
        let ours = serde_json::json!({
            "id": m.id,
            "empty": m.empty,
            "media": m.media.map(media_name),
            "service": m.service.map(service_name),
            "text": m.text,
            "caption": m.caption,
            "outgoing": m.outgoing,
            "mentioned": m.mentioned,
            "from_user": m.from_user.as_ref().map(|u| u.id),
            "chat": m.chat.as_ref().map(|c| c.id),
            "reply_to_message_id": m.reply_to_message_id,
            "has_media_spoiler": m.has_media_spoiler,
            "invert_media": m.invert_media,
            "media_group_id": m.media_group_id,
            "via_bot": m.via_bot.as_ref().map(|u| u.id),
            "sender_business_bot": m.sender_business_bot.as_ref().map(|u| u.id),
            "views": m.views,
            "forwards": m.forwards,
            "author_signature": m.author_signature,
            "has_protected_content": m.has_protected_content,
            "from_scheduled": m.from_scheduled,
            "edit_date": m.edit_date,
            "forwarded": m.forward_origin.is_some(),
            "sender_chat": m.sender_chat.as_ref().map(|c| c.id),
            "message_thread_id": m.message_thread_id,
            "is_topic_message": m.is_topic_message,
            "reply_to_top_message_id": m.reply_to_top_message_id,
            "media_object": media_object(&m),
            "reply_markup": m.reply_markup.as_ref().map(|k| match k {
                ReplyMarkup::InlineKeyboard(_) => "InlineKeyboardMarkup",
                ReplyMarkup::ReplyKeyboard(_) => "ReplyKeyboardMarkup",
                ReplyMarkup::ReplyKeyboardRemove { .. } => "ReplyKeyboardRemove",
                ReplyMarkup::ForceReply { .. } => "ForceReply",
            }),
        });
        for (key, value) in ours.as_object().unwrap() {
            let mut expected = row[key.as_str()].clone();
            // pyrofork leaves some flags None on service messages; false here.
            if matches!(
                key.as_str(),
                "has_media_spoiler"
                    | "invert_media"
                    | "has_protected_content"
                    | "from_scheduled"
                    | "is_topic_message"
            ) && expected.is_null()
            {
                expected = Value::from(false);
            }
            if let Some((field, ours_instead)) = expected_difference(case) {
                if field == key {
                    assert_eq!(*value, ours_instead, "{case}: {key}");
                    continue;
                }
            }
            assert!(
                same(value, &expected),
                "{case}: {key}: {value} != {expected}"
            );
        }
    }
    assert_eq!(compared, 241, "cases pyrofork parses");
}
