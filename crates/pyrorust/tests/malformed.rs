//! No panics on malformed input above the TL layer: raw messages Telegram
//! could send (every media and every service action of the schema, as
//! pyrofork's golden vectors build them, then damaged) are parsed into
//! `Message`s and written as HTML and Markdown; entities that overlap, run
//! past the text or have negative offsets and lengths are rendered; text
//! that isn't valid HTML or Markdown is parsed; file ids and session strings
//! that are not are refused. The fuzz targets in fuzz/ explore further.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::HashMap;
use std::io::Read;

use pyrorust::file_id::{FileId, FileUniqueId};
use pyrorust::parser::{self, ParseMode};
use pyrorust::types::{Message, MessageEntity, MessageEntityType};
use pyrorust_storage::{export_session_string, parse_session_string};
use pyrorust_tl::{enums, Deserializable, Serializable};

/// A small deterministic generator (xorshift64*): the same damage on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    fn int(&mut self) -> i32 {
        match self.below(4) {
            0 => [0, -1, i32::MAX, i32::MIN][self.below(4)],
            1 => self.below(8) as i32 - 2,
            _ => self.below(40) as i32,
        }
    }
}

/// pyrofork's golden combinators (`name mode hex`), from pyrorust-tl's vectors.
fn golden() -> Vec<(String, Vec<u8>)> {
    let gz = include_bytes!("../../pyrorust-tl/tests/vectors/pyrofork_combinators.txt.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(&gz[..])
        .read_to_string(&mut text)
        .unwrap();
    text.lines()
        .map(|line| {
            let mut parts = line.splitn(3, ' ');
            let name = parts.next().unwrap().to_string();
            let _mode = parts.next();
            (name, hex::decode(parts.next().unwrap()).unwrap())
        })
        .collect()
}

fn damaged(rng: &mut Rng, bytes: &[u8]) -> Vec<u8> {
    let mut b = bytes.to_vec();
    if b.len() <= 4 {
        return b;
    }
    match rng.below(4) {
        0 => b.truncate(4 + rng.below(b.len() - 4)),
        1 => {
            let i = 4 + rng.below(b.len() - 4);
            b[i] ^= 1 << rng.below(8);
        }
        2 if b.len() >= 8 => {
            let i = 4 + rng.below((b.len() - 4) / 4) * 4;
            let word = [0u32, 1, u32::MAX, 0x7fff_ffff, rng.next() as u32][rng.below(5)];
            b[i..i + 4].copy_from_slice(&word.to_le_bytes());
        }
        _ => {}
    }
    b
}

const TEXTS: [&str; 8] = [
    "",
    "hello world",
    "😀 emoji 👨‍👩‍👧 family",
    "<b>not html</b> **not md**",
    "\u{0}\u{1}\u{ffff}",
    "a",
    "ab\ncd\r\n\tef",
    "مرحبا بالعالم",
];

fn entities(rng: &mut Rng) -> Vec<enums::MessageEntity> {
    use pyrorust_tl::types as t;
    (0..rng.below(6))
        .map(|_| {
            let (offset, length) = (rng.int(), rng.int());
            match rng.below(8) {
                0 => t::MessageEntityBold { offset, length }.into(),
                1 => t::MessageEntityPre {
                    offset,
                    length,
                    language: ["", "py", "<x>"][rng.below(3)].into(),
                }
                .into(),
                2 => t::MessageEntityTextUrl {
                    offset,
                    length,
                    url: ["", "https://e.com/?a=1&b=\"2\"", "javascript:x"][rng.below(3)].into(),
                }
                .into(),
                3 => t::MessageEntityMentionName {
                    offset,
                    length,
                    user_id: rng.next() as i64,
                }
                .into(),
                4 => t::MessageEntityBlockquote {
                    collapsed: rng.below(2) == 0,
                    offset,
                    length,
                }
                .into(),
                5 => t::MessageEntityCustomEmoji {
                    offset,
                    length,
                    document_id: rng.next() as i64,
                }
                .into(),
                6 => t::MessageEntitySpoiler { offset, length }.into(),
                _ => t::MessageEntityCode { offset, length }.into(),
            }
        })
        .collect()
}

/// Parses the raw message and uses what a handler would use.
fn exercise(raw: &enums::Message) {
    let message = Message::from_raw(raw, &HashMap::new(), &HashMap::new());
    let _ = message.html();
    let _ = message.markdown();
    let _ = format!("{message:?}");
}

#[test]
fn every_media_and_action_of_the_schema_damaged_or_not_is_parsed() {
    let vectors = golden();
    let base = vectors
        .iter()
        .find(|(name, _)| name == "types.message")
        .map(|(_, b)| enums::Message::from_bytes(b).unwrap())
        .unwrap();
    let base_service = vectors
        .iter()
        .find(|(name, _)| name == "types.messageService")
        .map(|(_, b)| enums::Message::from_bytes(b).unwrap())
        .unwrap();
    let mut rng = Rng(0xfeed_beef_1234_5678);
    let (mut media, mut actions) = (0, 0);
    for (name, bytes) in &vectors {
        for round in 0..6 {
            let data = if round == 0 {
                bytes.clone()
            } else {
                damaged(&mut rng, bytes)
            };
            if let Ok(m) = enums::MessageMedia::from_bytes(&data) {
                let mut raw = base.clone();
                if let enums::Message::Message(r) = &mut raw {
                    r.media = Some(m);
                    r.message = TEXTS[rng.below(TEXTS.len())].into();
                    r.entities = Some(entities(&mut rng));
                }
                exercise(&raw);
                media += 1;
            }
            if let Ok(a) = enums::MessageAction::from_bytes(&data) {
                let mut raw = base_service.clone();
                if let enums::Message::MessageService(r) = &mut raw {
                    r.action = a;
                }
                exercise(&raw);
                actions += 1;
            }
            if name.starts_with("types.message") {
                if let Ok(m) = enums::Message::from_bytes(&data) {
                    exercise(&m);
                }
            }
        }
    }
    assert!(
        media > 100 && actions > 100,
        "{media} media, {actions} actions"
    );
}

fn entity(rng: &mut Rng) -> MessageEntity {
    let kinds = [
        MessageEntityType::Bold,
        MessageEntityType::Italic,
        MessageEntityType::Pre,
        MessageEntityType::Code,
        MessageEntityType::TextLink,
        MessageEntityType::TextMention,
        MessageEntityType::Blockquote,
        MessageEntityType::BankCard,
        MessageEntityType::CustomEmoji,
        MessageEntityType::Spoiler,
        MessageEntityType::Underline,
        MessageEntityType::Strikethrough,
        MessageEntityType::Url,
        MessageEntityType::FormattedDate,
    ];
    let mut e = MessageEntity::new(kinds[rng.below(kinds.len())], rng.int(), rng.int());
    e.url = Some("https://e.com/<&>\"".into());
    e.user_id = Some(rng.next() as i64);
    e.language = Some(["", "</pre>", "py"][rng.below(3)].into());
    e.custom_emoji_id = Some(rng.next() as i64);
    e.date = Some(rng.int());
    e
}

#[test]
fn entities_past_the_text_overlapping_or_negative_are_rendered() {
    let mut rng = Rng(0xabad_cafe);
    for _ in 0..20_000 {
        let text = TEXTS[rng.below(TEXTS.len())];
        let entities: Vec<MessageEntity> = (0..rng.below(7)).map(|_| entity(&mut rng)).collect();
        let html = parser::unparse(text, &entities, true);
        let markdown = parser::unparse(text, &entities, false);
        // What pyrorust writes, it reads back.
        let _ = parser::parse(&html, ParseMode::Html);
        let _ = parser::parse(&markdown, ParseMode::Markdown);
    }
}

#[test]
fn text_that_is_not_html_or_markdown_is_parsed_or_refused() {
    let pieces = [
        "<b>",
        "</b>",
        "<i>",
        "</i>",
        "<pre language=\"",
        "\">",
        "</pre>",
        "<a href=\"",
        "</a>",
        "<blockquote expandable>",
        "</blockquote>",
        "<emoji id=\"",
        "</emoji>",
        "<tg-spoiler>",
        "&amp;",
        "&#x1F600;",
        "&#99999999;",
        "&",
        "<",
        ">",
        "**",
        "__",
        "~~",
        "||",
        "```",
        "`",
        "[",
        "](",
        ")",
        "![",
        "tg://user?id=",
        "-1",
        "😀",
        "\u{0}",
        "\\",
        "\n",
        "x",
        " ",
        "<tg-time unix=\"",
        "\" format=\"",
        "<u>",
        "<s>",
        "<code>",
        "</code>",
        ">",
        "**>",
    ];
    let mut rng = Rng(0x1357_9bdf);
    for _ in 0..30_000 {
        let text: String = (0..rng.below(16))
            .map(|_| pieces[rng.below(pieces.len())])
            .collect();
        for mode in [
            ParseMode::Html,
            ParseMode::Markdown,
            ParseMode::Default,
            ParseMode::Disabled,
        ] {
            if let Ok(parsed) = parser::parse(&text, mode) {
                let _ = parser::unparse(&parsed.text, &parsed.entities, true);
                let _ = parser::unparse(&parsed.text, &parsed.entities, false);
            }
        }
    }
}

#[test]
fn damaged_file_ids_and_session_strings_are_refused_or_read_stably() {
    let ids = include_str!("vectors/pyrofork_file_ids.txt");
    let mut rng = Rng(0x2468_ace0);
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_=+/";
    let damage = |rng: &mut Rng, s: &str| -> String {
        let mut b = s.as_bytes().to_vec();
        match rng.below(3) {
            0 => b.truncate(rng.below(b.len() + 1)),
            1 if !b.is_empty() => {
                let i = rng.below(b.len());
                b[i] = alphabet[rng.below(alphabet.len())];
            }
            _ => b.extend((0..rng.below(8)).map(|_| alphabet[rng.below(alphabet.len())])),
        }
        String::from_utf8(b).unwrap()
    };
    let words: Vec<&str> = ids
        .split_whitespace()
        .filter(|w| w.len() > 8 && w.bytes().all(|c| alphabet.contains(&c)))
        .collect();
    assert!(words.len() > 100, "{} file ids", words.len());
    for word in &words {
        for _ in 0..8 {
            let id = damage(&mut rng, word);
            if let Ok(f) = FileId::decode(&id) {
                let again = f.encode();
                let read =
                    FileId::decode(&again).unwrap_or_else(|e| panic!("{id} -> {again}: {e:?}"));
                assert_eq!(read.encode(), again, "{id}");
            }
            // A web id keeps one byte of its URL, its length: read back, as by pyrofork, the URL is
            // what follows (usually nothing), so its id changes once more.
            if let Ok(u @ (FileUniqueId::Photo { .. } | FileUniqueId::Document { .. })) =
                FileUniqueId::decode(&id)
            {
                let again = u.encode();
                let read = FileUniqueId::decode(&again)
                    .unwrap_or_else(|e| panic!("{id} -> {again}: {e:?}"));
                assert_eq!(read.encode(), again, "{id}");
            }
        }
    }
    let sessions: serde_json::Value =
        serde_json::from_str(include_str!("vectors/pyrofork_sessions.json")).unwrap();
    let strings: Vec<String> = sessions
        .to_string()
        .split('"')
        .filter(|s| s.len() > 100)
        .map(String::from)
        .collect();
    assert!(!strings.is_empty());
    for s in &strings {
        for _ in 0..200 {
            let text = damage(&mut rng, s);
            if let Ok(data) = parse_session_string(&text) {
                if let Ok(again) = export_session_string(&data) {
                    assert_eq!(parse_session_string(&again).unwrap(), data, "{text}");
                }
            }
        }
    }
    // A raw message that isn't a message at all.
    let not_a_message = enums::Peer::from(pyrorust_tl::types::PeerUser { user_id: 1 }).to_bytes();
    assert!(enums::Message::from_bytes(&not_a_message).is_err());
}
