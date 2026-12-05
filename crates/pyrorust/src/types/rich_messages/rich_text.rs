//! Rich texts and the buttons of rich messages (pyrofork
//! `types/rich_messages/rich_text.py` and `inline_button.py`).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{ButtonStyle, Document, InlineButtonAction, LoginUrl};

/// The media and anchors of a rich message, shared by its blocks and texts
/// while they are parsed (pyrofork `RichMessageParseContext`).
#[derive(Default)]
pub(crate) struct ParseContext<'a> {
    pub(crate) photos: HashMap<i64, &'a enums::Photo>,
    pub(crate) documents: HashMap<i64, &'a types::Document>,
    /// Anchor name → whether it has a text (a reference).
    pub(crate) anchors: HashMap<String, bool>,
}

/// A formatted text of a rich message (pyrofork `RichText` and its
/// subclasses, one variant each, named without the `RichText` prefix;
/// `RichTexts` is [`RichText::Texts`]).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum RichText {
    /// A plain text.
    Plain(String),
    /// A bold text.
    Bold(Box<RichText>),
    /// An italic text.
    Italic(Box<RichText>),
    /// An underlined text.
    Underline(Box<RichText>),
    /// A strikethrough text.
    Strikethrough(Box<RichText>),
    /// A spoiler.
    Spoiler(Box<RichText>),
    /// A subscript text.
    Subscript(Box<RichText>),
    /// A superscript text.
    Superscript(Box<RichText>),
    /// A marked text.
    Marked(Box<RichText>),
    /// A monospace text.
    Fixed(Box<RichText>),
    /// A date and time, shown in the reader's time zone.
    DateTime {
        /// The text.
        text: Box<RichText>,
        /// The point in time (unix time).
        date: i32,
        /// Shown relative to now.
        relative: bool,
        /// With a short time.
        short_time: bool,
        /// With a long time.
        long_time: bool,
        /// With a short date.
        short_date: bool,
        /// With a long date.
        long_date: bool,
        /// With the day of the week.
        day_of_week: bool,
    },
    /// A mention by username (detected by Telegram).
    Mention {
        /// The text.
        text: Box<RichText>,
        /// The username, without `@`.
        username: Option<String>,
    },
    /// A hashtag (detected by Telegram).
    Hashtag {
        /// The text.
        text: Box<RichText>,
        /// The hashtag, without `#`.
        hashtag: Option<String>,
    },
    /// A cashtag (detected by Telegram).
    Cashtag {
        /// The text.
        text: Box<RichText>,
        /// The cashtag, without `$`.
        cashtag: Option<String>,
    },
    /// A bank card number (detected by Telegram).
    BankCardNumber {
        /// The text.
        text: Box<RichText>,
        /// The number.
        bank_card_number: Option<String>,
    },
    /// A TON address (detected by Telegram).
    TonAddress {
        /// The text.
        text: Box<RichText>,
        /// The address.
        address: Option<String>,
    },
    /// A bot command (detected by Telegram).
    BotCommand {
        /// The text.
        text: Box<RichText>,
        /// The command, without `/`.
        bot_command: Option<String>,
    },
    /// A mention of a user by id.
    MentionName {
        /// The text.
        text: Box<RichText>,
        /// The user.
        user_id: i64,
    },
    /// A link.
    Url {
        /// The text.
        text: Box<RichText>,
        /// The URL.
        url: String,
        /// Whether Telegram has a preview of it.
        is_cached: bool,
    },
    /// An email address.
    EmailAddress {
        /// The text.
        text: Box<RichText>,
        /// The address.
        email_address: String,
    },
    /// A phone number.
    PhoneNumber {
        /// The text.
        text: Box<RichText>,
        /// The number.
        phone_number: String,
    },
    /// A custom emoji.
    CustomEmoji {
        /// The emoji's id.
        custom_emoji_id: i64,
        /// The text shown without it.
        alternative_text: String,
    },
    /// A small image in the text (received only).
    Icon {
        /// The image, when it came along.
        document: Option<Box<Document>>,
        /// Its width.
        width: i32,
        /// Its height.
        height: i32,
    },
    /// A formula.
    MathematicalExpression {
        /// Its source.
        expression: String,
    },
    /// A button.
    Button(Box<InlineButton>),
    /// A change of a text (received only).
    Diff {
        /// The new text.
        text: Box<RichText>,
        /// The old text.
        old_text: Box<RichText>,
    },
    /// A text that links can point to.
    Reference {
        /// Its name.
        name: String,
        /// The text.
        text: Box<RichText>,
    },
    /// A link to a [`RichText::Reference`].
    ReferenceLink {
        /// The text.
        text: Box<RichText>,
        /// The name of the reference.
        reference_name: String,
        /// The URL as received.
        url: Option<String>,
    },
    /// A point that links can point to.
    Anchor {
        /// Its name.
        name: String,
    },
    /// A link to an anchor.
    AnchorLink {
        /// The text.
        text: Box<RichText>,
        /// The name of the anchor.
        anchor_name: String,
        /// The URL as received.
        url: Option<String>,
    },
    /// Texts one after the other (pyrofork `RichTexts`).
    Texts(Vec<RichText>),
}

impl From<&str> for RichText {
    fn from(text: &str) -> Self {
        RichText::Plain(text.to_owned())
    }
}

impl From<String> for RichText {
    fn from(text: String) -> Self {
        RichText::Plain(text)
    }
}

/// pyrofork `is_empty_raw_rich_text` (TDLib's `RichText::empty()`).
pub(crate) fn is_empty_raw(text: &enums::RichText) -> bool {
    match text {
        enums::RichText::TextEmpty => true,
        enums::RichText::TextPlain(t) => t.text.is_empty(),
        _ => false,
    }
}

/// The text inside a raw rich text, if it has one.
fn inner(text: &enums::RichText) -> Option<&enums::RichText> {
    use enums::RichText as R;
    Some(match text {
        R::TextBold(t) => &t.text,
        R::TextItalic(t) => &t.text,
        R::TextUnderline(t) => &t.text,
        R::TextStrike(t) => &t.text,
        R::TextFixed(t) => &t.text,
        R::TextUrl(t) => &t.text,
        R::TextEmail(t) => &t.text,
        R::TextSubscript(t) => &t.text,
        R::TextSuperscript(t) => &t.text,
        R::TextMarked(t) => &t.text,
        R::TextPhone(t) => &t.text,
        R::TextAnchor(t) => &t.text,
        R::TextSpoiler(t) => &t.text,
        R::TextMention(t) => &t.text,
        R::TextHashtag(t) => &t.text,
        R::TextBotCommand(t) => &t.text,
        R::TextCashtag(t) => &t.text,
        R::TextAutoUrl(t) => &t.text,
        R::TextAutoEmail(t) => &t.text,
        R::TextAutoPhone(t) => &t.text,
        R::TextBankCard(t) => &t.text,
        R::TextMentionName(t) => &t.text,
        R::TextDate(t) => &t.text,
        R::TextDiff(t) => &t.text,
        R::TextButton(t) => &t.text,
        R::TextTonAddress(t) => &t.text,
        _ => return None,
    })
}

/// pyrofork `get_raw_full_text` (TDLib's `RichText::get_full_text()`).
pub(crate) fn raw_full_text(text: &enums::RichText) -> String {
    use enums::RichText as R;
    match text {
        R::TextPlain(t) => t.text.clone(),
        R::TextMath(t) => t.source.clone(),
        R::TextCustomEmoji(t) => t.alt.clone(),
        R::TextConcat(t) => t.texts.iter().map(raw_full_text).collect(),
        R::TextDiff(t) => raw_full_text(&t.text) + &raw_full_text(&t.old_text),
        other => inner(other).map(raw_full_text).unwrap_or_default(),
    }
}

/// pyrofork `collect_anchors` for a rich text: its anchors in the order
/// pyrofork walks the raw objects (the first one of a name wins).
pub(crate) fn collect_text_anchors(text: &enums::RichText, anchors: &mut HashMap<String, bool>) {
    use enums::RichText as R;
    match text {
        R::TextAnchor(t) => {
            anchors
                .entry(t.name.clone())
                .or_insert(!is_empty_raw(&t.text));
            collect_text_anchors(&t.text, anchors);
        }
        R::TextConcat(t) => t
            .texts
            .iter()
            .for_each(|t| collect_text_anchors(t, anchors)),
        R::TextDiff(t) => {
            collect_text_anchors(&t.text, anchors);
            collect_text_anchors(&t.old_text, anchors);
        }
        other => {
            if let Some(t) = inner(other) {
                collect_text_anchors(t, anchors);
            }
        }
    }
}

fn trim_first(text: String, c: char) -> String {
    match text.strip_prefix(c) {
        Some(rest) => rest.to_owned(),
        None => text,
    }
}

/// Python's `urllib.parse.unquote`: `%XX` sequences decoded as UTF-8,
/// invalid bytes replaced.
pub(crate) fn unquote(text: &str) -> String {
    if !text.contains('%') {
        return text.to_owned();
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = &bytes[i + 1..i + 3];
            let digits = hex.iter().all(u8::is_ascii_hexdigit);
            let value = std::str::from_utf8(hex).ok().filter(|_| digits);
            if let Some(b) = value.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl RichText {
    /// pyrofork `RichText._parse` with an empty context (no media, no
    /// anchors).
    pub fn from_raw(text: &enums::RichText) -> RichText {
        Self::parse(text, &ParseContext::default())
    }

    /// pyrofork `RichText._parse`.
    pub(crate) fn parse(text: &enums::RichText, cx: &ParseContext<'_>) -> RichText {
        use enums::RichText as R;
        let p = |t: &enums::RichText| Box::new(Self::parse(t, cx));
        match text {
            R::TextEmpty => RichText::Plain(String::new()),
            R::TextPlain(t) => RichText::Plain(t.text.clone()),
            R::TextBold(t) => RichText::Bold(p(&t.text)),
            R::TextItalic(t) => RichText::Italic(p(&t.text)),
            R::TextUnderline(t) => RichText::Underline(p(&t.text)),
            R::TextStrike(t) => RichText::Strikethrough(p(&t.text)),
            R::TextSpoiler(t) => RichText::Spoiler(p(&t.text)),
            R::TextSubscript(t) => RichText::Subscript(p(&t.text)),
            R::TextSuperscript(t) => RichText::Superscript(p(&t.text)),
            R::TextMarked(t) => RichText::Marked(p(&t.text)),
            R::TextFixed(t) => RichText::Fixed(p(&t.text)),
            R::TextConcat(t) => {
                RichText::Texts(t.texts.iter().map(|t| Self::parse(t, cx)).collect())
            }
            R::TextUrl(t) => {
                if let Some(anchor) = t.url.strip_prefix('#') {
                    for name in [anchor.to_owned(), unquote(anchor)] {
                        if let Some(&has_text) = cx.anchors.get(&name) {
                            let url = Some(t.url.clone());
                            return if has_text {
                                RichText::ReferenceLink {
                                    text: p(&t.text),
                                    reference_name: name,
                                    url,
                                }
                            } else {
                                RichText::AnchorLink {
                                    text: p(&t.text),
                                    anchor_name: name,
                                    url,
                                }
                            };
                        }
                    }
                }
                RichText::Url {
                    text: p(&t.text),
                    url: t.url.clone(),
                    is_cached: t.webpage_id != 0,
                }
            }
            R::TextEmail(t) => RichText::EmailAddress {
                text: p(&t.text),
                email_address: t.email.clone(),
            },
            R::TextPhone(t) => RichText::PhoneNumber {
                text: p(&t.text),
                phone_number: t.phone.clone(),
            },
            R::TextImage(t) => RichText::Icon {
                document: cx.documents.get(&t.document_id).map(|d| {
                    Box::new(Document::from_document(
                        d,
                        crate::types::media::document_file_name(d),
                    ))
                }),
                width: t.w,
                height: t.h,
            },
            R::TextAnchor(t) if is_empty_raw(&t.text) => RichText::Anchor {
                name: t.name.clone(),
            },
            R::TextAnchor(t) => RichText::Reference {
                name: t.name.clone(),
                text: p(&t.text),
            },
            R::TextMath(t) => RichText::MathematicalExpression {
                expression: t.source.clone(),
            },
            R::TextCustomEmoji(t) => RichText::CustomEmoji {
                custom_emoji_id: t.document_id,
                alternative_text: t.alt.clone(),
            },
            R::TextMention(t) => RichText::Mention {
                text: p(&t.text),
                username: Some(trim_first(raw_full_text(&t.text), '@')),
            },
            R::TextHashtag(t) => RichText::Hashtag {
                text: p(&t.text),
                hashtag: Some(trim_first(raw_full_text(&t.text), '#')),
            },
            R::TextCashtag(t) => RichText::Cashtag {
                text: p(&t.text),
                cashtag: Some(trim_first(raw_full_text(&t.text), '$')),
            },
            R::TextBotCommand(t) => RichText::BotCommand {
                text: p(&t.text),
                bot_command: Some(trim_first(raw_full_text(&t.text), '/')),
            },
            R::TextAutoUrl(t) => RichText::Url {
                text: p(&t.text),
                url: raw_full_text(&t.text),
                is_cached: false,
            },
            R::TextAutoEmail(t) => RichText::EmailAddress {
                text: p(&t.text),
                email_address: raw_full_text(&t.text),
            },
            R::TextAutoPhone(t) => RichText::PhoneNumber {
                text: p(&t.text),
                phone_number: raw_full_text(&t.text),
            },
            R::TextBankCard(t) => RichText::BankCardNumber {
                text: p(&t.text),
                bank_card_number: Some(raw_full_text(&t.text)),
            },
            R::TextTonAddress(t) => RichText::TonAddress {
                text: p(&t.text),
                address: Some(raw_full_text(&t.text)),
            },
            R::TextMentionName(t) => RichText::MentionName {
                text: p(&t.text),
                user_id: t.user_id,
            },
            R::TextDate(t) => RichText::DateTime {
                text: p(&t.text),
                date: t.date,
                relative: t.relative,
                short_time: t.short_time,
                long_time: t.long_time,
                short_date: t.short_date,
                long_date: t.long_date,
                day_of_week: t.day_of_week,
            },
            R::TextDiff(t) => RichText::Diff {
                text: p(&t.text),
                old_text: p(&t.old_text),
            },
            R::TextButton(t) => RichText::Button(Box::new(InlineButton::parse(
                &t.text,
                &t.r#type,
                t.style.as_ref(),
                cx,
            ))),
        }
    }
}

/// pyrofork `parse_optional_rich_text`: `None` for an empty text.
pub(crate) fn parse_optional(text: &enums::RichText, cx: &ParseContext<'_>) -> Option<RichText> {
    (!is_empty_raw(text)).then(|| RichText::parse(text, cx))
}

/// A button inside a rich message (pyrofork `InlineButton`).
#[derive(Debug, Clone, PartialEq)]
pub struct InlineButton {
    /// Its text: plain texts, custom emoji or texts of them.
    pub text: RichText,
    /// Its look.
    pub style: Option<ButtonStyle>,
    /// What it does; `None` for a received button whose action pyrofork
    /// doesn't read (games, payments, input-only types).
    pub action: Option<InlineButtonAction>,
}

impl InlineButton {
    /// pyrofork `InlineButton._parse`.
    pub(crate) fn parse(
        text: &enums::RichText,
        kind: &enums::InlineButtonType,
        style: Option<&enums::RichButtonStyle>,
        cx: &ParseContext<'_>,
    ) -> InlineButton {
        use enums::InlineButtonType as T;
        let action = match kind {
            T::InlineButtonTypeCallback(t) => Some(InlineButtonAction::Callback {
                data: t.data.clone(),
                requires_password: t.requires_password,
            }),
            T::InlineButtonTypeUrl(t) => Some(InlineButtonAction::Url(t.url.clone())),
            T::InlineButtonTypeUrlAuth(t) => Some(InlineButtonAction::LoginUrl(LoginUrl {
                url: t.url.clone(),
                forward_text: t.fwd_text.clone(),
                button_id: Some(t.button_id),
                ..LoginUrl::default()
            })),
            T::InlineButtonTypeUserProfile(t) => Some(InlineButtonAction::UserProfile(t.user_id)),
            T::InlineButtonTypeSwitchInline(t) if t.same_peer => Some(
                InlineButtonAction::SwitchInlineQueryCurrentChat(t.query.clone()),
            ),
            T::InlineButtonTypeSwitchInline(t) => {
                Some(InlineButtonAction::SwitchInlineQuery(t.query.clone()))
            }
            T::InlineButtonTypeWebView(t) => Some(InlineButtonAction::WebApp(t.url.clone())),
            T::InlineButtonTypeCopy(t) => Some(InlineButtonAction::CopyText(t.copy_text.clone())),
            T::InlineButtonTypeDisabled => Some(InlineButtonAction::Disabled),
            _ => None,
        };
        InlineButton {
            text: RichText::parse(text, cx),
            style: style.map(parse_style),
            action,
        }
    }
}

/// pyrofork `parse_rich_button_style`.
fn parse_style(style: &enums::RichButtonStyle) -> ButtonStyle {
    let enums::RichButtonStyle::RichButtonStyle(s) = style;
    if s.bg_primary {
        ButtonStyle::Primary
    } else if s.bg_danger {
        ButtonStyle::Danger
    } else if s.bg_success {
        ButtonStyle::Success
    } else if s.link {
        ButtonStyle::Link
    } else {
        ButtonStyle::Default
    }
}
