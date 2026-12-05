//! A raw message from Telegram, parsed as a handler gets it and written as
//! HTML and Markdown.

#![no_main]

use std::collections::HashMap;

use libfuzzer_sys::fuzz_target;
use pyrorust::types::Message;
use pyrorust_tl::{enums, Deserializable};

fuzz_target!(|data: &[u8]| {
    if let Ok(raw) = enums::Message::from_bytes(data) {
        let message = Message::from_raw(&raw, &HashMap::new(), &HashMap::new());
        let _ = message.html();
        let _ = message.markdown();
    }
});
