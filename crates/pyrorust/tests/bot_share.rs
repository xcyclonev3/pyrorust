//! share_chat_with_bot, share_users_with_bot and get_collectible_item_info,
//! compared byte for byte with every request pyrofork makes and with what it
//! gives (tests/vectors/gen_bot_share_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::CollectibleItemInfo;
use pyrorust::ClientError;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_001_234_567_890;

const REQUESTS: [u32; 2] = [
    functions::messages::SendBotRequestedPeer::CONSTRUCTOR_ID,
    functions::fragment::GetCollectibleInfo::CONSTRUCTOR_ID,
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

fn shared(r: Result<bool, ClientError>) -> Value {
    match r {
        Ok(v) => json!({"value": v}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

fn info(r: Result<CollectibleItemInfo, ClientError>) -> Value {
    match r {
        Ok(i) => json!({"info": [
            i.purchase_date, i.currency, i.amount, i.cryptocurrency, i.cryptocurrency_amount, i.url,
        ]}),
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
    let dir = WorkDir::new("bot-share-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[
                raw_user(7, "Bot", Some("a_bot"), true),
                raw_user(9, "Ann", None, false),
                raw_user(10, "Ben", None, false),
            ],
            &[channel(1_234_567_890, 99)],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_bot_share.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 11);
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
            "share chat" => shared(
                client
                    .share_chat_with_bot(7, 2, SUPERGROUP, Some(10), None)
                    .await,
            ),
            "share chat prepared" => shared(
                client
                    .share_chat_with_bot(7, 3, SUPERGROUP, None, Some("p1"))
                    .await,
            ),
            "share chat both" => shared(
                client
                    .share_chat_with_bot(7, 3, SUPERGROUP, Some(10), Some("p1"))
                    .await,
            ),
            "share chat neither" => shared(
                client
                    .share_chat_with_bot(7, 3, SUPERGROUP, None, None)
                    .await,
            ),
            "share user" => shared(
                client
                    .share_users_with_bot(7, 4, [9_i64], Some(11), None)
                    .await,
            ),
            "share users" => shared(
                client
                    .share_users_with_bot(7, 5, [9_i64, 10], None, Some("p2"))
                    .await,
            ),
            "collectible username" => {
                info(client.get_collectible_item_info(Some("durov"), None).await)
            }
            "collectible phone" => info(
                client
                    .get_collectible_item_info(None, Some("+888123"))
                    .await,
            ),
            "collectible both" => info(
                client
                    .get_collectible_item_info(Some("durov"), Some("+888123"))
                    .await,
            ),
            "collectible empty username" => info(
                client
                    .get_collectible_item_info(Some(""), Some("+888123"))
                    .await,
            ),
            "collectible neither" => info(client.get_collectible_item_info(None, None).await),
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
