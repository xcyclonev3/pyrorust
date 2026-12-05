//! get_call_members, compared byte for byte with every request pyrofork
//! makes and with what it gives or raises
//! (tests/vectors/gen_call_member_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::ClientError;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, input_channel, raw_user, responder, started, WorkDir};

const CHANNEL: i64 = -1_000_000_000_400;
const REQUESTS: [u32; 3] = [
    functions::channels::GetFullChannel::CONSTRUCTOR_ID,
    functions::messages::GetFullChat::CONSTRUCTOR_ID,
    functions::phone::GetGroupParticipants::CONSTRUCTOR_ID,
];

fn supergroup() -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = 400;
    c.access_hash = Some(4);
    c.megagroup = true;
    c.title = "Super".into();
    enums::Chat::Channel(c)
}

/// pyrofork's enum names (`SUPERGROUP`) of pyrorust's (`Supergroup`).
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
    let dir = WorkDir::new("call-members-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[
                raw_user(8, "Bob", None, false),
                raw_user(9, "Cid", None, false),
            ],
            &[supergroup()],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_call_members.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 5);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let (chat, limit) = match name {
            "channel" | "no call" => (CHANNEL, 0),
            "limit" => (CHANNEL, 1),
            "group" => (-50, 25),
            "user" => (8, 0),
            other => panic!("unknown case {other}"),
        };
        let got = match client.get_call_members(chat, limit).await {
            Ok(members) => json!({"members": members.iter().map(|m| json!([
                m.chat.id,
                upper_snake(&format!("{:?}", m.chat.kind)),
                m.chat.bio,
                m.date,
                m.active_date,
                m.volume,
                m.can_self_unmute,
                m.is_muted,
                m.is_left,
                m.is_just_joined,
                m.is_muted_by_you,
                m.is_volume_by_admin,
                m.is_self,
                m.is_video_joined,
                m.is_hand_raised,
                m.is_video_enabled,
                m.is_screen_sharing_enabled,
            ])).collect::<Vec<_>>()}),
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
            .map(|r| hex::encode(input_channel(&r.body)))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(input_channel(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}
