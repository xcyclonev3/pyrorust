//! The bot username methods, verifications and set_user_emoji_status,
//! compared byte for byte with every request pyrofork makes and with what it
//! gives (tests/vectors/gen_bot_username_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::methods::bots::VerifyOptions;
use pyrorust::parser::ParseMode;
use pyrorust::types::{MessageEntity, MessageEntityType};
use pyrorust::ClientError;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_001_234_567_890;

const REQUESTS: [u32; 7] = [
    functions::bots::AddUsername::CONSTRUCTOR_ID,
    functions::bots::RemoveUsername::CONSTRUCTOR_ID,
    functions::bots::ToggleUsername::CONSTRUCTOR_ID,
    functions::bots::CheckUsername::CONSTRUCTOR_ID,
    functions::bots::SetCustomVerification::CONSTRUCTOR_ID,
    functions::bots::UpdateUserEmojiStatus::CONSTRUCTOR_ID,
    functions::users::GetUsers::CONSTRUCTOR_ID,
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

/// pyrofork puts `resolve_peer`'s inputPeerUser where the schema wants an
/// InputUser; pyrorust sends the inputUser (D47). Same fields, other
/// constructor id.
fn schema_user(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    // The user follows the constructor, or the vector's constructor and
    // length.
    let at = if id == functions::users::GetUsers::CONSTRUCTOR_ID {
        12
    } else if id == functions::bots::SetCustomVerification::CONSTRUCTOR_ID
        || id == functions::bots::CheckUsername::CONSTRUCTOR_ID
    {
        return body.to_vec();
    } else {
        4
    };
    let mut out = body.to_vec();
    if body.get(at..at + 4) == Some(&INPUT_PEER_USER[..]) {
        out[at..at + 4].copy_from_slice(&INPUT_USER);
    }
    out
}

fn result(r: Result<bool, ClientError>) -> Value {
    match r {
        Ok(v) => json!({"value": v}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => json!({"error": e.rpc().expect("an RPC error").id}),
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
        let mut answers = answers.lock().unwrap();
        // The client's own users.getUsers when it starts.
        if id == functions::users::GetUsers::CONSTRUCTOR_ID && answers.is_empty() {
            return None;
        }
        Some(vec![match answers.pop_front() {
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
    let dir = WorkDir::new("bot-usernames-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[raw_user(7, "A", None, true), raw_user(9, "B", None, false)],
            &[channel(1_234_567_890, 99)],
        )
        .unwrap();
    let html = |text: &str| VerifyOptions {
        custom_description: Some(text.into()),
        parse_mode: Some(ParseMode::Html),
        ..VerifyOptions::default()
    };
    let link = MessageEntity {
        url: Some("https://a.org".into()),
        ..MessageEntity::new(MessageEntityType::TextLink, 0, 4)
    };
    let bold = MessageEntity::new(MessageEntityType::Bold, 5, 4);
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_bot_usernames.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 26);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let got = result(match name {
            "add username" => client.add_bot_secondary_username(7, "second_bot").await,
            "delete username"
            | "delete no deletable username"
            | "delete no usernames"
            | "delete no user"
            | "delete refused" => client.delete_bot_secondary_username(7).await,
            "hide username" => {
                client
                    .toggle_bot_username_is_active(7, "second_bot", false)
                    .await
            }
            "show username" => {
                client
                    .toggle_bot_username_is_active(7, "second_bot", true)
                    .await
            }
            "free username" => client.check_bot_username("free_bot", false).await,
            "free secondary username" => client.check_bot_username("free_bot", true).await,
            "occupied username" => client.check_bot_username("taken_bot", false).await,
            "username for sale" => client.check_bot_username("sale_bot", true).await,
            "invalid username" => client.check_bot_username("x", false).await,
            "verify chat" => {
                client
                    .verify_chat(SUPERGROUP, VerifyOptions::default())
                    .await
            }
            "verify user html" => {
                client
                    .verify_user(
                        7,
                        html(r#"Look <a href="https://a.org">here</a> <b>now</b>"#),
                    )
                    .await
            }
            "verify user entities" => {
                client
                    .verify_user(
                        7,
                        VerifyOptions {
                            custom_description: Some("Look here".into()),
                            custom_description_entities: Some(vec![link.clone(), bold.clone()]),
                            ..VerifyOptions::default()
                        },
                    )
                    .await
            }
            "verify user plain" => {
                client
                    .verify_user(
                        7,
                        VerifyOptions {
                            custom_description: Some("<b>Trusted</b>".into()),
                            parse_mode: Some(ParseMode::Disabled),
                            ..VerifyOptions::default()
                        },
                    )
                    .await
            }
            "verify empty description" => {
                client
                    .verify_user(
                        7,
                        VerifyOptions {
                            custom_description: Some(String::new()),
                            ..VerifyOptions::default()
                        },
                    )
                    .await
            }
            "verify empty text" => client.verify_chat(SUPERGROUP, html("<b></b>")).await,
            "remove chat verification" => client.remove_chat_verification(SUPERGROUP).await,
            "remove user verification" => client.remove_user_verification(7).await,
            "emoji status" => {
                client
                    .set_user_emoji_status(7, Some(5_368_324_170_671_202_286), None)
                    .await
            }
            "emoji status until" => {
                client
                    .set_user_emoji_status(7, Some(12), Some(1_700_000_000))
                    .await
            }
            "no emoji status" => client.set_user_emoji_status(9, None, None).await,
            "zero emoji status" => client.set_user_emoji_status(9, Some(0), None).await,
            "expiration alone" => {
                client
                    .set_user_emoji_status(9, None, Some(1_700_000_000))
                    .await
            }
            other => panic!("unknown case {other}"),
        });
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
            .map(|r| hex::encode(schema_user(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}
