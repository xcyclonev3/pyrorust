//! pyromod's conversations: `wait_for_message`, `wait_for_callback_query`
//! and `Message::ask` (port of pyrofork tests/test_pyromod.py's `ask` cases
//! and of test_dispatcher_lifecycle.py's conversation handler case, and of
//! pyrofork's `ConversationHandler.check`).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pyrorust::filters::{self, Filter};
use pyrorust::types::{CallbackQuery, Chat, ChatType, Message};
use pyrorust::{
    AskOptions, Client, ClientConfig, ClientError, Dispatcher, Handler, HandlerError, PeerRef,
    RawUpdate, SendOptions, Update,
};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

use common::{golden, peer_user, raw_message, raw_user, responder, started, WorkDir, BOT_ID};

type Log = Arc<Mutex<Vec<String>>>;

fn client() -> Client {
    Client::new(ClientConfig::new("pyromod", 1, "x"))
}

fn raw_update(chat: i64, text: &str, out: bool) -> RawUpdate {
    RawUpdate {
        update: types::UpdateNewMessage {
            message: raw_message(1, peer_user(chat), text, out),
            pts: 1,
            pts_count: 1,
        }
        .into(),
        users: HashMap::from([(chat, raw_user(chat, "Alice", None, false))]),
        chats: HashMap::new(),
    }
}

/// A new message of the chat, as the client parses it.
fn new_message(chat: i64, text: &str) -> (RawUpdate, Update) {
    let raw = raw_update(chat, text, false);
    let parsed = Update::parse(&raw).unwrap();
    (raw, parsed)
}

fn query(chat: Option<i64>, data: &[u8]) -> (RawUpdate, Update) {
    let (raw, _) = new_message(chat.unwrap_or(1), "button");
    let message = chat.map(|id| {
        Box::new(Message {
            id: 9,
            chat: Some(Box::new(Chat::new(id, ChatType::Private))),
            ..Message::default()
        })
    });
    let query = CallbackQuery {
        id: 77,
        message,
        data: Some(data.to_vec()),
        ..CallbackQuery::default()
    };
    (raw, Update::CallbackQuery(query))
}

/// Handlers of groups -1, 0 and 1 that log the updates they see.
fn dispatcher(log: &Log) -> Dispatcher {
    let mut dispatcher = Dispatcher::default();
    for group in [-1, 0, 1] {
        let messages = log.clone();
        dispatcher.add_handler(
            Handler::message(
                move |_, m: Message| {
                    let log = messages.clone();
                    async move {
                        log.lock()
                            .unwrap()
                            .push(format!("{group}:{}", m.text.unwrap_or_default()));
                        Ok::<(), HandlerError>(())
                    }
                },
                None,
            ),
            group,
        );
        let queries = log.clone();
        dispatcher.add_handler(
            Handler::callback_query(
                move |_, q: CallbackQuery| {
                    let log = queries.clone();
                    async move {
                        let data = String::from_utf8(q.data.unwrap_or_default()).unwrap();
                        log.lock().unwrap().push(format!("{group}:{data}"));
                        Ok::<(), HandlerError>(())
                    }
                },
                None,
            ),
            group,
        );
    }
    dispatcher
}

fn take(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.lock().unwrap())
}

/// Lets a spawned wait register its waiter.
async fn settle() {
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn a_waiter_takes_the_next_message_of_its_chat_before_group_0() {
    let client = client();
    let log = Log::default();
    let dispatcher = dispatcher(&log);
    let waiting = tokio::spawn({
        let client = client.clone();
        async move { client.wait_for_message(42, None, None).await }
    });
    settle().await;

    // Another chat, an outgoing message and an edit are left to the handlers.
    let (raw, parsed) = new_message(43, "other chat");
    dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    let raw = raw_update(42, "outgoing", true);
    dispatcher
        .dispatch(&client, &raw, Update::parse(&raw).as_ref())
        .await;
    let (raw, parsed) = new_message(42, "edited");
    let Update::NewMessage(m) = parsed else {
        unreachable!()
    };
    dispatcher
        .dispatch(&client, &raw, Some(&Update::EditedMessage(m)))
        .await;
    // A button press doesn't end a wait for a message.
    let (raw, parsed) = query(Some(42), b"press");
    dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    assert_eq!(
        take(&log),
        [
            "-1:other chat",
            "0:other chat",
            "1:other chat",
            "-1:outgoing",
            "0:outgoing",
            "1:outgoing",
            "-1:press",
            "0:press",
            "1:press"
        ]
    );
    assert!(!waiting.is_finished());

    // Group -1 sees it first, the waiter in place of group 0, group 1 after.
    let (raw, parsed) = new_message(42, "answer");
    dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    assert_eq!(take(&log), ["-1:answer", "1:answer"]);
    let answer = waiting.await.unwrap().unwrap();
    assert_eq!(answer.text.as_deref(), Some("answer"));

    // Once taken, the waiter is gone.
    let (raw, parsed) = new_message(42, "after");
    dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    assert_eq!(take(&log), ["-1:after", "0:after", "1:after"]);
}

#[tokio::test]
async fn the_waiter_is_in_group_0_without_handlers_there() {
    let client = client();
    let log = Log::default();
    let mut dispatcher = dispatcher(&log);
    dispatcher.remove_group(0);
    let waiting = tokio::spawn({
        let client = client.clone();
        async move { client.wait_for_message(42, None, None).await }
    });
    settle().await;
    let (raw, parsed) = new_message(42, "answer");
    dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    assert_eq!(take(&log), ["-1:answer", "1:answer"]);
    assert!(waiting.await.unwrap().is_ok());

    // And with no handlers at all.
    let waiting = tokio::spawn({
        let client = client.clone();
        async move { client.wait_for_message(42, None, None).await }
    });
    settle().await;
    Dispatcher::default()
        .dispatch(&client, &raw, Some(&parsed))
        .await;
    assert!(waiting.await.unwrap().is_ok());
}

#[tokio::test]
async fn stop_propagation_before_group_0_keeps_the_waiter() {
    let client = client();
    let mut dispatcher = Dispatcher::default();
    dispatcher.add_handler(
        Handler::message(
            |_, _| async { Err::<(), _>(HandlerError::StopPropagation) },
            None,
        ),
        -1,
    );
    let waiting = tokio::spawn({
        let client = client.clone();
        async move { client.wait_for_message(42, None, None).await }
    });
    settle().await;
    let (raw, parsed) = new_message(42, "stopped");
    dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    settle().await;
    assert!(!waiting.is_finished());
    Dispatcher::default()
        .dispatch(&client, &raw, Some(&parsed))
        .await;
    assert!(waiting.await.unwrap().is_ok());
}

#[tokio::test]
async fn a_filter_chooses_the_answer() {
    let client = client();
    let log = Log::default();
    let dispatcher = dispatcher(&log);
    let filter: Filter = Filter::new(|m: &Message| m.text.as_deref() == Some("yes"));
    let waiting = tokio::spawn({
        let client = client.clone();
        async move { client.wait_for_message(42, Some(filter), None).await }
    });
    settle().await;
    let (raw, parsed) = new_message(42, "no");
    dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    assert_eq!(take(&log), ["-1:no", "0:no", "1:no"]);
    let (raw, parsed) = new_message(42, "yes");
    dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    assert_eq!(take(&log), ["-1:yes", "1:yes"]);
    assert_eq!(waiting.await.unwrap().unwrap().text.as_deref(), Some("yes"));

    // The filters of pyrorust::filters work as well.
    let waiting = tokio::spawn({
        let client = client.clone();
        async move {
            client
                .wait_for_message(42, Some(filters::regex("^[0-9]+$").unwrap()), None)
                .await
        }
    });
    settle().await;
    for text in ["abc", "123"] {
        let (raw, parsed) = new_message(42, text);
        dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    }
    assert_eq!(take(&log), ["-1:abc", "0:abc", "1:abc", "-1:123", "1:123"]);
    assert_eq!(waiting.await.unwrap().unwrap().text.as_deref(), Some("123"));
}

#[tokio::test]
async fn a_waiter_takes_the_button_presses_of_its_chat() {
    let client = client();
    let log = Log::default();
    let dispatcher = dispatcher(&log);
    let filter = Filter::new(|q: &CallbackQuery| q.data.as_deref() != Some(b"no".as_slice()));
    let waiting = tokio::spawn({
        let client = client.clone();
        async move { client.wait_for_callback_query(42, Some(filter), None).await }
    });
    settle().await;
    // Not a press of a message of the chat, a press another filter refuses,
    // a message instead of a press.
    for (raw, parsed) in [
        query(None, b"inline"),
        query(Some(43), b"other"),
        query(Some(42), b"no"),
        new_message(42, "text"),
    ] {
        dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    }
    assert_eq!(
        take(&log),
        [
            "-1:inline",
            "0:inline",
            "1:inline",
            "-1:other",
            "0:other",
            "1:other",
            "-1:no",
            "0:no",
            "1:no",
            "-1:text",
            "0:text",
            "1:text"
        ]
    );
    let (raw, parsed) = query(Some(42), b"yes");
    dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    assert_eq!(take(&log), ["-1:yes", "1:yes"]);
    let pressed = waiting.await.unwrap().unwrap();
    assert_eq!(pressed.id, 77);
    assert_eq!(pressed.data.as_deref(), Some(b"yes".as_slice()));
}

#[tokio::test]
async fn a_wait_ends_after_its_timeout_and_leaves_its_chat() {
    let client = client();
    let log = Log::default();
    let dispatcher = dispatcher(&log);
    let started = std::time::Instant::now();
    let result = client
        .wait_for_message(42, None, Some(Duration::from_millis(50)))
        .await;
    assert!(matches!(result, Err(ClientError::Timeout)));
    assert!(started.elapsed() >= Duration::from_millis(50));
    let (raw, parsed) = new_message(42, "late");
    dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    assert_eq!(take(&log), ["-1:late", "0:late", "1:late"]);

    // A press as well.
    let result = client
        .wait_for_callback_query(42, None, Some(Duration::ZERO))
        .await;
    assert!(matches!(result, Err(ClientError::Timeout)));
    let (raw, parsed) = query(Some(42), b"late");
    dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    assert_eq!(take(&log), ["-1:late", "0:late", "1:late"]);
}

#[tokio::test]
async fn a_dropped_wait_leaves_its_chat() {
    let client = client();
    let log = Log::default();
    let dispatcher = dispatcher(&log);
    let waiting = tokio::spawn({
        let client = client.clone();
        async move { client.wait_for_message(42, None, None).await }
    });
    settle().await;
    waiting.abort();
    assert!(waiting.await.unwrap_err().is_cancelled());
    let (raw, parsed) = new_message(42, "nobody waits");
    dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    assert_eq!(
        take(&log),
        ["-1:nobody waits", "0:nobody waits", "1:nobody waits"]
    );
}

#[tokio::test]
async fn the_newest_waiter_of_a_chat_replaces_the_one_before() {
    let client = client();
    let log = Log::default();
    let dispatcher = dispatcher(&log);
    let first = tokio::spawn({
        let client = client.clone();
        async move {
            client
                .wait_for_message(42, None, Some(Duration::from_millis(300)))
                .await
        }
    });
    settle().await;
    let second = tokio::spawn({
        let client = client.clone();
        async move { client.wait_for_message(42, None, None).await }
    });
    // Another chat's waiter stays.
    let other = tokio::spawn({
        let client = client.clone();
        async move { client.wait_for_message(43, None, None).await }
    });
    settle().await;
    // The replaced waiter still waits (for its timeout).
    assert!(!first.is_finished());
    let (raw, parsed) = new_message(42, "answer");
    dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    assert_eq!(
        second.await.unwrap().unwrap().text.as_deref(),
        Some("answer")
    );
    assert!(matches!(first.await.unwrap(), Err(ClientError::Timeout)));
    // The first's end didn't remove the other chat's waiter.
    let (raw, parsed) = new_message(43, "other");
    dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    assert_eq!(other.await.unwrap().unwrap().text.as_deref(), Some("other"));
    assert_eq!(take(&log), ["-1:answer", "1:answer", "-1:other", "1:other"]);

    // A replaced waiter that times out leaves the newer one in place.
    let first = tokio::spawn({
        let client = client.clone();
        async move {
            client
                .wait_for_message(42, None, Some(Duration::from_millis(20)))
                .await
        }
    });
    settle().await;
    let second = tokio::spawn({
        let client = client.clone();
        async move { client.wait_for_callback_query(42, None, None).await }
    });
    settle().await;
    assert!(matches!(first.await.unwrap(), Err(ClientError::Timeout)));
    // A message is no answer for it, a press is.
    let (raw, parsed) = new_message(42, "text");
    dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    let (raw, parsed) = query(Some(42), b"press");
    dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    assert_eq!(second.await.unwrap().unwrap().id, 77);
    assert_eq!(
        take(&log),
        ["-1:text", "0:text", "1:text", "-1:press", "1:press"]
    );
}

#[tokio::test]
async fn waiters_stay_when_the_handlers_are_reset() {
    // pyrofork's `Dispatcher.stop()` keeps its conversation handler.
    let client = client();
    let log = Log::default();
    let mut dispatcher = dispatcher(&log);
    let waiting = tokio::spawn({
        let client = client.clone();
        async move { client.wait_for_message(42, None, None).await }
    });
    settle().await;
    dispatcher.reset();
    let (raw, parsed) = new_message(42, "answer");
    dispatcher.dispatch(&client, &raw, Some(&parsed)).await;
    assert!(waiting.await.unwrap().is_ok());
}

/// The waiter's chat from a name: pyrofork's `get_chat` (the "me" case of
/// gen_chat_method_vectors.py, answered by its users.userFull).
#[tokio::test]
async fn a_chat_given_by_name_is_read_first() {
    let vectors: serde_json::Value =
        serde_json::from_str(include_str!("vectors/pyrofork_chat_methods.json")).unwrap();
    let case = vectors
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["case"] == "me")
        .unwrap();
    let answer = hex::decode(case["answers"][0].as_str().unwrap()).unwrap();
    let serve = responder(move |r: &ReceivedRequest| {
        (r.constructor_id() == functions::users::GetFullUser::CONSTRUCTOR_ID)
            .then(|| vec![Reply::Result(answer.clone())])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("pyromod-name");
    let client = started(&server, &dir).await;
    let waiting = tokio::spawn({
        let client = client.clone();
        async move { client.wait_for_message(PeerRef::Me, None, None).await }
    });
    let message = Message {
        id: 3,
        chat: Some(Box::new(Chat::new(BOT_ID, ChatType::Bot))),
        ..Message::default()
    };
    let (raw, _) = new_message(BOT_ID, "");
    for _ in 0..500 {
        if waiting.is_finished() {
            break;
        }
        Dispatcher::default()
            .dispatch(&client, &raw, Some(&Update::NewMessage(message.clone())))
            .await;
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(waiting.await.unwrap().unwrap().id, 3);
    let asked = server
        .requests()
        .iter()
        .filter(|r| r.constructor_id() == functions::users::GetFullUser::CONSTRUCTOR_ID)
        .count();
    assert_eq!(asked, 1);
}

fn group(id: i64) -> enums::Chat {
    let enums::Chat::Chat(mut c) = enums::Chat::from_bytes(&golden("types.chat unset")).unwrap()
    else {
        panic!("not a chat")
    };
    c.id = id;
    c.title = "Group".into();
    enums::Chat::Chat(c)
}

fn channel(id: i64) -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = id;
    c.access_hash = Some(4);
    c.megagroup = true;
    c.title = "Super".into();
    enums::Chat::Channel(c)
}

/// pyrofork tests/test_pyromod.py: the question quotes the message in
/// every chat but private chats with users, unless told otherwise; the
/// answer is the chat's next message, with the question as its `request`.
#[tokio::test]
async fn ask_quotes_by_default_in_groups_only() {
    let serve = responder(|r: &ReceivedRequest| {
        (r.constructor_id() == functions::messages::SendMessage::CONSTRUCTOR_ID).then(|| {
            let sent: enums::Updates = types::UpdateShortSentMessage {
                out: true,
                id: 2,
                pts: 10,
                pts_count: 1,
                date: 1_700_000_000,
                media: None,
                entities: None,
                ttl_period: None,
            }
            .into();
            vec![Reply::Result(sent.to_bytes())]
        })
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("pyromod-ask");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[
                raw_user(7, "Alice", None, false),
                raw_user(8, "Bot", None, true),
            ],
            &[group(300), channel(400)],
        )
        .unwrap();
    let supergroup = -1_000_000_000_400;
    let quote = |quote| AskOptions {
        quote: Some(quote),
        ..AskOptions::default()
    };
    let reply_to = AskOptions {
        send: SendOptions {
            reply_to_message_id: Some(5),
            ..SendOptions::default()
        },
        ..AskOptions::default()
    };
    let cases = [
        (7, ChatType::Private, AskOptions::default(), None),
        (8, ChatType::Bot, AskOptions::default(), Some(1)),
        (-300, ChatType::Group, AskOptions::default(), Some(1)),
        (
            supergroup,
            ChatType::Supergroup,
            AskOptions::default(),
            Some(1),
        ),
        (7, ChatType::Private, quote(true), Some(1)),
        (7, ChatType::Private, quote(false), None),
        (7, ChatType::Private, reply_to.clone(), Some(5)),
        (supergroup, ChatType::Supergroup, quote(true), Some(1)),
        (supergroup, ChatType::Supergroup, quote(false), None),
        (supergroup, ChatType::Supergroup, reply_to.clone(), Some(5)),
    ];
    for (chat_id, kind, options, reply_to_message_id) in cases {
        let chat = Chat::new(chat_id, kind);
        let message = Message {
            id: 1,
            chat: Some(Box::new(chat.clone())),
            ..Message::default()
        };
        let before = server.requests().len();
        let asking = tokio::spawn({
            let client = client.clone();
            async move { message.ask(&client, "Name?", options).await }
        });
        let answer = Message {
            id: 3,
            chat: Some(Box::new(chat)),
            ..Message::default()
        };
        let (raw, _) = new_message(7, "");
        for _ in 0..500 {
            if asking.is_finished() {
                break;
            }
            Dispatcher::default()
                .dispatch(&client, &raw, Some(&Update::NewMessage(answer.clone())))
                .await;
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        let answer = asking.await.unwrap().unwrap();
        assert_eq!(answer.id, 3, "{kind:?}");
        assert_eq!(answer.request.as_ref().map(|r| r.id), Some(2), "{kind:?}");
        let sent: Vec<_> = server.requests()[before..]
            .iter()
            .filter(|r| r.constructor_id() == functions::messages::SendMessage::CONSTRUCTOR_ID)
            .map(|r| functions::messages::SendMessage::from_bytes(&r.body).unwrap())
            .collect();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].message, "Name?");
        let replied = match &sent[0].reply_to {
            Some(enums::InputReplyTo::InputReplyToMessage(r)) => Some(r.reply_to_msg_id),
            None => None,
            other => panic!("{other:?}"),
        };
        assert_eq!(replied, reply_to_message_id, "{chat_id} {kind:?}");
    }

    // A message without a chat can't ask.
    assert!(matches!(
        Message::default()
            .ask(&client, "Name?", AskOptions::default())
            .await,
        Err(ClientError::InvalidArgument(_))
    ));
    // The answer's timeout.
    let message = Message {
        id: 1,
        chat: Some(Box::new(Chat::new(7, ChatType::Private))),
        ..Message::default()
    };
    let options = AskOptions {
        timeout: Some(Duration::from_millis(10)),
        ..AskOptions::default()
    };
    assert!(matches!(
        message.ask(&client, "Name?", options).await,
        Err(ClientError::Timeout)
    ));
    // The answer's filter: the answers it refuses go on to the handlers.
    let options = AskOptions {
        filter: Some(Filter::new(|m: &Message| m.id == 4)),
        timeout: Some(Duration::from_secs(5)),
        ..AskOptions::default()
    };
    let asking = tokio::spawn({
        let client = client.clone();
        async move { message.ask(&client, "Name?", options).await }
    });
    let log = Log::default();
    let dispatcher = dispatcher(&log);
    let chat = Some(Box::new(Chat::new(7, ChatType::Private)));
    let (raw, _) = new_message(7, "");
    for id in [3, 4] {
        let answer = Message {
            id,
            chat: chat.clone(),
            text: Some(id.to_string()),
            ..Message::default()
        };
        for _ in 0..500 {
            if asking.is_finished() {
                break;
            }
            dispatcher
                .dispatch(&client, &raw, Some(&Update::NewMessage(answer.clone())))
                .await;
            tokio::time::sleep(Duration::from_millis(2)).await;
            if id == 3 && log.lock().unwrap().len() > 30 {
                break;
            }
        }
    }
    assert_eq!(asking.await.unwrap().unwrap().id, 4);
    let log = take(&log);
    assert!(log.iter().any(|l| l == "0:3"));
    assert!(!log.iter().any(|l| l == "0:4"));
}
