//! Text a user writes, parsed as HTML and Markdown, and the result written
//! back in both.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pyrorust::parser::{self, ParseMode};

fuzz_target!(|text: &str| {
    for mode in [ParseMode::Html, ParseMode::Markdown, ParseMode::Default] {
        if let Ok(parsed) = parser::parse(text, mode) {
            let html = parser::unparse(&parsed.text, &parsed.entities, true);
            let markdown = parser::unparse(&parsed.text, &parsed.entities, false);
            let _ = parser::parse(&html, ParseMode::Html);
            let _ = parser::parse(&markdown, ParseMode::Markdown);
        }
    }
});
