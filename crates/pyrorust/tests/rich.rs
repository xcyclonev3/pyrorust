//! Rich messages as received, against pyrofork's parses
//! (`tests/vectors/gen_rich_vectors.py`): every block, text and button, as
//! pyrofork's classes and attributes.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust::types::{
    Chat, ChatType, DraftMessage, InlineButton, InlineButtonAction, Message, PageBlock,
    PageBlockCaption, PageBlockHorizontalAlignment, PageBlockListItem, PageBlockTableCell,
    PageBlockVerticalAlignment, RichMessage, RichText,
};
use pyrorust_tl::{enums, Deserializable};
use serde_json::{json, Map, Value};

fn obj(name: &str, fields: Value) -> Value {
    let mut map = Map::new();
    map.insert("_".into(), json!(name));
    if let Value::Object(f) = fields {
        map.extend(f);
    }
    Value::Object(map)
}

fn opt<T>(value: Option<T>, f: impl FnOnce(T) -> Value) -> Value {
    value.map_or(Value::Null, f)
}

fn photo(p: &pyrorust::types::Photo) -> Value {
    obj(
        "Photo",
        json!({"file_id": p.file_id, "file_unique_id": p.file_unique_id, "width": p.width, "height": p.height}),
    )
}

fn document(d: &pyrorust::types::Document) -> Value {
    obj(
        "Document",
        json!({"file_id": d.info.file_id, "file_unique_id": d.info.file_unique_id, "file_name": d.file_name}),
    )
}

fn video(
    name: &str,
    info: &pyrorust::types::DocumentInfo,
    w: i32,
    h: i32,
    duration: f64,
    file_name: &Option<String>,
) -> Value {
    obj(
        name,
        json!({"file_id": info.file_id, "file_unique_id": info.file_unique_id, "width": w, "height": h,
               "duration": duration, "file_name": file_name}),
    )
}

fn chat(c: &Chat) -> Value {
    let kind = match c.kind {
        ChatType::Private => "PRIVATE",
        ChatType::Bot => "BOT",
        ChatType::Group => "GROUP",
        ChatType::Supergroup => "SUPERGROUP",
        ChatType::Channel => "CHANNEL",
        ChatType::Forum => "FORUM",
        ChatType::Monoforum => "MONOFORUM",
        ChatType::Community => "COMMUNITY",
        _ => "?",
    };
    obj("Chat", json!({"id": c.id, "title": c.title, "type": kind}))
}

fn styled(name: &str, text: &RichText) -> Value {
    obj(name, json!({"text": rich_text(text)}))
}

fn rich_text(text: &RichText) -> Value {
    match text {
        RichText::Plain(t) => obj("RichTextPlain", json!({"text": t})),
        RichText::Bold(t) => styled("RichTextBold", t),
        RichText::Italic(t) => styled("RichTextItalic", t),
        RichText::Underline(t) => styled("RichTextUnderline", t),
        RichText::Strikethrough(t) => styled("RichTextStrikethrough", t),
        RichText::Spoiler(t) => styled("RichTextSpoiler", t),
        RichText::Subscript(t) => styled("RichTextSubscript", t),
        RichText::Superscript(t) => styled("RichTextSuperscript", t),
        RichText::Marked(t) => styled("RichTextMarked", t),
        RichText::Fixed(t) => styled("RichTextFixed", t),
        RichText::DateTime {
            text,
            date,
            relative,
            short_time,
            long_time,
            short_date,
            long_date,
            day_of_week,
        } => obj(
            "RichTextDateTime",
            json!({"text": rich_text(text), "date": date, "relative": relative, "short_time": short_time,
                   "long_time": long_time, "short_date": short_date, "long_date": long_date,
                   "day_of_week": day_of_week}),
        ),
        RichText::Mention { text, username } => obj(
            "RichTextMention",
            json!({"text": rich_text(text), "username": username}),
        ),
        RichText::Hashtag { text, hashtag } => obj(
            "RichTextHashtag",
            json!({"text": rich_text(text), "hashtag": hashtag}),
        ),
        RichText::Cashtag { text, cashtag } => obj(
            "RichTextCashtag",
            json!({"text": rich_text(text), "cashtag": cashtag}),
        ),
        RichText::BankCardNumber {
            text,
            bank_card_number,
        } => obj(
            "RichTextBankCardNumber",
            json!({"text": rich_text(text), "bank_card_number": bank_card_number}),
        ),
        RichText::TonAddress { text, address } => obj(
            "RichTextTonAddress",
            json!({"text": rich_text(text), "address": address}),
        ),
        RichText::BotCommand { text, bot_command } => obj(
            "RichTextBotCommand",
            json!({"text": rich_text(text), "bot_command": bot_command}),
        ),
        RichText::MentionName { text, user_id } => obj(
            "RichTextMentionName",
            json!({"text": rich_text(text), "user_id": user_id}),
        ),
        RichText::Url {
            text,
            url,
            is_cached,
        } => obj(
            "RichTextUrl",
            json!({"text": rich_text(text), "url": url, "is_cached": is_cached}),
        ),
        RichText::EmailAddress {
            text,
            email_address,
        } => obj(
            "RichTextEmailAddress",
            json!({"text": rich_text(text), "email_address": email_address}),
        ),
        RichText::PhoneNumber { text, phone_number } => obj(
            "RichTextPhoneNumber",
            json!({"text": rich_text(text), "phone_number": phone_number}),
        ),
        RichText::CustomEmoji {
            custom_emoji_id,
            alternative_text,
        } => obj(
            "RichTextCustomEmoji",
            json!({"custom_emoji_id": custom_emoji_id, "alternative_text": alternative_text}),
        ),
        RichText::Icon {
            document: d,
            width,
            height,
        } => obj(
            "RichTextIcon",
            json!({"document": opt(d.as_deref(), document), "width": width, "height": height}),
        ),
        RichText::MathematicalExpression { expression } => obj(
            "RichTextMathematicalExpression",
            json!({"expression": expression}),
        ),
        RichText::Button(b) => obj("RichTextButton", json!({"button": button(b)})),
        RichText::Diff { text, old_text } => obj(
            "RichTextDiff",
            json!({"text": rich_text(text), "old_text": rich_text(old_text)}),
        ),
        RichText::Reference { name, text } => obj(
            "RichTextReference",
            json!({"name": name, "text": rich_text(text)}),
        ),
        RichText::ReferenceLink {
            text,
            reference_name,
            url,
        } => obj(
            "RichTextReferenceLink",
            json!({"text": rich_text(text), "reference_name": reference_name, "url": url}),
        ),
        RichText::Anchor { name } => obj("RichTextAnchor", json!({"name": name})),
        RichText::AnchorLink {
            text,
            anchor_name,
            url,
        } => obj(
            "RichTextAnchorLink",
            json!({"text": rich_text(text), "anchor_name": anchor_name, "url": url}),
        ),
        RichText::Texts(texts) => obj(
            "RichTexts",
            json!({"texts": texts.iter().map(rich_text).collect::<Vec<_>>()}),
        ),
        other => panic!("unexpected {other:?}"),
    }
}

fn button(b: &InlineButton) -> Value {
    let mut fields = json!({
        "text": rich_text(&b.text),
        "style": b.style.map(|s| format!("{s:?}").to_uppercase()),
        "callback_data": null, "url": null, "web_app": null, "login_url": null, "user_id": null,
        "switch_inline_query": null, "switch_inline_query_current_chat": null,
        "requires_password": null, "copy_text": null, "is_disabled": null,
    });
    let (key, value) = match &b.action {
        None => return obj("InlineButton", fields),
        Some(InlineButtonAction::Callback {
            data,
            requires_password,
        }) => {
            fields["requires_password"] = json!(requires_password);
            let data = match std::str::from_utf8(data) {
                Ok(s) => json!(s),
                Err(_) => json!({"bytes": hex::encode(data)}),
            };
            ("callback_data", data)
        }
        Some(InlineButtonAction::Url(u)) => ("url", json!(u)),
        Some(InlineButtonAction::LoginUrl(l)) => (
            "login_url",
            obj(
                "LoginUrl",
                json!({"url": l.url, "forward_text": l.forward_text, "button_id": l.button_id}),
            ),
        ),
        Some(InlineButtonAction::UserProfile(id)) => ("user_id", json!(id)),
        Some(InlineButtonAction::SwitchInlineQuery(q)) => ("switch_inline_query", json!(q)),
        Some(InlineButtonAction::SwitchInlineQueryCurrentChat(q)) => {
            ("switch_inline_query_current_chat", json!(q))
        }
        Some(InlineButtonAction::WebApp(u)) => ("web_app", obj("WebAppInfo", json!({"url": u}))),
        Some(InlineButtonAction::CopyText(t)) => ("copy_text", json!(t)),
        Some(InlineButtonAction::Disabled) => ("is_disabled", json!(true)),
        Some(other) => panic!("unexpected action {other:?}"),
    };
    fields[key] = value;
    obj("InlineButton", fields)
}

fn caption(c: &Option<PageBlockCaption>) -> Value {
    opt(c.as_ref(), |c| {
        obj(
            "PageBlockCaption",
            json!({"text": rich_text(&c.text), "credit": opt(c.credit.as_ref(), rich_text)}),
        )
    })
}

fn credit(t: &Option<RichText>) -> Value {
    opt(t.as_ref(), rich_text)
}

fn blocks(list: &[PageBlock]) -> Value {
    Value::Array(list.iter().map(block).collect())
}

fn item(i: &PageBlockListItem) -> Value {
    obj(
        "PageBlockListItem",
        json!({"label": i.label, "blocks": blocks(&i.blocks), "has_checkbox": i.has_checkbox,
               "is_checked": i.is_checked, "value": i.value, "type": i.kind}),
    )
}

fn align(a: PageBlockHorizontalAlignment) -> Value {
    json!(format!("{a:?}").to_uppercase())
}

fn valign(a: PageBlockVerticalAlignment) -> Value {
    json!(format!("{a:?}").to_uppercase())
}

fn cell(c: &PageBlockTableCell) -> Value {
    obj(
        "PageBlockTableCell",
        json!({"text": credit(&c.text), "is_header": c.is_header, "colspan": c.colspan,
               "rowspan": c.rowspan, "align": align(c.align), "valign": valign(c.valign)}),
    )
}

fn block(b: &PageBlock) -> Value {
    match b {
        PageBlock::Title { title } => obj("PageBlockTitle", json!({"title": rich_text(title)})),
        PageBlock::Subtitle { subtitle } => obj(
            "PageBlockSubtitle",
            json!({"subtitle": rich_text(subtitle)}),
        ),
        PageBlock::AuthorDate {
            author,
            publish_date,
        } => obj(
            "PageBlockAuthorDate",
            json!({"author": rich_text(author), "publish_date": publish_date}),
        ),
        PageBlock::Header { header } => {
            obj("PageBlockHeader", json!({"header": rich_text(header)}))
        }
        PageBlock::Subheader { subheader } => obj(
            "PageBlockSubheader",
            json!({"subheader": rich_text(subheader)}),
        ),
        PageBlock::SectionHeading { text, size } => obj(
            "PageBlockSectionHeading",
            json!({"text": rich_text(text), "size": size}),
        ),
        PageBlock::Kicker { kicker } => {
            obj("PageBlockKicker", json!({"kicker": rich_text(kicker)}))
        }
        PageBlock::Paragraph { text } => {
            obj("PageBlockParagraph", json!({"text": rich_text(text)}))
        }
        PageBlock::Preformatted { text, language } => obj(
            "PageBlockPreformatted",
            json!({"text": rich_text(text), "language": language}),
        ),
        PageBlock::Footer { footer } => {
            obj("PageBlockFooter", json!({"footer": rich_text(footer)}))
        }
        PageBlock::Thinking { text } => obj("PageBlockThinking", json!({"text": rich_text(text)})),
        PageBlock::Divider => obj("PageBlockDivider", json!({})),
        PageBlock::MathematicalExpression { expression } => obj(
            "PageBlockMathematicalExpression",
            json!({"expression": expression}),
        ),
        PageBlock::Anchor { name } => obj("PageBlockAnchor", json!({"name": name})),
        PageBlock::List { items } => obj(
            "PageBlockList",
            json!({"items": items.iter().map(item).collect::<Vec<_>>()}),
        ),
        PageBlock::BlockQuote {
            blocks: b,
            credit: c,
        } => obj(
            "PageBlockBlockQuote",
            json!({"blocks": blocks(b), "credit": credit(c)}),
        ),
        PageBlock::ExpandableBlockQuote {
            blocks: b,
            text,
            credit: c,
        } => obj(
            "PageBlockExpandableBlockQuote",
            json!({"blocks": blocks(b), "text": credit(text), "credit": credit(c)}),
        ),
        PageBlock::PullQuote { text, credit: c } => obj(
            "PageBlockPullQuote",
            json!({"text": rich_text(text), "credit": credit(c)}),
        ),
        PageBlock::Animation {
            animation,
            caption: c,
            need_autoplay,
            has_spoiler,
        } => obj(
            "PageBlockAnimation",
            json!({"animation": opt(animation.as_deref(), |a| video("Animation", &a.info, a.width, a.height, a.duration, &a.file_name)),
                   "caption": caption(c), "need_autoplay": need_autoplay, "has_spoiler": has_spoiler}),
        ),
        PageBlock::Audio { audio, caption: c } => obj(
            "PageBlockAudio",
            json!({"audio": opt(audio.as_deref(), |a| obj("Audio", json!({
                       "file_id": a.info.file_id, "file_unique_id": a.info.file_unique_id,
                       "duration": a.duration, "title": a.title, "performer": a.performer,
                       "file_name": a.file_name}))),
                   "caption": caption(c)}),
        ),
        PageBlock::Document {
            document: d,
            caption: c,
        } => obj(
            "PageBlockDocument",
            json!({"document": document(d), "caption": caption(c)}),
        ),
        PageBlock::Photo {
            photo: p,
            caption: c,
            url,
            has_spoiler,
        } => obj(
            "PageBlockPhoto",
            json!({"photo": opt(p.as_deref(), photo), "caption": caption(c), "url": url,
                   "has_spoiler": has_spoiler}),
        ),
        PageBlock::Video {
            video: v,
            caption: c,
            need_autoplay,
            is_looped,
            has_spoiler,
        } => obj(
            "PageBlockVideo",
            json!({"video": opt(v.as_deref(), |v| video("Video", &v.info, v.width, v.height, v.duration, &v.file_name)),
                   "caption": caption(c), "need_autoplay": need_autoplay, "is_looped": is_looped,
                   "has_spoiler": has_spoiler}),
        ),
        PageBlock::VoiceNote {
            voice_note,
            caption: c,
        } => obj(
            "PageBlockVoiceNote",
            json!({"voice_note": obj("Voice", json!({"file_id": voice_note.info.file_id,
                       "file_unique_id": voice_note.info.file_unique_id, "duration": voice_note.duration})),
                   "caption": caption(c)}),
        ),
        PageBlock::Cover { cover } => obj("PageBlockCover", json!({"cover": block(cover)})),
        PageBlock::Embedded {
            url,
            html,
            poster_photo,
            width,
            height,
            caption: c,
            is_full_width,
            allow_scrolling,
        } => obj(
            "PageBlockEmbedded",
            json!({"url": url, "html": html, "poster_photo": opt(poster_photo.as_deref(), photo),
                   "width": width, "height": height, "caption": caption(c),
                   "is_full_width": is_full_width, "allow_scrolling": allow_scrolling}),
        ),
        PageBlock::EmbeddedPost {
            url,
            author,
            author_photo,
            date,
            blocks: b,
            caption: c,
        } => obj(
            "PageBlockEmbeddedPost",
            json!({"url": url, "author": author, "author_photo": opt(author_photo.as_deref(), photo),
                   "date": date, "blocks": blocks(b), "caption": caption(c)}),
        ),
        PageBlock::Collage {
            blocks: b,
            caption: c,
        } => obj(
            "PageBlockCollage",
            json!({"blocks": blocks(b), "caption": caption(c)}),
        ),
        PageBlock::Slideshow {
            blocks: b,
            caption: c,
        } => obj(
            "PageBlockSlideshow",
            json!({"blocks": blocks(b), "caption": caption(c)}),
        ),
        PageBlock::ChatLink { chat: c } => obj(
            "PageBlockChatLink",
            json!({"chat": opt(c.as_deref(), chat)}),
        ),
        PageBlock::Table {
            caption: c,
            cells,
            is_bordered,
            is_striped,
            is_compact,
        } => obj(
            "PageBlockTable",
            json!({"caption": credit(c),
                   "cells": cells.iter().map(|r| r.iter().map(cell).collect::<Vec<_>>()).collect::<Vec<_>>(),
                   "is_bordered": is_bordered, "is_striped": is_striped, "is_compact": is_compact}),
        ),
        PageBlock::Details {
            header,
            blocks: b,
            is_open,
        } => obj(
            "PageBlockDetails",
            json!({"header": rich_text(header), "blocks": blocks(b), "is_open": is_open}),
        ),
        PageBlock::RelatedArticles { header, articles } => obj(
            "PageBlockRelatedArticles",
            json!({"header": rich_text(header), "articles": articles.iter().map(|a| obj(
                "PageBlockRelatedArticle",
                json!({"url": a.url, "title": a.title, "description": a.description,
                       "photo": opt(a.photo.as_ref(), photo), "author": a.author,
                       "publish_date": a.publish_date}),
            )).collect::<Vec<_>>()}),
        ),
        PageBlock::Map {
            location,
            zoom,
            width,
            height,
            caption: c,
        } => obj(
            "PageBlockMap",
            json!({"location": opt(location.as_ref(), |l| obj("Location",
                       json!({"latitude": l.latitude, "longitude": l.longitude}))),
                   "zoom": zoom, "width": width, "height": height, "caption": caption(c)}),
        ),
        PageBlock::ButtonRow { buttons, align: a } => obj(
            "PageBlockButtonRow",
            json!({"buttons": buttons.iter().map(button).collect::<Vec<_>>(),
                   "align": a.map(align)}),
        ),
        PageBlock::Unsupported => obj("PageBlockUnsupported", json!({})),
        other => panic!("unexpected {other:?}"),
    }
}

fn rich_message(r: &RichMessage) -> Value {
    obj(
        "RichMessage",
        json!({"blocks": blocks(&r.blocks), "is_rtl": r.is_rtl, "is_full": r.is_full}),
    )
}

#[test]
fn rich_messages_parse_as_pyrofork() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("vectors/pyrofork_rich.json")).unwrap();
    assert_eq!(cases.len(), 10);
    for case in &cases {
        let name = case["name"].as_str().unwrap();
        let bytes = hex::decode(case["raw"].as_str().unwrap()).unwrap();
        let got = match case["kind"].as_str().unwrap() {
            "rich" => rich_message(&RichMessage::from_raw(
                &enums::RichMessage::from_bytes(&bytes).unwrap(),
            )),
            "message" => {
                let raw = enums::Message::from_bytes(&bytes).unwrap();
                let message = Message::from_raw(&raw, &Default::default(), &Default::default());
                opt(message.rich_message.as_deref(), rich_message)
            }
            "draft" => {
                let raw = enums::DraftMessage::from_bytes(&bytes).unwrap();
                let draft = DraftMessage::from_raw(&raw).unwrap();
                assert_eq!(json!(draft.text), case["text"], "{name}: text");
                opt(draft.rich_message.as_deref(), rich_message)
            }
            other => panic!("{other}"),
        };
        if got != case["want"] {
            let got = serde_json::to_string_pretty(&got).unwrap();
            let want = serde_json::to_string_pretty(&case["want"]).unwrap();
            let line = got
                .lines()
                .zip(want.lines())
                .position(|(a, b)| a != b)
                .unwrap_or(0);
            panic!(
                "{name}: differs at line {line}\n got: {}\nwant: {}",
                got.lines()
                    .skip(line.saturating_sub(8))
                    .take(16)
                    .collect::<Vec<_>>()
                    .join("\n"),
                want.lines()
                    .skip(line.saturating_sub(8))
                    .take(16)
                    .collect::<Vec<_>>()
                    .join("\n")
            );
        }
    }
}

#[test]
fn ordered_list_labels() {
    // Letters past z go on as in spreadsheets; roman numerals stop at 3999.
    let rich = RichMessage::from_raw(
        &enums::RichMessage::from_bytes(
            &hex::decode(
                serde_json::from_str::<Vec<Value>>(include_str!("vectors/pyrofork_rich.json"))
                    .unwrap()
                    .iter()
                    .find(|c| c["name"] == "lists")
                    .unwrap()["raw"]
                    .as_str()
                    .unwrap(),
            )
            .unwrap(),
        )
        .unwrap(),
    );
    let PageBlock::List { items } = &rich.blocks[0] else {
        panic!()
    };
    let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
    assert_eq!(&labels[..4], ["0.", "AA.", "ZZ.", "ab."]);
}
