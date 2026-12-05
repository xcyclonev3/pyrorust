//! delete_message_reactions_from_sender,
//! delete_all_recent_message_reactions_from_sender, approve_suggested_post,
//! decline_suggested_post, send_message_view_metrics, stop_pending_message
//! and get_personal_chat_history, compared byte for byte with every request
//! pyrofork makes and with what it gives or raises
//! (tests/vectors/gen_message_extra_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::Message;
use pyrorust::{ClientError, MessageViewMetrics};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const CHANNEL: i64 = -1_000_000_000_400;
const REQUESTS: [u32; 7] = [
    functions::messages::DeleteParticipantReaction::CONSTRUCTOR_ID,
    functions::messages::DeleteParticipantReactions::CONSTRUCTOR_ID,
    functions::messages::ToggleSuggestedPostApproval::CONSTRUCTOR_ID,
    functions::messages::ReportReadMetrics::CONSTRUCTOR_ID,
    functions::messages::SetTyping::CONSTRUCTOR_ID,
    functions::messages::GetPersonalChannelHistory::CONSTRUCTOR_ID,
    functions::messages::GetMessages::CONSTRUCTOR_ID,
];

fn channel(id: i64, access_hash: i64) -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = id;
    c.access_hash = Some(access_hash);
    c.broadcast = true;
    c.title = "Chan".into();
    enums::Chat::Channel(c)
}

/// The random view id of 0; pyrofork's inputPeerUser in the InputUser of
/// messages.getPersonalChannelHistory (D47).
fn normalise(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    let mut out = body.to_vec();
    if id == functions::messages::ReportReadMetrics::CONSTRUCTOR_ID {
        let mut q = functions::messages::ReportReadMetrics::from_bytes(body).unwrap();
        for enums::InputMessageReadMetric::InputMessageReadMetric(m) in &mut q.metrics {
            assert_ne!(m.view_id, 0);
            assert!(m.view_id > 0);
            m.view_id = 0;
        }
        return q.to_bytes();
    }
    if id == functions::messages::GetPersonalChannelHistory::CONSTRUCTOR_ID
        && out[4..8] == INPUT_PEER_USER
    {
        out[4..8].copy_from_slice(&INPUT_USER);
    }
    out
}

fn value(r: Result<bool, ClientError>) -> Value {
    match r {
        Ok(v) => json!({"value": v}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => match e.rpc() {
            Some(r) => json!({"error": r.id}),
            None => panic!("unexpected error {e:?}"),
        },
    }
}

fn messages(r: Result<Vec<Message>, ClientError>) -> Value {
    match r {
        Ok(m) => json!({"messages": m.iter().map(|m| json!([
            m.id,
            m.chat.as_ref().map(|c| c.id),
            m.text,
            m.reply_to_message_id,
            m.reply_to_message.is_some(),
        ])).collect::<Vec<_>>()}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

fn metrics(time: i32, active: i32, height: i32, seen: i32) -> MessageViewMetrics {
    MessageViewMetrics {
        time_in_view_ms: time,
        active_time_in_view_ms: active,
        height_to_viewport_ratio_per_mille: height,
        seen_range_ratio_per_mille: seen,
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
            Some(answer) => match answer.strip_prefix("error:") {
                Some(error) => {
                    let (code, id) = error.split_once(':').unwrap();
                    Reply::Error(code.parse().unwrap(), id.to_string())
                }
                None => Reply::Result(hex::decode(answer).unwrap()),
            },
            // A request pyrofork doesn't make fails instead of waiting.
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("message-extras-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[
                raw_user(8, "Bob", None, false),
                raw_user(9, "Cid", None, false),
            ],
            &[channel(400, 4)],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_message_extras.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 21);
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
            "delete reactions" => value(
                client
                    .delete_message_reactions_from_sender(CHANNEL, 40, 8)
                    .await,
            ),
            "delete reactions none" => value(
                client
                    .delete_message_reactions_from_sender(CHANNEL, 41, 9)
                    .await,
            ),
            "delete reactions other error" => value(
                client
                    .delete_message_reactions_from_sender(CHANNEL, 42, 8)
                    .await,
            ),
            "delete recent reactions" => value(
                client
                    .delete_all_recent_message_reactions_from_sender(CHANNEL, 8)
                    .await,
            ),
            "approve" => value(client.approve_suggested_post(CHANNEL, 40, None).await),
            "approve later" => value(
                client
                    .approve_suggested_post(CHANNEL, 40, Some(1_800_000_000))
                    .await,
            ),
            "decline" => value(
                client
                    .decline_suggested_post(CHANNEL, 41, Some("Not now"))
                    .await,
            ),
            "decline silently" => value(client.decline_suggested_post(CHANNEL, 41, Some("")).await),
            "view metrics" => value(
                client
                    .send_message_view_metrics(CHANNEL, 40, metrics(1500, 1200, 300, 1000))
                    .await,
            ),
            "view metrics limits" => value(
                client
                    .send_message_view_metrics(8, 41, metrics(0, 1_000_000_000, 0, 0))
                    .await,
            ),
            "view metrics time" => value(
                client
                    .send_message_view_metrics(8, 41, metrics(1_000_000_001, 0, 0, 0))
                    .await,
            ),
            "view metrics active" => value(
                client
                    .send_message_view_metrics(8, 41, metrics(0, -1, 0, 0))
                    .await,
            ),
            "view metrics height" => value(
                client
                    .send_message_view_metrics(8, 41, metrics(0, 0, -1, 0))
                    .await,
            ),
            "view metrics range" => value(
                client
                    .send_message_view_metrics(8, 41, metrics(0, 0, 0, 1001))
                    .await,
            ),
            "view metrics negative time" => value(
                client
                    .send_message_view_metrics(8, 41, metrics(-1, 0, 0, 0))
                    .await,
            ),
            "view metrics negative range" => value(
                client
                    .send_message_view_metrics(8, 41, metrics(0, 0, 0, -1))
                    .await,
            ),
            "stop pending" => value(client.stop_pending_message(8, 99, None).await),
            "stop pending thread" => value(client.stop_pending_message(CHANNEL, -3, Some(5)).await),
            "personal history" => messages(client.get_personal_chat_history(8, 20).await),
            "personal history limit" => messages(client.get_personal_chat_history(8, 1).await),
            "personal history no limit" => messages(client.get_personal_chat_history(8, 0).await),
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
