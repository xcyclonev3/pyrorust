//! get_inline_bot_results and send_inline_bot_result, compared byte for byte
//! with every request pyrofork makes and with what it gives
//! (tests/vectors/gen_inline_bot_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::parser::ParseMode;
use pyrorust::types::Message;
use pyrorust::{ClientError, PeerRef, SendInlineBotResultOptions};
use pyrorust_errors::RpcErrorKind;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_001_234_567_890;

const REQUESTS: [u32; 2] = [
    functions::messages::GetInlineBotResults::CONSTRUCTOR_ID,
    functions::messages::SendInlineBotResult::CONSTRUCTOR_ID,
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

/// The generator's random_id of 0; pyrofork's inputPeerUser in the bot's
/// InputUser (D47, same fields, other constructor id).
fn normalise(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    if body[..4] == functions::messages::SendInlineBotResult::CONSTRUCTOR_ID.to_le_bytes() {
        let mut q = functions::messages::SendInlineBotResult::from_bytes(body).unwrap();
        q.random_id = 0;
        return q.to_bytes();
    }
    let mut out = body.to_vec();
    // Constructor and flags, then the bot.
    if body[8..12] == INPUT_PEER_USER {
        out[8..12].copy_from_slice(&INPUT_USER);
    }
    out
}

fn message(m: Option<Message>) -> Value {
    json!({"message": m.map(|m| json!([
        m.id,
        m.chat.as_ref().map(|c| c.id),
        m.text,
        m.scheduled,
        m.via_bot.as_ref().map(|u| u.id),
    ]))})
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
    let dir = WorkDir::new("inline-bot-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[raw_user(7, "Gif", Some("gif"), true)],
            &[channel(1_234_567_890, 99)],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_inline_bot.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 8);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let results = |r: Result<enums::messages::BotResults, ClientError>| json!({"answer": hex::encode(r.unwrap().to_bytes())});
        let send = |query_id: i64, result_id: &'static str, options: SendInlineBotResultOptions| {
            let client = client.clone();
            async move {
                message(
                    client
                        .send_inline_bot_result(SUPERGROUP, query_id, result_id, options)
                        .await
                        .unwrap(),
                )
            }
        };
        let got = match name {
            "results" => results(
                client
                    .get_inline_bot_results(7, "cats", "", None, None)
                    .await,
            ),
            "results here" => results(
                client
                    .get_inline_bot_results(7, "q", "10", Some(1.5), Some(-2.25))
                    .await,
            ),
            "results latitude only" => results(
                client
                    .get_inline_bot_results(7, "", "", Some(1.5), None)
                    .await,
            ),
            "send" => send(987_654_321, "r1", SendInlineBotResultOptions::default()).await,
            "send reply" => {
                send(
                    1,
                    "r2",
                    SendInlineBotResultOptions {
                        disable_notification: true,
                        reply_to_message_id: Some(5),
                        quote_text: Some("q x".into()),
                        parse_mode: Some(ParseMode::Markdown),
                        quote_offset: Some(2),
                        ..SendInlineBotResultOptions::default()
                    },
                )
                .await
            }
            "send in thread" => {
                send(
                    2,
                    "r3",
                    SendInlineBotResultOptions {
                        message_thread_id: Some(9),
                        reply_to_chat_id: Some(PeerRef::from(SUPERGROUP)),
                        reply_to_message_id: Some(11),
                        quote_text: Some("z".into()),
                        ..SendInlineBotResultOptions::default()
                    },
                )
                .await
            }
            "send scheduled" => {
                send(
                    3,
                    "r4",
                    SendInlineBotResultOptions {
                        schedule_date: Some(1_800_000_000),
                        ..SendInlineBotResultOptions::default()
                    },
                )
                .await
            }
            "send no message" => send(5, "r6", SendInlineBotResultOptions::default()).await,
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
            .map(|r| hex::encode(normalise(&r.body)))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(normalise(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}

/// Telegram's -503 Timeout of an inline bot that doesn't answer in time is
/// the RPC error, as pyrofork's errors.Timeout (pyrofork's TimeoutError for
/// it is never raised: the error isn't an UnknownError).
#[tokio::test]
async fn a_slow_inline_bot_is_an_rpc_timeout() {
    let serve = responder(|r: &ReceivedRequest| {
        if r.constructor_id() != functions::messages::GetInlineBotResults::CONSTRUCTOR_ID {
            return None;
        }
        Some(vec![Reply::Error(-503, "Timeout".into())])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("inline-bot-timeout");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(7, "Gif", Some("gif"), true)], &[])
        .unwrap();
    let e = client
        .get_inline_bot_results(7, "slow", "", None, None)
        .await
        .unwrap_err();
    let rpc = e.rpc().expect("an RPC error");
    assert!(rpc.is(RpcErrorKind::Timeout) && rpc.signed, "{rpc:?}");
}
