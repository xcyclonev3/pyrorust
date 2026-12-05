//! get_owned_bots, get_similar_bots, get_managed_bot_token,
//! get / set_managed_bot_access_settings, create_bot and
//! invite_users_to_bot, compared byte for byte with every request pyrofork
//! makes and with what it gives (tests/vectors/gen_managed_bot_vectors.py).
//! The fake server gives pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::User;
use pyrorust::ClientError;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const REQUESTS: [u32; 7] = [
    functions::bots::GetAdminedBots::CONSTRUCTOR_ID,
    functions::bots::GetBotRecommendations::CONSTRUCTOR_ID,
    functions::bots::ExportBotToken::CONSTRUCTOR_ID,
    functions::bots::GetAccessSettings::CONSTRUCTOR_ID,
    functions::bots::EditAccessSettings::CONSTRUCTOR_ID,
    functions::bots::CreateBot::CONSTRUCTOR_ID,
    functions::messages::InviteUsersToBot::CONSTRUCTOR_ID,
];

/// pyrofork puts `resolve_peer`'s inputPeerUser where the schema wants an
/// InputUser; pyrorust sends the inputUser (D47). Same fields, other
/// constructor id; the requests carry no other bytes like it.
fn schema_users(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    let mut out = body.to_vec();
    for i in 0..body.len().saturating_sub(3) {
        if body[i..i + 4] == INPUT_PEER_USER {
            out[i..i + 4].copy_from_slice(&INPUT_USER);
        }
    }
    out
}

fn user(u: &User) -> Value {
    json!([u.id, u.first_name, u.username, u.is_bot])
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
    let dir = WorkDir::new("managed-bots-golden");
    let client = started(&server, &dir).await;
    // Bots 11 and 12 only come with create_bot.
    client
        .fetch_peers(
            &[
                raw_user(7, "News", Some("news_bot"), true),
                raw_user(8, "Shop", Some("shop_bot"), true),
                raw_user(9, "Ann", None, false),
                raw_user(10, "Ben", None, false),
            ],
            &[],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_managed_bots.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let users = |u: Vec<User>| json!({"users": u.iter().map(user).collect::<Vec<_>>()});
        let value = |v: bool| json!({"value": v});
        let settings = |s: pyrorust::types::BotAccessSettings| {
            json!({"restricted": s.is_restricted,
                   "added_users": s.added_users.map(|u| u.iter().map(|u| u.id).collect::<Vec<_>>())})
        };
        let got = match name {
            "owned bots" | "no owned bots" => users(client.get_owned_bots().await.unwrap()),
            "similar bots" => users(client.get_similar_bots(7).await.unwrap()),
            "similar bots slice" => users(client.get_similar_bots(8).await.unwrap()),
            "token" => json!({"token": client.get_managed_bot_token(7, false).await.unwrap()}),
            "new token" => json!({"token": client.get_managed_bot_token(7, true).await.unwrap()}),
            "restricted access" => {
                settings(client.get_managed_bot_access_settings(7).await.unwrap())
            }
            "open access" | "open access no users" => {
                settings(client.get_managed_bot_access_settings(8).await.unwrap())
            }
            "restrict" => value(
                client
                    .set_managed_bot_access_settings(7, true, [9_i64, 10])
                    .await
                    .unwrap(),
            ),
            "open" => value(
                client
                    .set_managed_bot_access_settings(7, false, Vec::<i64>::new())
                    .await
                    .unwrap(),
            ),
            "open no users" => value(
                client
                    .set_managed_bot_access_settings(8, false, Vec::<i64>::new())
                    .await
                    .unwrap(),
            ),
            "create bot" => {
                let bot = client.create_bot(7, "Helper", "helper_bot", false).await;
                json!({"user": user(&bot.unwrap().unwrap())})
            }
            "create bot via link" => {
                let bot = client.create_bot(8, "Linked", "linked_bot", true).await;
                json!({"user": user(&bot.unwrap().unwrap())})
            }
            // The bot create_bot cached.
            "invite a user" => value(client.invite_users_to_bot(11, [9_i64]).await.unwrap()),
            "invite users" => value(client.invite_users_to_bot(7, [9_i64, 10]).await.unwrap()),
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
            .map(|r| hex::encode(schema_users(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
    // pyrofork test_feature_bot_api_10_5 `test_invite_users_to_bot_refuses_a_chat`:
    // ValueError, and nothing sent.
    let enums::Chat::Channel(mut channel) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    channel.id = 400;
    channel.access_hash = Some(4);
    client
        .fetch_peers(&[], &[enums::Chat::Channel(channel)])
        .unwrap();
    let before = server.requests().len();
    assert!(matches!(
        client
            .invite_users_to_bot(7, [-1_000_000_000_400_i64])
            .await,
        Err(ClientError::InvalidArgument(_))
    ));
    assert!(server.requests()[before..]
        .iter()
        .all(|r| !REQUESTS.contains(&r.constructor_id())));
}
