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
    assert_eq!(rows.len(), 235);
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
            "media_group_id": m.media_group_id,
            "via_bot": m.via_bot.as_ref().map(|u| u.id),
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
            assert_eq!(*value, expected, "{case}: {key}");
        }
    }
    assert_eq!(compared, 221, "cases pyrofork parses");
}
