//! Message entities (pyrofork `types.MessageEntity` and `enums.MessageEntityType`).

use pyrorust_tl::{enums, types};

/// The kind of a message entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MessageEntityType {
    /// `@username`
    Mention,
    /// `#hashtag`
    Hashtag,
    /// `$USD`
    Cashtag,
    /// `/start@bot`
    BotCommand,
    /// `https://pyrogram.org`
    Url,
    /// An e-mail address.
    Email,
    /// A phone number.
    PhoneNumber,
    /// Bold text.
    Bold,
    /// Italic text.
    Italic,
    /// Underlined text.
    Underline,
    /// Strikethrough text.
    Strikethrough,
    /// Spoiler text.
    Spoiler,
    /// Monowidth string.
    Code,
    /// Monowidth block (see `language`).
    Pre,
    /// Block quotation (`collapsed` for an expandable one).
    Blockquote,
    /// A clickable text URL.
    TextLink,
    /// A mention of a user without username (see `user_id`).
    TextMention,
    /// A bank card number.
    BankCard,
    /// A custom emoji.
    CustomEmoji,
    /// A formatted date.
    FormattedDate,
    /// A TON address.
    TonAddress,
    /// Text added by AI.
    DiffInsert,
    /// Text replaced by AI (see `old_text`).
    DiffReplace,
    /// Text removed by AI.
    DiffDelete,
    /// An entity this version does not know.
    Unknown,
}

/// A special part of a text (pyrofork `types.MessageEntity`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageEntity {
    /// Kind.
    pub kind: MessageEntityType,
    /// Offset in UTF-16 code units.
    pub offset: i32,
    /// Length in UTF-16 code units.
    pub length: i32,
    /// URL, for text links.
    pub url: Option<String>,
    /// The mentioned user, for text mentions.
    pub user_id: Option<i64>,
    /// Language, for pre blocks.
    pub language: Option<String>,
    /// Custom emoji id.
    pub custom_emoji_id: Option<i64>,
    /// Collapsed blockquote.
    pub collapsed: Option<bool>,
    /// Unix time of a formatted date.
    pub date: Option<i32>,
    /// Formatted date: relative.
    pub relative: Option<bool>,
    /// Formatted date: short time.
    pub short_time: Option<bool>,
    /// Formatted date: long time.
    pub long_time: Option<bool>,
    /// Formatted date: short date.
    pub short_date: Option<bool>,
    /// Formatted date: long date.
    pub long_date: Option<bool>,
    /// Formatted date: day of week.
    pub day_of_week: Option<bool>,
    /// Replaced text, for AI replacements.
    pub old_text: Option<String>,
}

impl MessageEntity {
    /// An entity with only kind, offset and length.
    pub fn new(kind: MessageEntityType, offset: i32, length: i32) -> Self {
        MessageEntity {
            kind,
            offset,
            length,
            url: None,
            user_id: None,
            language: None,
            custom_emoji_id: None,
            collapsed: None,
            date: None,
            relative: None,
            short_time: None,
            long_time: None,
            short_date: None,
            long_date: None,
            day_of_week: None,
            old_text: None,
        }
    }

    /// Converts a raw entity (pyrofork `MessageEntity._parse`).
    pub fn from_raw(entity: &enums::MessageEntity) -> Self {
        use enums::MessageEntity as M;
        use MessageEntityType as T;
        let (kind, offset, length) = match entity {
            M::MessageEntityUnknown(e) => (T::Unknown, e.offset, e.length),
            M::MessageEntityMention(e) => (T::Mention, e.offset, e.length),
            M::MessageEntityHashtag(e) => (T::Hashtag, e.offset, e.length),
            M::MessageEntityBotCommand(e) => (T::BotCommand, e.offset, e.length),
            M::MessageEntityUrl(e) => (T::Url, e.offset, e.length),
            M::MessageEntityEmail(e) => (T::Email, e.offset, e.length),
            M::MessageEntityBold(e) => (T::Bold, e.offset, e.length),
            M::MessageEntityItalic(e) => (T::Italic, e.offset, e.length),
            M::MessageEntityCode(e) => (T::Code, e.offset, e.length),
            M::MessageEntityPre(e) => (T::Pre, e.offset, e.length),
            M::MessageEntityTextUrl(e) => (T::TextLink, e.offset, e.length),
            M::MessageEntityMentionName(e) => (T::TextMention, e.offset, e.length),
            M::InputMessageEntityMentionName(e) => (T::TextMention, e.offset, e.length),
            M::MessageEntityPhone(e) => (T::PhoneNumber, e.offset, e.length),
            M::MessageEntityCashtag(e) => (T::Cashtag, e.offset, e.length),
            M::MessageEntityUnderline(e) => (T::Underline, e.offset, e.length),
            M::MessageEntityStrike(e) => (T::Strikethrough, e.offset, e.length),
            M::MessageEntityBankCard(e) => (T::BankCard, e.offset, e.length),
            M::MessageEntitySpoiler(e) => (T::Spoiler, e.offset, e.length),
            M::MessageEntityCustomEmoji(e) => (T::CustomEmoji, e.offset, e.length),
            M::MessageEntityBlockquote(e) => (T::Blockquote, e.offset, e.length),
            M::MessageEntityFormattedDate(e) => (T::FormattedDate, e.offset, e.length),
            M::MessageEntityTonAddress(e) => (T::TonAddress, e.offset, e.length),
            M::MessageEntityDiffInsert(e) => (T::DiffInsert, e.offset, e.length),
            M::MessageEntityDiffReplace(e) => (T::DiffReplace, e.offset, e.length),
            M::MessageEntityDiffDelete(e) => (T::DiffDelete, e.offset, e.length),
        };
        let mut out = MessageEntity::new(kind, offset, length);
        match entity {
            M::MessageEntityPre(e) => out.language = Some(e.language.clone()),
            M::MessageEntityTextUrl(e) => out.url = Some(e.url.clone()),
            M::MessageEntityMentionName(e) => out.user_id = Some(e.user_id),
            M::InputMessageEntityMentionName(e) => {
                if let enums::InputUser::InputUser(u) = &e.user_id {
                    out.user_id = Some(u.user_id);
                }
            }
            M::MessageEntityCustomEmoji(e) => out.custom_emoji_id = Some(e.document_id),
            M::MessageEntityBlockquote(e) => out.collapsed = Some(e.collapsed),
            M::MessageEntityFormattedDate(e) => {
                out.date = Some(e.date);
                out.relative = Some(e.relative);
                out.short_time = Some(e.short_time);
                out.long_time = Some(e.long_time);
                out.short_date = Some(e.short_date);
                out.long_date = Some(e.long_date);
                out.day_of_week = Some(e.day_of_week);
            }
            M::MessageEntityDiffReplace(e) => out.old_text = Some(e.old_text.clone()),
            _ => {}
        }
        out
    }

    /// The raw entity to send (pyrofork `MessageEntity.write`). Text
    /// mentions need the user's access hash; `None` drops them.
    pub fn to_raw(
        &self,
        mention: impl Fn(i64) -> Option<enums::InputUser>,
    ) -> Option<enums::MessageEntity> {
        use MessageEntityType as T;
        let (offset, length) = (self.offset, self.length);
        Some(match self.kind {
            T::Mention => types::MessageEntityMention { offset, length }.into(),
            T::Hashtag => types::MessageEntityHashtag { offset, length }.into(),
            T::Cashtag => types::MessageEntityCashtag { offset, length }.into(),
            T::BotCommand => types::MessageEntityBotCommand { offset, length }.into(),
            T::Url => types::MessageEntityUrl { offset, length }.into(),
            T::Email => types::MessageEntityEmail { offset, length }.into(),
            T::PhoneNumber => types::MessageEntityPhone { offset, length }.into(),
            T::Bold => types::MessageEntityBold { offset, length }.into(),
            T::Italic => types::MessageEntityItalic { offset, length }.into(),
            T::Underline => types::MessageEntityUnderline { offset, length }.into(),
            T::Strikethrough => types::MessageEntityStrike { offset, length }.into(),
            T::Spoiler => types::MessageEntitySpoiler { offset, length }.into(),
            T::Code => types::MessageEntityCode { offset, length }.into(),
            T::Pre => types::MessageEntityPre {
                offset,
                length,
                language: self.language.clone().unwrap_or_default(),
            }
            .into(),
            T::Blockquote => types::MessageEntityBlockquote {
                collapsed: self.collapsed.unwrap_or(false),
                offset,
                length,
            }
            .into(),
            T::TextLink => types::MessageEntityTextUrl {
                offset,
                length,
                url: self.url.clone()?,
            }
            .into(),
            T::TextMention => types::InputMessageEntityMentionName {
                offset,
                length,
                user_id: mention(self.user_id?)?,
            }
            .into(),
            T::BankCard => types::MessageEntityBankCard { offset, length }.into(),
            T::CustomEmoji => types::MessageEntityCustomEmoji {
                offset,
                length,
                document_id: self.custom_emoji_id?,
            }
            .into(),
            T::FormattedDate => types::MessageEntityFormattedDate {
                relative: self.relative.unwrap_or(false),
                short_time: self.short_time.unwrap_or(false),
                long_time: self.long_time.unwrap_or(false),
                short_date: self.short_date.unwrap_or(false),
                long_date: self.long_date.unwrap_or(false),
                day_of_week: self.day_of_week.unwrap_or(false),
                offset,
                length,
                date: self.date?,
            }
            .into(),
            T::TonAddress => types::MessageEntityTonAddress { offset, length }.into(),
            T::DiffInsert => types::MessageEntityDiffInsert { offset, length }.into(),
            T::DiffReplace => types::MessageEntityDiffReplace {
                offset,
                length,
                old_text: self.old_text.clone()?,
            }
            .into(),
            T::DiffDelete => types::MessageEntityDiffDelete { offset, length }.into(),
            T::Unknown => types::MessageEntityUnknown { offset, length }.into(),
        })
    }
}
