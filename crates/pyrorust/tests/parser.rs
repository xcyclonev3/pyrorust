//! HTML and Markdown parsers against pyrofork's (vectors/gen_pyrofork_parser_vectors.py):
//! a hand-written corpus with the cases of tests/parser, 1500 random markup strings in
//! three modes, and 800 random unparse cases.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::io::Read;

use pyrorust::parser::{html, markdown, ParsedText};
use pyrorust::types::{MessageEntity, MessageEntityType};
use serde_json::Value;

fn vectors() -> Vec<Value> {
    let gz = include_bytes!("vectors/pyrofork_parser.jsonl.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(&gz[..])
        .read_to_string(&mut text)
        .unwrap();
    text.lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn raw_name(e: &MessageEntity) -> &'static str {
    use MessageEntityType as T;
    match e.kind {
        T::Bold => "MessageEntityBold",
        T::Italic => "MessageEntityItalic",
        T::Underline => "MessageEntityUnderline",
        T::Strikethrough => "MessageEntityStrike",
        T::Blockquote => "MessageEntityBlockquote",
        T::Code => "MessageEntityCode",
        T::Pre => "MessageEntityPre",
        T::Spoiler => "MessageEntitySpoiler",
        T::TextMention => "InputMessageEntityMentionName",
        T::TextLink => "MessageEntityTextUrl",
        T::CustomEmoji => "MessageEntityCustomEmoji",
        T::FormattedDate => "MessageEntityFormattedDate",
        _ => "other",
    }
}

/// The entity as pyrofork's raw entity dict.
fn as_json(e: &MessageEntity) -> Value {
    let mut m = serde_json::Map::new();
    m.insert("type".into(), raw_name(e).into());
    m.insert("offset".into(), e.offset.into());
    m.insert("length".into(), e.length.into());
    match e.kind {
        MessageEntityType::Pre => {
            m.insert(
                "language".into(),
                e.language.clone().unwrap_or_default().into(),
            );
        }
        MessageEntityType::Blockquote => {
            m.insert("collapsed".into(), e.collapsed.unwrap_or(false).into());
        }
        MessageEntityType::TextLink => {
            m.insert("url".into(), e.url.clone().unwrap_or_default().into());
        }
        MessageEntityType::TextMention => {
            m.insert("user_id".into(), e.user_id.unwrap_or(0).into());
        }
        MessageEntityType::CustomEmoji => {
            m.insert("document_id".into(), e.custom_emoji_id.unwrap_or(0).into());
        }
        MessageEntityType::FormattedDate => {
            m.insert("date".into(), e.date.unwrap_or(0).into());
            for (k, v) in [
                ("relative", e.relative),
                ("short_time", e.short_time),
                ("long_time", e.long_time),
                ("short_date", e.short_date),
                ("long_date", e.long_date),
                ("day_of_week", e.day_of_week),
            ] {
                if let Some(v) = v {
                    m.insert(k.into(), v.into());
                }
            }
        }
        _ => {}
    }
    Value::Object(m)
}

fn from_json(v: &Value) -> MessageEntity {
    let kind = match v["type"].as_str().unwrap() {
        "BOLD" => MessageEntityType::Bold,
        "ITALIC" => MessageEntityType::Italic,
        "UNDERLINE" => MessageEntityType::Underline,
        "STRIKETHROUGH" => MessageEntityType::Strikethrough,
        "SPOILER" => MessageEntityType::Spoiler,
        "CODE" => MessageEntityType::Code,
        "PRE" => MessageEntityType::Pre,
        "BLOCKQUOTE" => MessageEntityType::Blockquote,
        "TEXT_LINK" => MessageEntityType::TextLink,
        "TEXT_MENTION" => MessageEntityType::TextMention,
        "CUSTOM_EMOJI" => MessageEntityType::CustomEmoji,
        "URL" => MessageEntityType::Url,
        "FORMATTED_DATE" => MessageEntityType::FormattedDate,
        other => panic!("{other}"),
    };
    let mut e = MessageEntity::new(
        kind,
        v["offset"].as_i64().unwrap() as i32,
        v["length"].as_i64().unwrap() as i32,
    );
    e.url = v.get("url").and_then(Value::as_str).map(str::to_string);
    e.user_id = v.get("user_id").and_then(Value::as_i64);
    e.language = v
        .get("language")
        .and_then(Value::as_str)
        .map(str::to_string);
    e.custom_emoji_id = v.get("custom_emoji_id").and_then(Value::as_i64);
    e.collapsed = v.get("collapsed").and_then(Value::as_bool);
    e.date = v.get("date").and_then(Value::as_i64).map(|d| d as i32);
    e.relative = v.get("relative").and_then(Value::as_bool);
    e.short_time = v.get("short_time").and_then(Value::as_bool);
    e.long_date = v.get("long_date").and_then(Value::as_bool);
    e.day_of_week = v.get("day_of_week").and_then(Value::as_bool);
    e
}

#[test]
fn parse_matches_pyrofork() {
    let mut failures = Vec::new();
    let mut total = 0;
    for v in vectors().iter().filter(|v| {
        v["op"]
            .as_str()
            .is_some_and(|op| !op.starts_with("unparse"))
    }) {
        total += 1;
        let input = v["input"].as_str().unwrap();
        let result = match v["op"].as_str().unwrap() {
            "html" => html::parse(input),
            "markdown" => markdown::parse(input, false),
            _ => markdown::parse(input, true),
        };
        let ok = match (&result, v.get("error")) {
            (Err(_), Some(_)) => true,
            (Ok(ParsedText { text, entities }), None) => {
                let got: Vec<Value> = entities.iter().map(as_json).collect();
                text == v["message"].as_str().unwrap() && got == *v["entities"].as_array().unwrap()
            }
            _ => false,
        };
        if !ok {
            failures.push(format!(
                "{} {input:?}\n  pyrofork: {}\n  pyrorust: {result:?}",
                v["op"], v
            ));
        }
    }
    assert!(total > 4500, "{total}");
    assert!(
        failures.is_empty(),
        "{} of {total} differ:\n{}",
        failures.len(),
        failures[..failures.len().min(8)].join("\n")
    );
}

#[test]
fn unparse_matches_pyrofork() {
    let mut failures = Vec::new();
    let mut total = 0;
    for v in vectors()
        .iter()
        .filter(|v| v["op"].as_str().is_some_and(|op| op.starts_with("unparse")))
    {
        total += 1;
        let text = v["text"].as_str().unwrap();
        let entities: Vec<MessageEntity> = v["entities"]
            .as_array()
            .unwrap()
            .iter()
            .map(from_json)
            .collect();
        let html_mode = v["op"] == "unparse_html";
        let got = if html_mode {
            html::unparse(text, &entities)
        } else {
            markdown::unparse(text, &entities)
        };
        let Some(expected) = v.get("output").and_then(Value::as_str) else {
            continue; // pyrofork failed (an entity splits a surrogate pair): only "no panic" is required.
        };
        // pyrofork writes every blockquote as expandable in HTML (D32): compare without the attribute
        // (blockquote_tags_follow_collapsed checks it separately).
        let normalize = |s: &str| s.replace("<blockquote expandable>", "<blockquote>");
        let (expected, got) = if html_mode {
            (normalize(expected), normalize(&got))
        } else {
            (expected.to_string(), got)
        };
        if got != expected {
            failures.push(format!(
                "{} {text:?} {:?}\n  pyrofork: {expected:?}\n  pyrorust: {got:?}",
                v["op"], v["entities"]
            ));
        }
    }
    assert!(total >= 1600, "{total}");
    assert!(
        failures.is_empty(),
        "{} of {total} differ:\n{}",
        failures.len(),
        failures[..failures.len().min(8)].join("\n")
    );
}

#[test]
fn blockquote_tags_follow_collapsed() {
    let mut quote = MessageEntity::new(MessageEntityType::Blockquote, 0, 1);
    assert_eq!(
        html::unparse("q", &[quote.clone()]),
        "<blockquote>q</blockquote>"
    );
    quote.collapsed = Some(true);
    assert_eq!(
        html::unparse("q", &[quote]),
        "<blockquote expandable>q</blockquote>"
    );
}

/// A few cases of tests/parser/test_html.py written out, for readability.
#[test]
fn html_examples_from_pyroforks_tests() {
    let bold = MessageEntity::new(MessageEntityType::Bold, 0, 4);
    assert_eq!(html::unparse("bold", &[bold]), "<b>bold</b>");
    let mut url = MessageEntity::new(MessageEntityType::TextLink, 0, 3);
    url.url = Some("https://pyrogram.org/".into());
    assert_eq!(
        html::unparse("URL", &[url]),
        r#"<a href="https://pyrogram.org/">URL</a>"#
    );
    let parsed = html::parse("<b>bold</b> and <i>italic</i> 😀 <u>x</u>").unwrap();
    assert_eq!(parsed.text, "bold and italic 😀 x");
    assert_eq!(
        parsed
            .entities
            .iter()
            .map(|e| (e.offset, e.length))
            .collect::<Vec<_>>(),
        [(0, 4), (9, 6), (19, 1)]
    );
}

/// test_layer_roundtrip.py test_formatted_date_html_and_markdown.
#[test]
fn formatted_dates_in_html_and_markdown() {
    let parsed =
        html::parse(r#"<tg-time unix="1647531900" format="wDT">tomorrow</tg-time>"#).unwrap();
    let [e] = parsed.entities.as_slice() else {
        panic!("{parsed:?}")
    };
    assert_eq!(
        (e.kind, e.date),
        (MessageEntityType::FormattedDate, Some(1647531900))
    );
    assert_eq!(
        (e.day_of_week, e.long_date, e.long_time),
        (Some(true), Some(true), Some(true))
    );
    assert_ne!(e.relative, Some(true));

    // The syntax of the Bot API and TDLib: like custom emoji.
    let parsed = markdown::parse("![soon](tg://time?unix=1647531900&format=r)", false).unwrap();
    assert_eq!(parsed.entities[0].relative, Some(true));

    let parsed = markdown::parse("at ![22:45](tg://time?unix=1647531900&format=t)", true).unwrap();
    assert_eq!(parsed.text, "at 22:45");
    let e = &parsed.entities[0];
    assert_eq!(
        (e.offset, e.length, e.date, e.short_time),
        (3, 5, Some(1647531900), Some(true))
    );

    let date = MessageEntity {
        date: Some(1647531900),
        day_of_week: Some(true),
        long_date: Some(true),
        long_time: Some(true),
        ..MessageEntity::new(MessageEntityType::FormattedDate, 0, 8)
    };
    assert_eq!(
        html::unparse("tomorrow", std::slice::from_ref(&date)),
        r#"<tg-time unix="1647531900" format="wDT">tomorrow</tg-time>"#
    );
    let md = markdown::unparse("tomorrow", std::slice::from_ref(&date));
    assert_eq!(md, "![tomorrow](tg://time?unix=1647531900&format=wDT)");
    let back = markdown::parse(&md, false).unwrap();
    assert_eq!(back.entities[0].date, Some(1647531900));

    // Like in TDLib, a plain link to tg://time is just a link.
    let parsed = markdown::parse("[soon](tg://time?unix=1647531900)", false).unwrap();
    assert_eq!(parsed.entities[0].kind, MessageEntityType::TextLink);
    assert_eq!(
        parsed.entities[0].url.as_deref(),
        Some("tg://time?unix=1647531900")
    );
}

/// test_formatted_date_without_valid_unix_time_is_dropped / test_invalid_formatted_dates.
#[test]
fn invalid_formatted_dates() {
    for text in [
        r#"<tg-time unix="0">x</tg-time>"#,
        r#"<tg-time unix="abc" format="t">x</tg-time>"#,
        r#"<tg-time format="r">x</tg-time>"#,
        r#"<tg-time unix="4294967296">x</tg-time>"#,
    ] {
        let parsed = html::parse(text).unwrap();
        assert_eq!(
            (parsed.text.as_str(), parsed.entities.len()),
            ("x", 0),
            "{text}"
        );
    }
    assert!(html::parse(r#"<tg-time unix="1647531900" format="x">bad</tg-time>"#).is_err());
    for text in [
        "![bad](tg://time?unix=1647531900&format=x)",
        "![bad](tg://time?unix=0&format=t)",
        "![bad](tg://time?format=t)",
    ] {
        assert!(markdown::parse(text, false).is_err(), "{text}");
    }
}
