//! answer_web_app_query, answer_guest_query, answer_chat_join_request_query
//! and request_callback_answer, compared byte for byte with every request
//! pyrofork makes and with what it gives
//! (tests/vectors/gen_bot_query_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{
    ChatJoinResultType, InlineQueryResult, InlineQueryResultArticle, InputTextMessageContent,
};
use pyrorust::{ClientError, REQUEST_CALLBACK_ANSWER_TIMEOUT};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_001_234_567_890;

const REQUESTS: [u32; 4] = [
    functions::messages::SendWebViewResultMessage::CONSTRUCTOR_ID,
    functions::messages::SetBotGuestChatResult::CONSTRUCTOR_ID,
    functions::bots::SetJoinChatResults::CONSTRUCTOR_ID,
    functions::messages::GetBotCallbackAnswer::CONSTRUCTOR_ID,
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
    c.title = "Group".into();
    enums::Chat::Channel(c)
}

fn join(r: Result<bool, ClientError>) -> Value {
    match r {
        Ok(v) => json!({"value": v}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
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
    let dir = WorkDir::new("bot-queries-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[], &[channel(1_234_567_890, 99)])
        .unwrap();
    let article: InlineQueryResult = InlineQueryResultArticle {
        id: Some("7".into()),
        title: "Title".into(),
        input_message_content: Some(InputTextMessageContent::new("**hi**").into()),
        description: Some("d".into()),
        ..InlineQueryResultArticle::default()
    }
    .into();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_bot_queries.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 14);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let callback = |id: i32, data: Vec<u8>| {
            let client = client.clone();
            async move {
                let answer = client
                    .request_callback_answer(
                        SUPERGROUP,
                        id,
                        data,
                        None,
                        REQUEST_CALLBACK_ANSWER_TIMEOUT,
                    )
                    .await
                    .unwrap();
                json!({"answer": hex::encode(answer.to_bytes())})
            }
        };
        let got = match name {
            "web app" | "web app 64" => {
                let query = if name == "web app" { "q-1" } else { "q-2" };
                let sent = client.answer_web_app_query(query, &article).await.unwrap();
                json!({"inline_message_id": sent.inline_message_id})
            }
            "guest" | "guest string id" => {
                let query = if name == "guest" { 123_456_789 } else { -42 };
                let id = client.answer_guest_query(query, &article).await.unwrap();
                json!({ "inline_message_id": id })
            }
            "approve" => join(
                client
                    .answer_chat_join_request_query(5, ChatJoinResultType::Approved, None)
                    .await,
            ),
            "decline" => join(
                client
                    .answer_chat_join_request_query(6, ChatJoinResultType::Declined, None)
                    .await,
            ),
            "queue" => join(
                client
                    .answer_chat_join_request_query(7, ChatJoinResultType::Queued, None)
                    .await,
            ),
            "web app join" => join(
                client
                    .answer_chat_join_request_query(
                        8,
                        ChatJoinResultType::WebApp,
                        Some("https://w.org"),
                    )
                    .await,
            ),
            "web app without url" => join(
                client
                    .answer_chat_join_request_query(8, ChatJoinResultType::WebApp, None)
                    .await,
            ),
            "web app empty url" => join(
                client
                    .answer_chat_join_request_query(8, ChatJoinResultType::WebApp, Some(""))
                    .await,
            ),
            "approve with url" => join(
                client
                    .answer_chat_join_request_query(
                        8,
                        ChatJoinResultType::Approved,
                        Some("https://w.org"),
                    )
                    .await,
            ),
            "decline with empty url" => join(
                client
                    .answer_chat_join_request_query(8, ChatJoinResultType::Declined, Some(""))
                    .await,
            ),
            "callback" => callback(15, b"data".to_vec()).await,
            "callback bytes" => callback(16, vec![0, 0xff]).await,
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

/// An empty password is none (pyrofork fails to write the request).
#[tokio::test]
async fn an_empty_password_is_none() {
    let serve = responder(|r: &ReceivedRequest| {
        if r.constructor_id() != functions::messages::GetBotCallbackAnswer::CONSTRUCTOR_ID {
            return None;
        }
        let q = functions::messages::GetBotCallbackAnswer::from_bytes(&r.body).unwrap();
        assert!(q.password.is_none());
        let answer: enums::messages::BotCallbackAnswer =
            pyrorust_tl::types::messages::BotCallbackAnswer {
                alert: false,
                has_url: false,
                native_ui: false,
                message: None,
                url: None,
                cache_time: 0,
            }
            .into();
        Some(vec![Reply::Result(answer.to_bytes())])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("bot-queries-password");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[], &[channel(1_234_567_890, 99)])
        .unwrap();
    client
        .request_callback_answer(
            SUPERGROUP,
            1,
            "d",
            Some(""),
            REQUEST_CALLBACK_ANSWER_TIMEOUT,
        )
        .await
        .unwrap();
    assert!(!server
        .requests()
        .iter()
        .any(|r| r.constructor_id() == functions::account::GetPassword::CONSTRUCTOR_ID));
}
