//! `Sticker.set_name` against pyrofork (`gen_sticker_name_vectors.py`): the
//! set names read where stickers are parsed (messages of updates and
//! answers, their replied message of another chat, guest queries, polls,
//! gifts, effects, custom emojis, topic icons), kept by the client (past 250, the oldest 50
//! dropped), none for an invalid set (read again). The requests are
//! byte-identical.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use pyrorust::types::{Message, Poll, PollMedia};
use pyrorust::{GetChatGiftsOptions, GetMessagesOptions, MessageIds, RawUpdate, Update};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{input_channel, responder, started, WorkDir};

const CHAT: i64 = -1_000_000_000_500;
const INVALID: &str = "STICKERSET_INVALID";

fn read<T: Deserializable>(hex_data: &str) -> T {
    T::from_bytes(&hex::decode(hex_data).unwrap()).unwrap()
}

/// pyrofork's requests, with the inputChannel pyrorust sends (D58).
fn requests(case: &Value) -> Value {
    json!(case["requests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| hex::encode(input_channel(&hex::decode(r.as_str().unwrap()).unwrap())))
        .collect::<Vec<_>>())
}

fn poll_names(poll: &Poll) -> Vec<Option<String>> {
    poll.options
        .iter()
        .map(|o| o.media.as_ref())
        .chain([poll.media.as_ref(), poll.explanation_media.as_ref()])
        .filter_map(|m| match m {
            Some(PollMedia::Sticker(s)) => Some(s.set_name.clone()),
            _ => None,
        })
        .collect()
}

/// The names of the stickers of a message, in the generator's order.
fn message_names(m: &Message) -> Vec<Option<String>> {
    let mut names = Vec::new();
    if let Some(s) = &m.sticker {
        names.push(s.set_name.clone());
    }
    if let Some(s) = m.external_reply.as_ref().and_then(|e| e.sticker.as_ref()) {
        names.push(s.set_name.clone());
    }
    if let Some(poll) = &m.poll {
        names.extend(poll_names(poll));
    }
    if let Some(s) = m.gift.as_ref().and_then(|g| g.sticker.as_ref()) {
        names.push(s.set_name.clone());
    }
    names
}

/// What the fake server answers, in order, and the requests it got.
#[derive(Default)]
struct Answers {
    queue: VecDeque<String>,
    requests: Vec<String>,
}

fn ids(step: &Value) -> Vec<i64> {
    step["ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i.as_i64().unwrap())
        .collect()
}

#[tokio::test]
async fn sticker_set_names_match_pyrofork() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_sticker_names.json")).unwrap();
    let answered = [
        functions::channels::GetMessages::CONSTRUCTOR_ID,
        functions::messages::GetStickerSet::CONSTRUCTOR_ID,
        functions::messages::GetCustomEmojiDocuments::CONSTRUCTOR_ID,
        functions::messages::GetAvailableEffects::CONSTRUCTOR_ID,
        functions::payments::GetStarGifts::CONSTRUCTOR_ID,
        functions::payments::GetSavedStarGifts::CONSTRUCTOR_ID,
        functions::payments::GetUniqueStarGift::CONSTRUCTOR_ID,
    ];
    let answers: Arc<Mutex<Answers>> = Arc::default();
    let seen = answers.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r| {
            answered.contains(&r.constructor_id()).then(|| {
                let mut answers = seen.lock().unwrap();
                answers.requests.push(hex::encode(&r.body));
                // A request pyrofork doesn't send fails the step below.
                let answer = answers.queue.pop_front().unwrap_or_else(|| INVALID.into());
                if answer == INVALID {
                    vec![Reply::Error(400, answer)]
                } else {
                    vec![Reply::Result(hex::decode(answer).unwrap())]
                }
            })
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("sticker-names");
    let client = started(&server, &dir).await;
    let channel: enums::Chat = read(vectors["chats"][0].as_str().unwrap());
    let user: enums::User = read(vectors["users"][0].as_str().unwrap());
    client
        .fetch_peers(std::slice::from_ref(&user), std::slice::from_ref(&channel))
        .unwrap();
    let users: HashMap<i64, enums::User> = [(7, user)].into_iter().collect();
    let chats: HashMap<i64, enums::Chat> = [(500, channel)].into_iter().collect();

    let steps = vectors["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 21);
    for step in steps {
        let name = step["case"].as_str().unwrap();
        let kind = step["kind"].as_str().unwrap();
        {
            let mut answers = answers.lock().unwrap();
            answers.requests.clear();
            answers.queue = step["answer"]
                .as_str()
                .into_iter()
                .chain(
                    step["answers"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|a| a.as_str().unwrap()),
                )
                .map(String::from)
                .collect();
        }
        let names: Vec<Option<String>> = match kind {
            "update" => {
                let update = RawUpdate {
                    update: read(step["update"].as_str().unwrap()),
                    users: users.clone(),
                    chats: chats.clone(),
                };
                match client.parse_update(&update).await {
                    Some(Update::NewMessage(m)) => message_names(&m),
                    Some(Update::Poll(poll)) => poll_names(&poll),
                    Some(Update::GuestQuery(query)) => query
                        .reference_messages
                        .iter()
                        .flatten()
                        .chain([&query.message])
                        .flat_map(message_names)
                        .collect(),
                    other => panic!("{name}: {other:?}"),
                }
            }
            "answer" => {
                let ids = ids(step)
                    .into_iter()
                    .map(|i| i32::try_from(i).unwrap())
                    .collect();
                let options = GetMessagesOptions {
                    replies: 0,
                    ..GetMessagesOptions::default()
                };
                let messages = client
                    .get_messages(CHAT, MessageIds::Ids(ids), options)
                    .await
                    .unwrap();
                messages.iter().flat_map(message_names).collect()
            }
            "emoji" => client
                .get_custom_emoji_stickers(&ids(step))
                .await
                .unwrap()
                .into_iter()
                .map(|s| s.set_name)
                .collect(),
            "icons" => client
                .get_forum_topic_icon_stickers()
                .await
                .unwrap()
                .into_iter()
                .map(|s| s.set_name)
                .collect(),
            "effects" => client
                .get_available_effects()
                .await
                .unwrap()
                .into_iter()
                .filter_map(|e| e.sticker.map(|s| s.set_name))
                .collect(),
            "gifts" => client
                .get_available_gifts()
                .await
                .unwrap()
                .into_iter()
                .filter_map(|g| g.sticker.map(|s| s.set_name))
                .collect(),
            "chat gifts" => {
                let options = GetChatGiftsOptions {
                    limit: 1,
                    ..GetChatGiftsOptions::default()
                };
                client
                    .get_chat_gifts(CHAT, options)
                    .await
                    .unwrap()
                    .into_iter()
                    .filter_map(|g| g.sticker.map(|s| s.set_name))
                    .collect()
            }
            "upgraded" => client
                .get_upgraded_gift("g-1")
                .await
                .unwrap()
                .attributes
                .into_iter()
                .filter_map(|a| a.sticker.map(|s| s.set_name))
                .collect(),
            other => panic!("{other}"),
        };
        assert_eq!(json!(names), step["names"], "{name}");
        let answers = answers.lock().unwrap();
        assert_eq!(json!(answers.requests), requests(step), "{name}");
        assert!(answers.queue.is_empty(), "{name}: all answers asked");
    }
    client.stop().await;
}
