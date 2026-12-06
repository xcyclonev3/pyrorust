//! pyrofork's keyboard helpers and pagination, compared with their
//! outputs.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust::helpers::{
    array_chunk, bki, btn, force_reply, ikb, kb, kbtn, ntb, ButtonSpec, ButtonType,
};
use pyrorust::nav::Pagination;
use pyrorust::types::{
    InlineButtonAction, InlineKeyboardButton, InlineKeyboardMarkup, ReplyKeyboardMarkup,
    ReplyMarkup,
};
use serde_json::{json, Value};

fn vectors() -> Value {
    serde_json::from_str(include_str!("vectors/pyrofork_helpers.json")).unwrap()
}

/// pyrofork's `[text, argument, value]` of a button.
fn described(b: &InlineKeyboardButton) -> Value {
    let (kind, value) = match &b.action {
        InlineButtonAction::Callback { data, .. } => (
            "callback_data",
            Some(String::from_utf8(data.clone()).unwrap()),
        ),
        InlineButtonAction::Url(u) => ("url", Some(u.clone())),
        InlineButtonAction::SwitchInlineQuery(q) => ("switch_inline_query", Some(q.clone())),
        InlineButtonAction::SwitchInlineQueryCurrentChat(q) => {
            ("switch_inline_query_current_chat", Some(q.clone()))
        }
        InlineButtonAction::Game => ("callback_game", None),
        InlineButtonAction::UserProfile(id) => ("user_id", Some(id.to_string())),
        InlineButtonAction::WebApp(u) => ("web_app", Some(u.clone())),
        InlineButtonAction::LoginUrl(l) => ("login_url", Some(l.url.clone())),
        InlineButtonAction::CopyText(t) => ("copy_text", Some(t.clone())),
        other => panic!("unexpected {other:?}"),
    };
    json!([b.text, kind, value])
}

fn type_name(kind: ButtonType) -> &'static str {
    match kind {
        ButtonType::CallbackData => "callback_data",
        ButtonType::Url => "url",
        ButtonType::SwitchInlineQuery => "switch_inline_query",
        ButtonType::SwitchInlineQueryCurrentChat => "switch_inline_query_current_chat",
        ButtonType::CallbackGame => "callback_game",
        ButtonType::UserId => "user_id",
        ButtonType::WebApp => "web_app",
        ButtonType::LoginUrl => "login_url",
        ButtonType::CopyText => "copy_text",
    }
}

#[test]
fn keyboard_helpers_match_pyrofork() {
    let v = vectors();
    let rows: Vec<Vec<ButtonSpec>> = vec![
        vec![
            "a".into(),
            ("b", "bd").into(),
            ("u", "https://u.example", ButtonType::Url).into(),
        ],
        vec![
            ("s", "q", ButtonType::SwitchInlineQuery).into(),
            ("c", "cq", ButtonType::SwitchInlineQueryCurrentChat).into(),
        ],
        vec![
            ("w", "https://w.example", ButtonType::WebApp).into(),
            ("p", "8", ButtonType::UserId).into(),
            ("x", "cp", ButtonType::CopyText).into(),
            ("g", "", ButtonType::CallbackGame).into(),
        ],
        vec![],
    ];
    let markup = ikb(rows);
    let got: Vec<Vec<Value>> = markup
        .inline_keyboard
        .iter()
        .map(|row| row.iter().map(described).collect())
        .collect();
    assert_eq!(json!(got), v["ikb"]);

    let b = InlineKeyboardButton::new;
    let callback = |data: &str| InlineButtonAction::Callback {
        data: data.as_bytes().to_vec(),
        requires_password: false,
    };
    let keyboard = InlineKeyboardMarkup {
        inline_keyboard: vec![
            vec![
                b("a", callback("ad")),
                b("b", callback("bytes")),
                b("u", InlineButtonAction::Url("https://u.example".into())),
            ],
            vec![
                b("s", InlineButtonAction::SwitchInlineQuery("q".into())),
                b(
                    "c",
                    InlineButtonAction::SwitchInlineQueryCurrentChat("cq".into()),
                ),
                b("g", InlineButtonAction::Game),
            ],
            vec![
                b("w", InlineButtonAction::WebApp("https://w.example".into())),
                b("e", InlineButtonAction::Url(String::new())),
                b("n", callback("")),
            ],
        ],
        ..InlineKeyboardMarkup::default()
    };
    let got: Vec<Vec<Value>> = bki(&keyboard)
        .iter()
        .map(|row| {
            row.iter()
                .map(|s| json!([s.text, s.value, type_name(s.kind)]))
                .collect()
        })
        .collect();
    assert_eq!(json!(got), v["bki"]);
    // ntb of a button btn makes gives it back.
    let again = btn("u", "https://u.example", ButtonType::Url);
    assert_eq!(
        ntb(&again),
        ("u", "https://u.example", ButtonType::Url).into()
    );

    let ReplyMarkup::ReplyKeyboard(reply) = kb(
        [vec!["a", "b"], vec!["c"]],
        ReplyKeyboardMarkup {
            resize_keyboard: true,
            ..ReplyKeyboardMarkup::default()
        },
    ) else {
        panic!("not a reply keyboard")
    };
    let texts: Vec<Vec<&str>> = reply
        .keyboard
        .iter()
        .map(|row| row.iter().map(|b| b.text.as_str()).collect())
        .collect();
    assert_eq!(
        json!({"keyboard": texts, "resize_keyboard": reply.resize_keyboard}),
        v["kb"]
    );
    assert_eq!(kbtn("a"), reply.keyboard[0][0]);

    let selective = |m: ReplyMarkup| match m {
        ReplyMarkup::ForceReply { selective, .. } => selective,
        other => panic!("not a forced reply: {other:?}"),
    };
    assert_eq!(
        json!([selective(force_reply(true)), selective(force_reply(false))]),
        v["force_reply"]
    );

    for case in v["array_chunk"].as_array().unwrap() {
        let n = case[0].as_u64().unwrap();
        let size = case[1].as_u64().unwrap() as usize;
        let input: Vec<u64> = (0..n).collect();
        assert_eq!(json!(array_chunk(&input, size)), case[2], "{case}");
    }
    assert!(array_chunk(&[1, 2], 0).is_empty());
}

#[test]
fn pages_match_pyrofork() {
    let v = vectors();
    let pages = v["pages"].as_array().unwrap();
    assert_eq!(pages.len(), 1056);
    for case in pages {
        let n = case[0].as_u64().unwrap();
        let objects: Vec<u64> = (1..=n).collect();
        let pagination = if case[1].as_bool().unwrap() {
            Pagination::new(objects)
                .page_data(|x| format!("p{x}"))
                .item_data(|i, _| format!("i{i}"))
                .item_title(|i, pg| format!("{i}@{pg}"))
        } else {
            Pagination::new(objects)
        };
        let rows = pagination
            .create(
                case[2].as_i64().unwrap(),
                case[3].as_u64().unwrap() as usize,
                case[4].as_u64().unwrap() as usize,
            )
            .unwrap();
        let got: Vec<Vec<Value>> = rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|b| {
                        assert_eq!(b.kind, ButtonType::CallbackData);
                        json!([b.text, b.value])
                    })
                    .collect()
            })
            .collect();
        assert_eq!(json!(got), case[5], "{case}");
    }
    assert!(Pagination::new(vec![1]).create(1, 0, 1).is_err());
    assert!(Pagination::new(vec![1]).create(1, 1, 0).is_err());
}

#[test]
fn pagination_with_huge_sizes_is_one_page() {
    let rows = Pagination::new(vec![1, 2, 3])
        .create(i64::MAX, usize::MAX, 2)
        .unwrap();
    assert_eq!(rows.len(), 0);
    let rows = Pagination::new(vec![1, 2, 3])
        .create(1, usize::MAX, 2)
        .unwrap();
    assert_eq!(rows.len(), 2);
}
