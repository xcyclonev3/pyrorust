//! block_user, unblock_user, set_username, update_birthday,
//! update_personal_chat, update_profile, set_emoji_status,
//! get_default_emoji_statuses, get_common_chats, delete_profile_photos and
//! the web browser settings methods, compared byte for byte with every
//! request pyrofork makes and with what it gives or raises
//! (tests/vectors/gen_user_vectors.py). The fake server gives pyrofork's
//! answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{Chat, EmojiStatus, WebBrowserSettings};
use pyrorust::ClientError;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, input_channel, raw_user, responder, started, WorkDir};

const CHANNEL: i64 = -1_000_000_000_400;
const REQUESTS: [u32; 14] = [
    functions::contacts::Block::CONSTRUCTOR_ID,
    functions::contacts::Unblock::CONSTRUCTOR_ID,
    functions::account::UpdateUsername::CONSTRUCTOR_ID,
    functions::account::UpdateBirthday::CONSTRUCTOR_ID,
    functions::account::UpdatePersonalChannel::CONSTRUCTOR_ID,
    functions::account::UpdateProfile::CONSTRUCTOR_ID,
    functions::account::UpdateEmojiStatus::CONSTRUCTOR_ID,
    functions::account::GetDefaultEmojiStatuses::CONSTRUCTOR_ID,
    functions::messages::GetCommonChats::CONSTRUCTOR_ID,
    functions::photos::DeletePhotos::CONSTRUCTOR_ID,
    functions::account::GetWebBrowserSettings::CONSTRUCTOR_ID,
    functions::account::UpdateWebBrowserSettings::CONSTRUCTOR_ID,
    functions::account::ToggleWebBrowserSettingsException::CONSTRUCTOR_ID,
    functions::account::DeleteWebBrowserSettingsExceptions::CONSTRUCTOR_ID,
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

/// pyrofork's inputPeerUser in the InputUser of messages.getCommonChats
/// (D47) and its inputPeerChannel in account.updatePersonalChannel (D57).
fn normalise(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    let mut out = input_channel(body);
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id == functions::messages::GetCommonChats::CONSTRUCTOR_ID && out[4..8] == INPUT_PEER_USER {
        out[4..8].copy_from_slice(&INPUT_USER);
    }
    out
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

fn value(r: Result<bool, ClientError>) -> Value {
    match r {
        Ok(v) => json!({"value": v}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

fn chats(r: Result<Vec<Chat>, ClientError>) -> Value {
    match r {
        Ok(c) => json!({"chats": c.iter().map(|c| json!([
            c.id,
            upper_snake(&format!("{:?}", c.kind)),
            c.title,
        ])).collect::<Vec<_>>()}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

fn settings(s: Option<WebBrowserSettings>) -> Value {
    json!({"settings": s.map(|s| json!([
        s.open_external_browser,
        s.display_close_button,
        s.external_exceptions
            .iter()
            .chain(&s.in_app_exceptions)
            .map(|e| json!([e.url, e.domain, e.title, e.favicon_custom_emoji_id]))
            .collect::<Vec<_>>(),
        s.external_exceptions.len(),
    ]))})
}

fn status(s: &EmojiStatus) -> Value {
    json!([
        s.custom_emoji_id,
        s.gift_id,
        s.until_date,
        s.title,
        s.name,
        s.pattern_custom_emoji_id,
        s.center_color,
        s.edge_color,
        s.pattern_color,
        s.text_color,
    ])
}

fn emoji(id: i64) -> EmojiStatus {
    EmojiStatus {
        custom_emoji_id: Some(id),
        ..EmojiStatus::default()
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
    let dir = WorkDir::new("users-golden");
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
    let vectors: Value = serde_json::from_str(include_str!("vectors/pyrofork_users.json")).unwrap();
    let photo_ids: Vec<String> = vectors["photo_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap().to_string())
        .collect();
    let document_id = vectors["document_id"].as_str().unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 27);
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
            "block" => value(client.block_user(8).await),
            "unblock" => value(client.unblock_user(8).await),
            "username" => value(client.set_username(Some("new_name")).await),
            "username none" => value(client.set_username(None).await),
            "birthday" => value(client.update_birthday(5, 6, None).await),
            "birthday year" => value(client.update_birthday(5, 6, Some(1990)).await),
            "personal chat" => value(client.update_personal_chat(CHANNEL).await),
            "profile" => value(client.update_profile(Some("A"), Some(""), Some("Hi")).await),
            "profile nothing" => value(client.update_profile(None, None, None).await),
            "emoji status" => value(
                client
                    .set_emoji_status(Some(&EmojiStatus {
                        until_date: Some(1_800_000_000),
                        ..emoji(5)
                    }))
                    .await,
            ),
            "emoji status forever" => value(client.set_emoji_status(Some(&emoji(6))).await),
            "emoji status gift" => value(
                client
                    .set_emoji_status(Some(&EmojiStatus {
                        gift_id: Some(9),
                        until_date: Some(1_800_000_001),
                        ..emoji(5)
                    }))
                    .await,
            ),
            "emoji status none" => value(client.set_emoji_status(None).await),
            "default emoji statuses" => {
                let s = client.get_default_emoji_statuses().await.unwrap();
                json!({"statuses": s.iter().map(status).collect::<Vec<_>>()})
            }
            "common chats" => chats(client.get_common_chats(8).await),
            "common chats slice" => chats(client.get_common_chats(9).await),
            "common chats not a user" => chats(client.get_common_chats(CHANNEL).await),
            "delete photos" => value(client.delete_profile_photos(&photo_ids).await),
            "delete photo" => value(client.delete_profile_photos(&photo_ids[1..]).await),
            "delete not a photo" => value(
                client
                    .delete_profile_photos(&[photo_ids[0].as_str(), document_id])
                    .await,
            ),
            "browser" | "browser not modified" => {
                settings(client.get_web_browser_settings().await.unwrap())
            }
            "browser change" => settings(
                client
                    .change_web_browser_settings(false, true)
                    .await
                    .unwrap(),
            ),
            "browser exception" => value(
                client
                    .add_web_browser_settings_exception("https://x.example", false)
                    .await,
            ),
            "browser exception external" => value(
                client
                    .add_web_browser_settings_exception("https://y.example", true)
                    .await,
            ),
            "browser remove exception" => value(
                client
                    .remove_web_browser_settings_exception("https://x.example")
                    .await,
            ),
            "browser remove all" => settings(
                client
                    .remove_all_web_browser_settings_exceptions()
                    .await
                    .unwrap(),
            ),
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
