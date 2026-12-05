//! Session strings: refused, or read and exported stably.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pyrorust_storage::{export_session_string, parse_session_string};

fuzz_target!(|text: &str| {
    if let Ok(data) = parse_session_string(text) {
        if let Ok(again) = export_session_string(&data) {
            assert_eq!(parse_session_string(&again).expect("again"), data);
        }
    }
});
