//! The `command` and `regex` filters against pyrofork's: cases drawn from a comparison of both on
//! random commands, prefixes, usernames, patterns and texts (vectors/pyrofork_*_filter.json, from
//! pyrofork and Python 3.12's `re`).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust::filters::{self, parse_command, CommandOptions};
use serde_json::Value;

fn cases(json: &str) -> Vec<Value> {
    let v: Value = serde_json::from_str(json).unwrap();
    v["cases"].as_array().unwrap().clone()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

/// pyrofork's `message.command` with `client.me.username` set to the case's username.
#[test]
fn commands_match_pyrofork() {
    let cases = cases(include_str!("vectors/pyrofork_command_filter.json"));
    assert_eq!(cases.len(), 700);
    for case in cases {
        let commands = strings(&case["commands"]);
        let names: Vec<&str> = commands.iter().map(String::as_str).collect();
        let options = CommandOptions {
            prefixes: if case["prefixes"].is_null() {
                vec![]
            } else {
                strings(&case["prefixes"])
            },
            case_sensitive: case["case_sensitive"].as_bool().unwrap(),
            username: case["username"].as_str().map(str::to_string),
        };
        let text = case["text"].as_str().unwrap();
        let got = parse_command(text, &names, &options)
            .map(|c| std::iter::once(c.name).chain(c.args).collect::<Vec<_>>());
        let expected = (!case["command"].is_null()).then(|| strings(&case["command"]));
        assert_eq!(got, expected, "{case}");
    }
}

/// Python's `re.compile` and `re.search`: refused patterns, whether a text matches, and where the
/// first match is (in characters).
#[test]
fn regexes_match_python() {
    let cases = cases(include_str!("vectors/pyrofork_regex_filter.json"));
    assert_eq!(cases.len(), 1490);
    for case in cases {
        let pattern = case["pattern"].as_str().unwrap();
        let text = case["text"].as_str().unwrap();
        let compiled = filters::compile_regex(pattern);
        if case["error"].as_bool() == Some(true) {
            assert!(compiled.is_err(), "{case}");
            continue;
        }
        let re = compiled.unwrap_or_else(|e| panic!("{case}: {e}"));
        let first = re.find(text).unwrap();
        assert_eq!(first.is_some(), case["match"].as_bool().unwrap(), "{case}");
        if let Some(span) = case.get("first").filter(|f| !f.is_null()) {
            let m = first.unwrap();
            let chars = |b: usize| text[..b].chars().count() as u64;
            let expected: Vec<u64> = span
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_u64().unwrap())
                .collect();
            assert_eq!([chars(m.start()), chars(m.end())], expected[..], "{case}");
        }
    }
}
