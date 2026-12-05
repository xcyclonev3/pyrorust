//! AI text composition (pyrofork
//! `types/messages_and_media/text_composition_style.py`,
//! `text_composition_style_example.py` and `fixed_text.py`).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{FormattedText, User};

/// A style of AI text composition (pyrofork `TextCompositionStyle`): one of
/// Telegram's (`is_custom` false, `name` its tone) or one made by a user
/// (`name` its slug).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextCompositionStyle {
    /// The tone of Telegram's styles, the slug of the custom ones.
    pub name: String,
    /// Its title.
    pub title: String,
    /// Made by a user.
    pub is_custom: bool,
    /// The custom emoji shown for it.
    pub custom_emoji_id: Option<i64>,
    /// The user made it (custom styles).
    pub is_creator: Option<bool>,
    /// How many users added it (custom styles).
    pub install_count: Option<i32>,
    /// Its prompt (custom styles of the user).
    pub prompt: Option<String>,
    /// The user who made it, when shown.
    pub creator: Option<User>,
    /// An example in English (custom styles).
    pub english_example: Option<Box<TextCompositionStyleExample>>,
}

impl TextCompositionStyle {
    /// pyrofork `TextCompositionStyle._parse`; a creator not among `users`
    /// is `me` when it's the account (the styles given when creating or
    /// editing one come without users).
    pub fn from_raw(
        tone: &enums::AiComposeTone,
        users: &HashMap<i64, enums::User>,
        me: Option<&User>,
    ) -> Self {
        match tone {
            enums::AiComposeTone::AiComposeToneDefault(t) => TextCompositionStyle {
                name: t.tone.clone(),
                title: t.title.clone(),
                is_custom: false,
                custom_emoji_id: Some(t.emoji_id).filter(|id| *id != 0),
                ..TextCompositionStyle::default()
            },
            enums::AiComposeTone::AiComposeTone(t) => TextCompositionStyle {
                name: t.slug.clone(),
                title: t.title.clone(),
                is_custom: true,
                custom_emoji_id: t.emoji_id,
                is_creator: Some(t.creator),
                install_count: t.installs_count,
                prompt: t.prompt.clone(),
                creator: t.author_id.and_then(|id| {
                    users
                        .get(&id)
                        .and_then(User::from_raw)
                        .or_else(|| me.filter(|me| me.id == id).cloned())
                }),
                english_example: t
                    .example_english
                    .as_ref()
                    .map(|e| Box::new(TextCompositionStyleExample::from_raw(e))),
            },
        }
    }

    /// The link that adds a custom style (pyrofork `link`).
    pub fn link(&self) -> Option<String> {
        self.is_custom
            .then(|| format!("https://t.me/addstyle/{}", self.name))
    }

    /// pyrofork `TextCompositionStyle.write`.
    pub fn to_raw(&self) -> enums::InputAiComposeTone {
        if self.is_custom {
            types::InputAiComposeToneSlug {
                slug: self.name.clone(),
            }
            .into()
        } else {
            types::InputAiComposeToneDefault {
                tone: self.name.clone(),
            }
            .into()
        }
    }
}

/// A style given by name (a tone of Telegram's, or the slug of a custom
/// one) or as a [`TextCompositionStyle`] (pyrofork's `str` or
/// `TextCompositionStyle`).
#[derive(Debug, Clone, PartialEq)]
pub enum TextCompositionStyleRef {
    /// A tone or a slug, looked for in the user's styles.
    Name(String),
    /// A style read before.
    Style(Box<TextCompositionStyle>),
}

impl From<&str> for TextCompositionStyleRef {
    fn from(name: &str) -> Self {
        TextCompositionStyleRef::Name(name.to_owned())
    }
}

impl From<String> for TextCompositionStyleRef {
    fn from(name: String) -> Self {
        TextCompositionStyleRef::Name(name)
    }
}

impl From<TextCompositionStyle> for TextCompositionStyleRef {
    fn from(style: TextCompositionStyle) -> Self {
        TextCompositionStyleRef::Style(Box::new(style))
    }
}

/// An example of a style (pyrofork `TextCompositionStyleExample`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextCompositionStyleExample {
    /// The text before.
    pub source_text: FormattedText,
    /// The text in the style.
    pub result_text: FormattedText,
}

impl TextCompositionStyleExample {
    /// pyrofork `TextCompositionStyleExample._parse`.
    pub fn from_raw(example: &enums::AiComposeToneExample) -> Self {
        let enums::AiComposeToneExample::AiComposeToneExample(e) = example;
        TextCompositionStyleExample {
            source_text: FormattedText::from_raw(&e.from),
            result_text: FormattedText::from_raw(&e.to),
        }
    }
}

/// A text fixed by AI (pyrofork `FixedText`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FixedText {
    /// The fixed text.
    pub text: FormattedText,
    /// The changes, marked with entities.
    pub diff_text: Option<FormattedText>,
}

impl FixedText {
    /// pyrofork `FixedText._parse`.
    pub fn from_raw(composed: &types::messages::ComposedMessageWithAI) -> Self {
        FixedText {
            text: FormattedText::from_raw(&composed.result_text),
            diff_text: composed.diff_text.as_ref().map(FormattedText::from_raw),
        }
    }
}
