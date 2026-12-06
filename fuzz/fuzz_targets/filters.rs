//! The command and regex filters on any text: a command is parsed or not, and a pattern compiles or
//! is refused, without a panic.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pyrorust::filters::{compile_regex, find_matches, parse_command, CommandOptions};

fuzz_target!(|input: (&str, &str)| {
    let (text, pattern) = input;
    for options in [
        CommandOptions::default(),
        CommandOptions {
            prefixes: vec![],
            case_sensitive: true,
            username: Some("MyBot".into()),
        },
    ] {
        if let Some(command) = parse_command(text, &["start", "st.rt", "help?"], &options) {
            assert!(!command.name.is_empty());
        }
    }
    // Patterns come from the code, not from users, but none should panic.
    if let Ok(re) = compile_regex(pattern) {
        let _ = find_matches(&re, text);
    }
});
