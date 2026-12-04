//! Text formatting: HTML and Markdown to entities and back (port of pyrogram/parser).

#[allow(clippy::all)]
mod entities;
pub mod html;
pub mod markdown;
pub mod utils;

use crate::types::MessageEntity;

/// A parsed text: the plain text and its entities (offsets in UTF-16 units).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedText {
    /// The text without markup.
    pub text: String,
    /// Entities sorted by offset (empty when there are none).
    pub entities: Vec<MessageEntity>,
}

/// Invalid markup that pyrofork rejects with `ValueError`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ParseError {
    /// A formatted date with an invalid format.
    #[error("{0}")]
    InvalidDateFormat(String),
    /// A Markdown formatted date with an invalid Unix time.
    #[error("Invalid Unix time specified: {0}")]
    InvalidUnixTime(String),
}

/// How a text is parsed (pyrofork `enums.ParseMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ParseMode {
    /// Markdown and HTML together.
    #[default]
    Default,
    /// Markdown only (HTML is escaped first).
    Markdown,
    /// HTML only.
    Html,
    /// No parsing.
    Disabled,
}

/// pyrofork `Parser.parse`: strips the text, then parses it in `mode`.
pub fn parse(text: &str, mode: ParseMode) -> Result<ParsedText, ParseError> {
    let text = text.trim_matches(utils::py_isspace);
    match mode {
        ParseMode::Default => markdown::parse(text, false),
        ParseMode::Markdown => markdown::parse(text, true),
        ParseMode::Html => html::parse(text),
        ParseMode::Disabled => Ok(ParsedText {
            text: text.to_string(),
            entities: Vec::new(),
        }),
    }
}

/// pyrofork `Parser.unparse`.
pub fn unparse(text: &str, entities: &[MessageEntity], is_html: bool) -> String {
    if is_html {
        html::unparse(text, entities)
    } else {
        markdown::unparse(text, entities)
    }
}
