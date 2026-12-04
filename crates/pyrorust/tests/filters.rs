//! Port of pyrofork tests/filters/test_command.py, plus filter combinators.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust::filters::{self, parse_command, Command, CommandOptions};
use pyrorust::types::Message;

fn opts() -> CommandOptions {
    CommandOptions {
        username: Some("username".into()),
        ..CommandOptions::default()
    }
}

fn cmd(text: &str, commands: &[&str], options: &CommandOptions) -> Option<Vec<String>> {
    parse_command(text, commands, options)
        .map(|Command { name, args }| std::iter::once(name).chain(args).collect())
}

#[test]
fn single_and_multiple() {
    assert!(cmd("/start", &["start"], &opts()).is_some());
    let o = opts();
    assert!(cmd("/start", &["start", "help"], &o).is_some());
    assert!(cmd("/help", &["start", "help"], &o).is_some());
    assert!(cmd("/settings", &["start", "help"], &o).is_none());
}

#[test]
fn prefixes() {
    let o = CommandOptions {
        prefixes: vec![".".into(), "!".into(), "#".into()],
        ..opts()
    };
    for t in [".start", "!start", "#start"] {
        assert!(cmd(t, &["start"], &o).is_some(), "{t}");
    }
    assert!(cmd("/start", &["start"], &o).is_none());
}

#[test]
fn case_sensitivity() {
    let sensitive = CommandOptions {
        case_sensitive: true,
        ..opts()
    };
    assert!(cmd("/start", &["start"], &sensitive).is_some());
    assert!(cmd("/StArT", &["start"], &sensitive).is_none());
    assert!(cmd("/StArT", &["start"], &opts()).is_some());
}

#[test]
fn with_mention() {
    assert!(cmd("/start@username", &["start"], &opts()).is_some());
    assert!(cmd("/start@UserName", &["start"], &opts()).is_some());
    assert!(cmd("/start@another", &["start"], &opts()).is_none());
}

#[test]
fn with_args() {
    let o = opts();
    assert_eq!(cmd("/start", &["start"], &o).unwrap(), ["start"]);
    assert_eq!(cmd("/StArT", &["start"], &o).unwrap(), ["start"]);
    assert_eq!(cmd("/start@username", &["start"], &o).unwrap(), ["start"]);
    assert_eq!(
        cmd("/start a b c", &["start"], &o).unwrap(),
        ["start", "a", "b", "c"]
    );
    assert_eq!(
        cmd("/start@username a b c", &["start"], &o).unwrap(),
        ["start", "a", "b", "c"]
    );
    assert_eq!(
        cmd("/start 'a b' c", &["start"], &o).unwrap(),
        ["start", "a b", "c"]
    );
    assert_eq!(
        cmd("/start     a     b     \"c     d\"", &["start"], &o).unwrap(),
        ["start", "a", "b", "c     d"]
    );
}

fn message(text: Option<&str>, caption: Option<&str>) -> Message {
    Message {
        id: 1,
        chat: None,
        from_user: None,
        sender_chat: None,
        date: 0,
        edit_date: None,
        text: text.map(str::to_string),
        caption: caption.map(str::to_string),
        entities: vec![],
        outgoing: false,
        mentioned: false,
        silent: false,
        reply_to_message_id: None,
        media: None,
        service: false,
        empty: false,
    }
}

#[test]
fn captions_and_no_text() {
    let f = filters::command(&["start"], opts());
    assert!(f.check(&message(None, Some("/start"))));
    assert!(!f.check(&message(None, None)));
}

#[test]
fn combinators() {
    let m = message(Some("/start"), None);
    assert!((filters::text() & filters::incoming()).check(&m));
    assert!(!(filters::text() & filters::outgoing()).check(&m));
    assert!((filters::outgoing() | filters::text()).check(&m));
    assert!((!filters::media()).check(&m));
}
