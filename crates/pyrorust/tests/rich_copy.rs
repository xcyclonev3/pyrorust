//! Copying rich messages (pyrofork `Message.copy` / `copy_message` of a
//! rich message, `types/rich_messages/rich_message_copy.py`), compared byte
//! for byte with every request pyrofork makes (users.getUsers for the
//! mentioned users the session doesn't know, messages.getRichMessage, the
//! send and the forward made instead) and with what it gives. The fake server gives
//! pyrofork's answers, in order; each case has a session of its own.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use pyrorust::types::{InlineKeyboardButton, InlineKeyboardMarkup, ReplyMarkup};
use pyrorust::{Client, CopyOptions, CopyReplyMarkup, MessageIds};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_storage::{SqliteStorage, Storage};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{config, me, responder, session_file, WorkDir, BOT_ID};

const CHAT: i64 = 777;

/// The requests of a copy, answered from the vectors.
const REQUESTS: [u32; 4] = [
    functions::users::GetUsers::CONSTRUCTOR_ID,
    functions::messages::GetRichMessage::CONSTRUCTOR_ID,
    functions::messages::SendMessage::CONSTRUCTOR_ID,
    functions::messages::ForwardMessages::CONSTRUCTOR_ID,
];

fn user(id: i64, access_hash: i64, bot: bool) -> enums::User {
    let enums::User::User(mut u) = common::raw_user(id, "U", None, bot) else {
        unreachable!()
    };
    u.access_hash = Some(access_hash);
    enums::User::User(u)
}

/// pyrofork replies with an empty `quote_text`; pyrorust leaves it out.
fn without_empty_quote(reply_to: &mut Option<enums::InputReplyTo>) {
    if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = reply_to {
        if r.quote_text.as_deref() == Some("") {
            r.quote_text = None;
        }
    }
}

/// A request as the generator records it: random ids 0, no empty quote.
fn normalise(body: &[u8]) -> Vec<u8> {
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id == functions::messages::SendMessage::CONSTRUCTOR_ID {
        let mut q = functions::messages::SendMessage::from_bytes(body).unwrap();
        q.random_id = 0;
        without_empty_quote(&mut q.reply_to);
        q.to_bytes()
    } else if id == functions::messages::ForwardMessages::CONSTRUCTOR_ID {
        let mut q = functions::messages::ForwardMessages::from_bytes(body).unwrap();
        q.random_id = vec![0; q.random_id.len()];
        without_empty_quote(&mut q.reply_to);
        q.to_bytes()
    } else {
        body.to_vec()
    }
}

/// users.getUsers([inputUserSelf]), made when the client starts.
fn asks_for_me(r: &ReceivedRequest) -> bool {
    r.constructor_id() == functions::users::GetUsers::CONSTRUCTOR_ID
        && functions::users::GetUsers::from_bytes(&r.body)
            .is_ok_and(|q| q.id == [enums::InputUser::InputUserSelf])
}

struct State {
    /// The case's answers, in order.
    queue: Mutex<VecDeque<String>>,
    /// The case's message, the answer to messages.getMessages.
    message: Mutex<Vec<u8>>,
    /// The account of the case is a bot.
    bot: AtomicBool,
}

async fn client_for(server: &FakeServer, dir: &WorkDir, bot: bool) -> Client {
    session_file(dir, Some(BOT_ID));
    if !bot {
        let mut s = SqliteStorage::open_file(&dir.0.join("test.session")).unwrap();
        s.set_is_bot(Some(false)).unwrap();
        s.save().unwrap();
    }
    let client = Client::new(config(server, dir));
    client.start().await.unwrap();
    client
        .fetch_peers(&[user(CHAT, 5439, false), user(8, 80, false)], &[])
        .unwrap();
    client
}

fn options(case: &str) -> CopyOptions {
    let other = || {
        CopyReplyMarkup::Set(ReplyMarkup::InlineKeyboard(InlineKeyboardMarkup {
            inline_keyboard: vec![vec![InlineKeyboardButton::url("other", "https://o.org")]],
            force_reply: false,
        }))
    };
    let default = CopyOptions::default;
    match case {
        "own" | "refused" => CopyOptions {
            disable_notification: true,
            reply_to_message_id: Some(3),
            ..default()
        },
        "markup replaced" | "refused with markup" => CopyOptions {
            reply_markup: other(),
            ..default()
        },
        "markup removed" | "refused markup removed" => CopyOptions {
            reply_markup: CopyReplyMarkup::Remove,
            ..default()
        },
        "options" => CopyOptions {
            message_thread_id: Some(5),
            protect_content: true,
            allow_paid_broadcast: true,
            reply_to_message_id: Some(4),
            reply_to_chat_id: Some(CHAT.into()),
            quote_text: Some("<b>q</b>".into()),
            ..default()
        },
        "thread" | "reference expired twice" => CopyOptions {
            message_thread_id: Some(5),
            ..default()
        },
        "refused in topic" => CopyOptions {
            reply_to_message_id: Some(3),
            message_thread_id: Some(5),
            ..default()
        },
        "partial unreadable" => CopyOptions {
            disable_notification: true,
            ..default()
        },
        _ => default(),
    }
}

/// The fake server: pyrofork's answers from the state's queue.
async fn serve(state: Arc<State>) -> FakeServer {
    let s = state;
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if asks_for_me(r) {
            let mut answer = me();
            if !s.bot.load(Ordering::SeqCst) {
                let enums::User::User(u) = &mut answer else {
                    unreachable!()
                };
                u.bot = false;
                u.bot_info_version = None;
            }
            return Some(vec![Reply::Result(vec![answer].to_bytes())]);
        }
        if id == functions::messages::GetMessages::CONSTRUCTOR_ID {
            return Some(vec![Reply::Result(s.message.lock().unwrap().clone())]);
        }
        if !REQUESTS.contains(&id) {
            return None;
        }
        Some(vec![match s.queue.lock().unwrap().pop_front() {
            Some(answer) => match answer.strip_prefix("error:") {
                Some(error) => {
                    let (code, message) = error.split_once(':').unwrap();
                    Reply::Error(code.parse().unwrap(), message.to_string())
                }
                None => Reply::Result(hex::decode(answer).unwrap()),
            },
            // A request pyrofork doesn't make fails instead of waiting.
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap()
}

#[tokio::test]
async fn copies_match_pyrofork() {
    let state = Arc::new(State {
        queue: Mutex::default(),
        message: Mutex::default(),
        bot: AtomicBool::new(true),
    });
    let server = serve(state.clone()).await;
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_rich_copy.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 25);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        let bot = case["bot"].as_bool().unwrap();
        state.bot.store(bot, Ordering::SeqCst);
        state.queue.lock().unwrap().clear();
        *state.message.lock().unwrap() = hex::decode(case["message"].as_str().unwrap()).unwrap();
        let dir = WorkDir::new("rich-copy-golden");
        let client = client_for(&server, &dir, bot).await;
        let message = client
            .get_messages(CHAT, MessageIds::Ids(vec![1]), Default::default())
            .await
            .unwrap()
            .remove(0);
        *state.queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let result = if name == "copy_message" {
            client.copy_message(CHAT, CHAT, 1, options(name)).await
        } else {
            message.copy(&client, CHAT, options(name)).await
        };
        let got = match result {
            Ok(m) => json!({"result": [m.id, m.rich_message.is_some()]}),
            Err(e) => match e.rpc() {
                Some(rpc) => json!({"error": rpc.id}),
                None => panic!("{name}: {e:?}"),
            },
        };
        let requests: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()) && !asks_for_me(r))
            .map(|r| hex::encode(normalise(&r.body)))
            .collect();
        let want_requests: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(normalise(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(requests.len(), want_requests.len(), "{name}: requests");
        for (i, (got, want)) in requests.iter().zip(&want_requests).enumerate() {
            assert_eq!(got, want, "{name}: request {i}");
        }
        let mut want = json!({});
        for key in ["result", "error"] {
            if let Some(v) = case.get(key) {
                want[key] = v.clone();
            }
        }
        assert_eq!(got, want, "{name}");
        assert!(
            state.queue.lock().unwrap().is_empty(),
            "{name}: answers left"
        );
        drop(client);
    }
}

/// A rich message Telegram refuses to send again (`RICH_MESSAGE_UNSUPPORTED`) is forwarded at once
/// when it is copied again: a broadcast copies it to many chats.
#[tokio::test]
async fn refused_rich_message_is_forwarded_at_once() {
    let state = Arc::new(State {
        queue: Mutex::default(),
        message: Mutex::default(),
        bot: AtomicBool::new(false),
    });
    let server = serve(state.clone()).await;
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_rich_copy.json")).unwrap();
    let case = vectors["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["case"] == "refused")
        .unwrap();
    let forwarded = case["answers"][1].as_str().unwrap().to_string();
    *state.message.lock().unwrap() = hex::decode(case["message"].as_str().unwrap()).unwrap();
    let dir = WorkDir::new("rich-copy-refused");
    let client = client_for(&server, &dir, false).await;
    let message = client
        .get_messages(CHAT, MessageIds::Ids(vec![1]), Default::default())
        .await
        .unwrap()
        .remove(0);
    let sent = |before: usize| -> Vec<u32> {
        server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()) && !asks_for_me(r))
            .map(ReceivedRequest::constructor_id)
            .collect()
    };
    let send = functions::messages::SendMessage::CONSTRUCTOR_ID;
    let forward = functions::messages::ForwardMessages::CONSTRUCTOR_ID;

    *state.queue.lock().unwrap() = VecDeque::from([
        "error:400:RICH_MESSAGE_UNSUPPORTED".to_string(),
        forwarded.clone(),
    ]);
    let before = server.requests().len();
    let copy = message
        .copy(&client, CHAT, CopyOptions::default())
        .await
        .unwrap();
    assert_eq!(copy.id, 23);
    assert_eq!(sent(before), [send, forward]);

    for _ in 0..2 {
        *state.queue.lock().unwrap() = VecDeque::from([forwarded.clone()]);
        let before = server.requests().len();
        let copy = message
            .copy(&client, CHAT, CopyOptions::default())
            .await
            .unwrap();
        assert_eq!(copy.id, 23);
        assert_eq!(sent(before), [forward], "asked again");
    }

    // Another refusal is not remembered: the next copy asks again.
    let dir = WorkDir::new("rich-copy-refused-other");
    let client = client_for(&server, &dir, false).await;
    for _ in 0..2 {
        *state.queue.lock().unwrap() =
            VecDeque::from(["error:400:MEDIA_INVALID".to_string(), forwarded.clone()]);
        let before = server.requests().len();
        message
            .copy(&client, CHAT, CopyOptions::default())
            .await
            .unwrap();
        assert_eq!(sent(before), [send, forward]);
    }
}
