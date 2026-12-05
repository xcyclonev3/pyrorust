//! translate_message_text, transcribe_audio, summarize_message and
//! listen_to_audio, compared byte for byte with every request pyrofork makes
//! and with what it gives or raises (tests/vectors/gen_translation_vectors.py).
//! The fake server gives pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::parser::ParseMode;
use pyrorust::types::{MessageEntity, MessageEntityType, TranslatedText};
use pyrorust::{ClientError, PeerRef, TranslateTextOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_000_000_000_400;
const REQUESTS: [u32; 4] = [
    functions::messages::TranslateText::CONSTRUCTOR_ID,
    functions::messages::TranscribeAudio::CONSTRUCTOR_ID,
    functions::messages::SummarizeText::CONSTRUCTOR_ID,
    functions::messages::ReportMusicListen::CONSTRUCTOR_ID,
];

fn channel(id: i64, access_hash: i64) -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = id;
    c.access_hash = Some(access_hash);
    c.megagroup = true;
    c.title = "Super".into();
    enums::Chat::Channel(c)
}

/// pyrofork's enum names (`TEXT_MENTION`) of pyrorust's (`TextMention`).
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

fn entities(es: &Option<Vec<MessageEntity>>) -> Value {
    json!(es.as_ref().map(|es| es
        .iter()
        .map(|e| json!([upper_snake(&format!("{:?}", e.kind)), e.offset, e.length]))
        .collect::<Vec<_>>()))
}

fn translations(r: Result<Vec<TranslatedText>, ClientError>) -> Value {
    match r {
        Ok(t) => json!({"translations": t
            .iter()
            .map(|t| json!([t.text, entities(&t.entities)]))
            .collect::<Vec<_>>()}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

fn value(r: Result<bool, ClientError>) -> Value {
    match r {
        Ok(v) => json!({"value": v}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

fn text(t: &str) -> TranslateTextOptions {
    TranslateTextOptions {
        text: Some(t.into()),
        ..TranslateTextOptions::default()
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
    let dir = WorkDir::new("translations-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(8, "Bob", None, false)], &[channel(400, 4)])
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_translations.json")).unwrap();
    let audio = vectors["audio_file_id"].as_str().unwrap();
    let voice = vectors["voice_file_id"].as_str().unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let got = match name {
            "translate text" => translations(
                client
                    .translate_message_text("es", text("**hello** world"))
                    .await,
            ),
            "translate text every option" => translations(
                client
                    .translate_message_text(
                        "de",
                        TranslateTextOptions {
                            parse_mode: Some(ParseMode::Html),
                            tone: Some("formal".into()),
                            ..text("<b>a</b> **b**")
                        },
                    )
                    .await,
            ),
            "translate text entities" => translations(
                client
                    .translate_message_text(
                        "fr",
                        TranslateTextOptions {
                            entities: Some(vec![MessageEntity::new(MessageEntityType::Bold, 0, 2)]),
                            tone: Some("neutral".into()),
                            ..text("ab")
                        },
                    )
                    .await,
            ),
            "translate text empty entities" => translations(
                client
                    .translate_message_text(
                        "fr",
                        TranslateTextOptions {
                            entities: Some(vec![]),
                            tone: Some(String::new()),
                            ..text("**ab**")
                        },
                    )
                    .await,
            ),
            "translate messages" => translations(
                client
                    .translate_message_text(
                        "es",
                        TranslateTextOptions {
                            chat_id: Some(PeerRef::from(SUPERGROUP)),
                            message_ids: Some(vec![4, 5]),
                            tone: Some("casual".into()),
                            ..TranslateTextOptions::default()
                        },
                    )
                    .await,
            ),
            "translate message" => translations(
                client
                    .translate_message_text(
                        "es",
                        TranslateTextOptions {
                            chat_id: Some(PeerRef::from(8)),
                            message_ids: Some(vec![4]),
                            ..TranslateTextOptions::default()
                        },
                    )
                    .await,
            ),
            "translate nothing" => translations(
                client
                    .translate_message_text(
                        "es",
                        TranslateTextOptions {
                            chat_id: Some(PeerRef::from(8)),
                            ..TranslateTextOptions::default()
                        },
                    )
                    .await,
            ),
            "translate none" => translations(client.translate_message_text("es", text("x")).await),
            "transcribe" | "transcribe done" => {
                let t = if name == "transcribe" {
                    client.transcribe_audio(8, 40).await
                } else {
                    client.transcribe_audio(SUPERGROUP, 41).await
                }
                .unwrap();
                json!({"transcription": [
                    t.transcription_id, t.text, t.pending, t.trial_remains_num,
                    t.trial_remains_until_date,
                ]})
            }
            "summarize" | "summarize every option" | "summarize neutral" => {
                let t = match name {
                    "summarize" => client.summarize_message(8, 40, None, None).await,
                    "summarize every option" => {
                        client
                            .summarize_message(SUPERGROUP, 41, Some("it"), Some("casual"))
                            .await
                    }
                    _ => {
                        client
                            .summarize_message(8, 40, Some(""), Some("neutral"))
                            .await
                    }
                }
                .unwrap();
                json!({"text": [t.text, entities(&t.entities)]})
            }
            "listen" => value(client.listen_to_audio(audio, 30).await),
            "listen short" => value(client.listen_to_audio(audio, 2).await),
            "listen minimum" => value(client.listen_to_audio(audio, 3).await),
            "listen negative" => value(client.listen_to_audio(audio, -1).await),
            "listen voice" => value(client.listen_to_audio(voice, 30).await),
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
