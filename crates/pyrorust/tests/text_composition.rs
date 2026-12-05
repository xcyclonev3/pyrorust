//! compose_text_with_ai, fix_text_with_ai, compose_rich_message_with_ai and
//! the text composition style methods, compared byte for byte with every
//! request pyrofork makes and with what it gives or raises
//! (tests/vectors/gen_text_composition_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::parser::ParseMode;
use pyrorust::types::{
    FormattedText, InputPageBlock, InputRichMessage, MessageEntity, MessageEntityType,
    TextCompositionStyle,
};
use pyrorust::{
    ClientError, ComposeRichMessageOptions, ComposeTextOptions, EditTextCompositionStyleOptions,
};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{functions, Identifiable};
use serde_json::{json, Value};

use common::{responder, started, WorkDir};

const REQUESTS: [u32; 9] = [
    functions::messages::ComposeMessageWithAI::CONSTRUCTOR_ID,
    functions::messages::ComposeRichMessageWithAI::CONSTRUCTOR_ID,
    functions::aicompose::GetTones::CONSTRUCTOR_ID,
    functions::aicompose::GetTone::CONSTRUCTOR_ID,
    functions::aicompose::SaveTone::CONSTRUCTOR_ID,
    functions::aicompose::CreateTone::CONSTRUCTOR_ID,
    functions::aicompose::UpdateTone::CONSTRUCTOR_ID,
    functions::aicompose::DeleteTone::CONSTRUCTOR_ID,
    functions::aicompose::GetToneExample::CONSTRUCTOR_ID,
];

/// pyrofork's enum names (`STRIKETHROUGH`) of pyrorust's (`Strikethrough`).
fn upper_snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

fn formatted(t: Option<&FormattedText>) -> Value {
    json!(t.map(|t| json!([
        t.text,
        t.entities.as_ref().map(|es| es
            .iter()
            .map(|e| json!([upper_snake(&format!("{:?}", e.kind)), e.offset, e.length]))
            .collect::<Vec<_>>()),
    ])))
}

fn style(s: Option<&TextCompositionStyle>) -> Value {
    json!(s.map(|s| json!([
        s.name,
        s.title,
        s.is_custom,
        s.custom_emoji_id,
        s.is_creator,
        s.install_count,
        s.prompt,
        s.creator.as_ref().map(|u| u.id),
        s.english_example.as_ref().map(|e| json!([
            formatted(Some(&e.source_text)),
            formatted(Some(&e.result_text)),
        ])),
        s.link(),
    ])))
}

fn error(e: ClientError) -> Value {
    match e {
        ClientError::InvalidArgument(_) => json!({"error": "ValueError"}),
        e => panic!("unexpected error {e:?}"),
    }
}

fn text(r: Result<FormattedText, ClientError>) -> Value {
    match r {
        Ok(t) => json!({"text": formatted(Some(&t))}),
        Err(e) => error(e),
    }
}

fn styled(r: Result<Option<TextCompositionStyle>, ClientError>) -> Value {
    match r {
        Ok(s) => json!({"style": style(s.as_ref())}),
        Err(e) => error(e),
    }
}

fn value(r: Result<bool, ClientError>) -> Value {
    match r {
        Ok(v) => json!({"value": v}),
        Err(e) => error(e),
    }
}

fn with_style(name: &str) -> ComposeTextOptions {
    ComposeTextOptions {
        style: Some(name.into()),
        ..ComposeTextOptions::default()
    }
}

fn formal() -> TextCompositionStyle {
    TextCompositionStyle {
        name: "formal".into(),
        title: "Formal".into(),
        ..TextCompositionStyle::default()
    }
}

fn custom() -> TextCompositionStyle {
    TextCompositionStyle {
        name: "abc".into(),
        title: "Abc".into(),
        is_custom: true,
        ..TextCompositionStyle::default()
    }
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if !REQUESTS.contains(&id) {
            return None;
        }
        Some(vec![match answers.lock().unwrap().pop_front() {
            Some(answer) => Reply::Result(hex::decode(answer).unwrap()),
            // A request pyrofork doesn't make fails instead of waiting.
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("text-composition-golden");
    let client = started(&server, &dir).await;
    let divider = InputRichMessage::blocks(vec![InputPageBlock::Divider]);
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_text_composition.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 28);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let rich = |r: Result<pyrorust::types::RichMessage, ClientError>| match r {
            Ok(r) => json!({"rich": r.blocks.len()}),
            Err(e) => error(e),
        };
        let got = match name {
            "compose" => text(
                client
                    .compose_text_with_ai("**hi** there", ComposeTextOptions::default())
                    .await,
            ),
            "compose every option" => text(
                client
                    .compose_text_with_ai(
                        "<b>a</b> **b**",
                        ComposeTextOptions {
                            translate_to_language_code: Some("es".into()),
                            add_emojis: true,
                            parse_mode: Some(ParseMode::Html),
                            ..with_style("pirate")
                        },
                    )
                    .await,
            ),
            "compose custom style" => text(
                client
                    .compose_text_with_ai("x", with_style("my-style"))
                    .await,
            ),
            "compose slug" => text(
                client
                    .compose_text_with_ai("x", with_style("cool_one-2"))
                    .await,
            ),
            "compose unknown style" => {
                text(client.compose_text_with_ai("x", with_style("no way")).await)
            }
            "compose style object" => text(
                client
                    .compose_text_with_ai(
                        "x",
                        ComposeTextOptions {
                            style: Some(formal().into()),
                            ..ComposeTextOptions::default()
                        },
                    )
                    .await,
            ),
            "compose empty entities" => text(
                client
                    .compose_text_with_ai(
                        "**x**",
                        ComposeTextOptions {
                            entities: Some(vec![]),
                            translate_to_language_code: Some(String::new()),
                            ..with_style("")
                        },
                    )
                    .await,
            ),
            "fix" | "fix entities" => {
                let fixed = if name == "fix" {
                    client.fix_text_with_ai("teh **cat**", None, None).await
                } else {
                    client
                        .fix_text_with_ai(
                            "ab",
                            None,
                            Some(vec![MessageEntity::new(MessageEntityType::Bold, 0, 2)]),
                        )
                        .await
                }
                .unwrap();
                json!({"fixed": [formatted(Some(&fixed.text)), formatted(fixed.diff_text.as_ref())]})
            }
            "compose rich" => rich(
                client
                    .compose_rich_message_with_ai(
                        &divider,
                        ComposeRichMessageOptions {
                            translate_to_language_code: Some("fr".into()),
                            style: Some("formal".into()),
                            custom_prompt: Some("Make it fun".into()),
                            add_emojis: true,
                        },
                    )
                    .await,
            ),
            "compose rich custom style" => rich(
                client
                    .compose_rich_message_with_ai(
                        &divider,
                        ComposeRichMessageOptions {
                            style: Some(custom().into()),
                            ..ComposeRichMessageOptions::default()
                        },
                    )
                    .await,
            ),
            "compose rich named style" => rich(
                client
                    .compose_rich_message_with_ai(
                        &divider,
                        ComposeRichMessageOptions {
                            style: Some("formal".into()),
                            ..ComposeRichMessageOptions::default()
                        },
                    )
                    .await,
            ),
            "compose rich plain" => rich(
                client
                    .compose_rich_message_with_ai(&divider, ComposeRichMessageOptions::default())
                    .await,
            ),
            "styles" | "styles not modified" => {
                let styles = client.get_text_composition_styles().await.unwrap();
                json!({"styles": styles.iter().map(|s| style(Some(s))).collect::<Vec<_>>()})
            }
            "search" => styled(client.search_text_composition_style("my-style").await),
            "search several" => styled(client.search_text_composition_style(custom()).await),
            "search not modified" => styled(client.search_text_composition_style("zz").await),
            "search no style" => styled(client.search_text_composition_style("").await),
            "add" => value(client.add_text_composition_style(custom()).await),
            "remove" => value(client.remove_text_composition_style("formal").await),
            "create" => styled(
                client
                    .create_text_composition_style("T", 66, "prompt", true)
                    .await
                    .map(Some),
            ),
            "create hidden" => styled(
                client
                    .create_text_composition_style("T", 66, "prompt", false)
                    .await
                    .map(Some),
            ),
            "edit" => styled(
                client
                    .edit_text_composition_style(
                        "my-style",
                        EditTextCompositionStyleOptions {
                            title: Some("New".into()),
                            custom_emoji_id: Some(7),
                            prompt: Some("p".into()),
                            show_creator: Some(false),
                        },
                    )
                    .await
                    .map(Some),
            ),
            "edit nothing" => styled(
                client
                    .edit_text_composition_style(
                        custom(),
                        EditTextCompositionStyleOptions::default(),
                    )
                    .await
                    .map(Some),
            ),
            "delete" => value(client.delete_text_composition_style("cool_one").await),
            "example" | "example first" => {
                let e = if name == "example" {
                    client.get_text_composition_style_example("formal", 2).await
                } else {
                    client.get_text_composition_style_example(custom(), 0).await
                }
                .unwrap();
                json!({"example": [formatted(Some(&e.source_text)), formatted(Some(&e.result_text))]})
            }
            other => panic!("unknown case {other}"),
        };
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(got, want, "{name}");
        let requests: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| hex::encode(&r.body))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap().to_string())
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}
