//! send_chat_action, every ChatAction included, compared byte for byte with
//! every request pyrofork makes and with what it gives or raises
//! (tests/vectors/gen_chat_action_vectors.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::ChatAction;
use pyrorust::{ClientError, SendChatActionOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{raw_user, responder, started, updates, WorkDir};

const INTERACTION: &str = r#"{"v":1,"a":[{"t":0,"i":3}]}"#;
const WRAP: u32 =
    functions::InvokeWithBusinessConnection::<functions::help::GetConfig>::CONSTRUCTOR_ID;
const READ: u32 = functions::account::GetBotBusinessConnection::CONSTRUCTOR_ID;
const REQUESTS: [u32; 2] = [functions::messages::SetTyping::CONSTRUCTOR_ID, WRAP];

fn action(name: &str) -> ChatAction {
    match name {
        "TYPING" => ChatAction::Typing,
        "UPLOAD_PHOTO" => ChatAction::UploadPhoto,
        "RECORD_VIDEO" => ChatAction::RecordVideo,
        "UPLOAD_VIDEO" => ChatAction::UploadVideo,
        "RECORD_AUDIO" => ChatAction::RecordAudio,
        "UPLOAD_AUDIO" => ChatAction::UploadAudio,
        "UPLOAD_DOCUMENT" => ChatAction::UploadDocument,
        "FIND_LOCATION" => ChatAction::FindLocation,
        "RECORD_VIDEO_NOTE" => ChatAction::RecordVideoNote,
        "UPLOAD_VIDEO_NOTE" => ChatAction::UploadVideoNote,
        "PLAYING" => ChatAction::Playing,
        "CHOOSE_CONTACT" => ChatAction::ChooseContact,
        "SPEAKING" => ChatAction::Speaking,
        "IMPORT_HISTORY" => ChatAction::ImportHistory,
        "CHOOSE_STICKER" => ChatAction::ChooseSticker,
        "CANCEL" => ChatAction::Cancel,
        other => panic!("unknown action {other}"),
    }
}

fn call(name: &str) -> (ChatAction, SendChatActionOptions) {
    let o = SendChatActionOptions::default();
    let emoji = Some("🎉".to_string());
    match name {
        "watch emoji" => (
            ChatAction::WatchEmojiAnimation,
            SendChatActionOptions { emoji, ..o },
        ),
        "watch emoji without emoji" => (ChatAction::WatchEmojiAnimation, o),
        "trigger emoji" => (
            ChatAction::TriggerEmojiAnimation,
            SendChatActionOptions {
                emoji,
                emoji_message_id: Some(40),
                emoji_message_interaction: Some(INTERACTION.into()),
                ..o
            },
        ),
        "trigger emoji without emoji" => (
            ChatAction::TriggerEmojiAnimation,
            SendChatActionOptions {
                emoji_message_id: Some(40),
                ..o
            },
        ),
        "trigger emoji without message" => (
            ChatAction::TriggerEmojiAnimation,
            SendChatActionOptions { emoji, ..o },
        ),
        "in a thread" => (
            ChatAction::Typing,
            SendChatActionOptions {
                message_thread_id: Some(3),
                ..o
            },
        ),
        "business" => (
            ChatAction::UploadPhoto,
            SendChatActionOptions {
                business_connection_id: Some("bc1".into()),
                ..o
            },
        ),
        "empty business" => (
            ChatAction::Cancel,
            SendChatActionOptions {
                business_connection_id: Some(String::new()),
                ..o
            },
        ),
        _ => (action(name.strip_prefix("action ").unwrap()), o),
    }
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if id == READ {
            // The business connection's data center (D60's routing, which
            // pyrofork doesn't do): the client's own.
            let connection = types::BotBusinessConnection {
                disabled: false,
                connection_id: "bc1".into(),
                user_id: 4242,
                dc_id: 2,
                date: common::DATE,
                rights: None,
            };
            let update: enums::Update = types::UpdateBotBusinessConnect {
                connection: connection.into(),
                qts: 1,
            }
            .into();
            let owner = raw_user(4242, "Owner", None, false);
            return Some(vec![Reply::Result(
                updates(vec![update], vec![owner]).to_bytes(),
            )]);
        }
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
    let dir = WorkDir::new("chat-action-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(8, "Bob", None, false)], &[])
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_chat_action.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 24);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let (action, options) = call(name);
        let got = match client.send_chat_action(8, action, options).await {
            Ok(value) => json!({"value": value}),
            Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
            Err(e) => panic!("{name}: unexpected error {e:?}"),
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

/// pyrofork's TriggerEmojiAnimation without an interaction calls a method
/// it doesn't have (`_get_raw_stickers`): D103 asks for the interaction.
#[tokio::test]
async fn trigger_emoji_animation_needs_its_interaction() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("chat-action-interaction");
    let client = started(&server, &dir).await;
    let options = SendChatActionOptions {
        emoji: Some("🎉".into()),
        emoji_message_id: Some(40),
        ..SendChatActionOptions::default()
    };
    let before = server.requests().len();
    let r = client
        .send_chat_action(8, ChatAction::TriggerEmojiAnimation, options)
        .await;
    assert!(matches!(r, Err(ClientError::InvalidArgument(_))), "{r:?}");
    assert_eq!(server.requests().len(), before);
}
