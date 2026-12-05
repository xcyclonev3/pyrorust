//! pyrofork's emoji constants (D176): every name and emoji, in pyrofork's
//! order, against the digest of pyrogram/emoji.py (tools/gen_emoji.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust::emoji;
use serde_json::Value;

#[test]
fn emoji_match_pyrofork() {
    let want: Value = serde_json::from_str(include_str!("vectors/pyrofork_emoji.json")).unwrap();
    assert_eq!(emoji::ALL.len() as u64, want["count"].as_u64().unwrap());
    let text: String = emoji::ALL
        .iter()
        .map(|(name, value)| format!("{name}={value}\n"))
        .collect();
    assert_eq!(
        hex::encode(pyrorust_crypto::sha256(&[text.as_bytes()])),
        want["sha256"].as_str().unwrap()
    );
    assert_eq!(emoji::GRINNING_FACE, "😀");
    assert_eq!(
        (emoji::ALL[0].0, emoji::ALL[0].1),
        (
            want["first"][0].as_str().unwrap(),
            want["first"][1].as_str().unwrap()
        )
    );
    let last = emoji::ALL.last().unwrap();
    assert_eq!(
        (last.0, last.1),
        (
            want["last"][0].as_str().unwrap(),
            want["last"][1].as_str().unwrap()
        )
    );
}
