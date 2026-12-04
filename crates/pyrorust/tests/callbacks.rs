//! Callback queries: parsing (with their message), handlers, filters,
//! answers. Ports the callback-query cases of pyrofork's
//! tests/test_update_reads.py and the CallbackQueryHandler propagation of
//! tests/test_handler_callbacks.py.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::{Arc, Mutex};

use pyrorust::filters::{self, Filter};
use pyrorust::types::{pack_inline_message_id, unpack_inline_message_id, CallbackQuery};
use pyrorust::utils::get_channel_id;
use pyrorust::{AnswerCallbackOptions, Client, Handler, HandlerError};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

use common::{golden, next, raw_user, responder, sent, started, WorkDir};

const CHANNEL_ID: i64 = 123;
const USER_ID: i64 = 7;

fn forum() -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = CHANNEL_ID;
    c.access_hash = Some(1);
    c.title = "t".into();
    c.megagroup = true;
    enums::Chat::Channel(c)
}

fn in_channel() -> enums::Peer {
    types::PeerChannel {
        channel_id: CHANNEL_ID,
    }
    .into()
}

fn answer(message: enums::Message) -> Vec<u8> {
    let a: enums::messages::Messages = types::messages::ChannelMessages {
        inexact: false,
        pts: 1,
        count: 1,
        offset_id_offset: None,
        messages: vec![message],
        topics: vec![],
        chats: vec![forum()],
        users: vec![raw_user(USER_ID, "u", None, false)],
    }
    .into();
    a.to_bytes()
}

/// A started client whose channel reads get `read()`, with a callback handler.
async fn client(
    read: impl Fn() -> Reply + Send + Sync + 'static,
) -> (
    Client,
    FakeServer,
    WorkDir,
    tokio::sync::mpsc::UnboundedReceiver<CallbackQuery>,
) {
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r| match r.constructor_id() {
            functions::channels::GetMessages::CONSTRUCTOR_ID => Some(vec![read()]),
            functions::messages::SetBotCallbackAnswer::CONSTRUCTOR_ID => {
                Some(vec![Reply::Result(true.to_bytes())])
            }
            _ => None,
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("callbacks");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(USER_ID, "u", None, false)], &[forum()])
        .unwrap();
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    client.add_handler(
        Handler::callback_query(
            move |_client, query| {
                let tx = tx.clone();
                async move {
                    let _ = tx.send(query);
                    Ok(())
                }
            },
            None,
        ),
        0,
    );
    (client, server, dir, rx)
}

fn push_query(server: &FakeServer, msg_id: i32) {
    let update: enums::Updates = types::Updates {
        updates: vec![types::UpdateBotCallbackQuery {
            query_id: 1,
            user_id: USER_ID,
            peer: in_channel(),
            msg_id,
            chat_instance: 5,
            data: Some(b"d".to_vec()),
            game_short_name: None,
        }
        .into()],
        users: vec![raw_user(USER_ID, "u", None, false)],
        chats: vec![forum()],
        date: 1,
        seq: 0,
    }
    .into();
    assert!(server.push(Reply::Body(update.to_bytes())));
}

#[tokio::test]
async fn a_callback_query_reads_its_message() {
    let (client, server, _dir, mut rx) =
        client(|| Reply::Result(answer(common::raw_message(1, in_channel(), "menu", true)))).await;
    push_query(&server, 1);
    let q = next(&mut rx).await;
    assert_eq!(
        (q.id, q.chat_instance, q.data_str()),
        (1, Some(5), Some("d"))
    );
    assert_eq!(q.from_user.map(|u| u.id), Some(USER_ID));
    let m = q.message.unwrap();
    assert_eq!((m.id, m.text.as_deref()), (1, Some("menu")));
    assert_eq!(m.chat.map(|c| c.id), Some(get_channel_id(CHANNEL_ID)));
    client.stop().await;
}

/// test_a_callback_query_is_not_lost_when_its_message_cant_be_read.
#[tokio::test]
async fn a_callback_query_is_not_lost_when_its_message_cant_be_read() {
    let (client, server, _dir, mut rx) =
        client(|| Reply::Error(420, "FLOOD_WAIT_3600".into())).await;
    push_query(&server, 1);
    let q = next(&mut rx).await;
    assert_eq!(q.data_str(), Some("d"));
    let m = q.message.unwrap();
    assert_eq!(
        (m.id, m.chat.map(|c| c.id)),
        (1, Some(get_channel_id(CHANNEL_ID)))
    );
    assert!(!m.empty, "not read: not known to be empty");
    client.stop().await;
}

/// test_a_callback_query_message_telegram_says_is_empty_keeps_its_chat.
#[tokio::test]
async fn an_empty_callback_message_keeps_its_chat() {
    let (client, server, _dir, mut rx) = client(|| {
        Reply::Result(answer(
            types::MessageEmpty {
                id: 1,
                peer_id: None,
            }
            .into(),
        ))
    })
    .await;
    push_query(&server, 1);
    let m = next(&mut rx).await.message.unwrap();
    assert!(m.empty && m.id == 1);
    let chat = m.chat.unwrap();
    assert_eq!(
        (chat.id, chat.title.as_deref()),
        (get_channel_id(CHANNEL_ID), Some("t"))
    );
    client.stop().await;
}

#[tokio::test]
async fn cached_messages_are_not_read_again() {
    let reads = Arc::new(Mutex::new(0));
    let count = reads.clone();
    let (client, server, _dir, mut rx) = client(move || {
        *count.lock().unwrap() += 1;
        Reply::Result(answer(common::raw_message(1, in_channel(), "menu", true)))
    })
    .await;
    push_query(&server, 1);
    next(&mut rx).await;
    push_query(&server, 1);
    assert_eq!(
        next(&mut rx).await.message.unwrap().text.as_deref(),
        Some("menu")
    );
    assert_eq!(*reads.lock().unwrap(), 1);
    client.stop().await;
}

#[tokio::test]
async fn answers_set_the_bot_callback_answer() {
    let (client, server, _dir, _rx) = client(|| Reply::Close).await;
    let answered = client
        .answer_callback_query(
            77,
            AnswerCallbackOptions {
                text: Some("done".into()),
                show_alert: true,
                cache_time: 5,
                ..AnswerCallbackOptions::default()
            },
        )
        .await
        .unwrap();
    assert!(answered);
    let sent: Vec<functions::messages::SetBotCallbackAnswer> = sent(&server);
    assert_eq!(sent[0].query_id, 77);
    assert_eq!(sent[0].message.as_deref(), Some("done"));
    assert!(sent[0].alert && sent[0].url.is_none() && sent[0].cache_time == 5);
    client.stop().await;
}

/// Inline messages: the id is pyrofork's packed form.
#[test]
fn inline_message_ids_are_packed_like_pyrofork() {
    let v1: enums::InputBotInlineMessageID = types::InputBotInlineMessageID {
        dc_id: 2,
        id: -1234567890123,
        access_hash: 987654321,
    }
    .into();
    let v64: enums::InputBotInlineMessageID = types::InputBotInlineMessageID64 {
        dc_id: 4,
        owner_id: -1001234567890,
        id: 42,
        access_hash: -5,
    }
    .into();
    assert_eq!(pack_inline_message_id(&v1), "AgAAADX7BI7g_v__sWjeOgAAAAA");
    assert_eq!(
        pack_inline_message_id(&v64),
        "BAAAAC7txOEW____KgAAAPv_________"
    );
    assert_eq!(
        unpack_inline_message_id("AgAAADX7BI7g_v__sWjeOgAAAAA"),
        Some(v1)
    );
    assert_eq!(
        unpack_inline_message_id("BAAAAC7txOEW____KgAAAPv_________"),
        Some(v64)
    );
    assert_eq!(unpack_inline_message_id("short"), None);
}

#[test]
fn callback_filters() {
    let q = CallbackQuery {
        data: Some(b"page:2".to_vec()),
        from_user: Some(pyrorust::types::User {
            id: 7,
            ..Default::default()
        }),
        ..CallbackQuery::default()
    };
    assert!(filters::callback::regex(r"^page:(\d+)$").unwrap().check(&q));
    assert!(!filters::callback::regex(r"^menu").unwrap().check(&q));
    assert!(filters::callback::data("page:2").check(&q));
    assert!(filters::callback::user([7]).check(&q) && !filters::callback::user([8]).check(&q));
    assert!(!filters::callback::chat([1]).check(&q));
    let both: Filter<CallbackQuery> = filters::callback::user([7]) & !filters::callback::data("x");
    assert!(both.check(&q));
    // Binary data is not text: regex filters skip it.
    let binary = CallbackQuery {
        data: Some(vec![0xff]),
        ..CallbackQuery::default()
    };
    assert!(!filters::callback::regex(".*").unwrap().check(&binary));
}

/// test_handler_callbacks.py: CallbackQueryHandler follows the same propagation.
#[tokio::test]
async fn callback_handlers_propagate_like_message_handlers() {
    use std::collections::HashMap;
    let log = Arc::new(Mutex::new(Vec::new()));
    let handler = |name: &'static str, end: fn() -> Result<(), HandlerError>, filter| {
        let log = log.clone();
        Handler::callback_query(
            move |_c, _q| {
                let log = log.clone();
                async move {
                    log.lock().unwrap().push(name);
                    end()
                }
            },
            filter,
        )
    };
    let mut d = pyrorust::Dispatcher::default();
    d.add_handler(
        handler("not mine", || Ok(()), Some(filters::callback::data("x"))),
        0,
    );
    d.add_handler(
        handler("continue", || Err(HandlerError::ContinuePropagation), None),
        0,
    );
    d.add_handler(handler("next", || Ok(()), None), 0);
    d.add_handler(
        handler("stop", || Err(HandlerError::StopPropagation), None),
        1,
    );
    d.add_handler(handler("never", || Ok(()), None), 2);
    let raw = pyrorust::RawUpdate {
        update: types::UpdateInlineBotCallbackQuery {
            query_id: 1,
            user_id: 7,
            msg_id: types::InputBotInlineMessageID {
                dc_id: 2,
                id: 1,
                access_hash: 2,
            }
            .into(),
            chat_instance: 3,
            data: Some(b"d".to_vec()),
            game_short_name: None,
        }
        .into(),
        users: HashMap::new(),
        chats: HashMap::new(),
    };
    let parsed = pyrorust::Update::parse(&raw);
    assert!(
        matches!(&parsed, Some(pyrorust::Update::CallbackQuery(q)) if q.inline_message_id.is_some())
    );
    let client = Client::new(pyrorust::ClientConfig::new("cb", 1, "x"));
    d.dispatch(&client, &raw, parsed.as_ref()).await;
    assert_eq!(*log.lock().unwrap(), ["continue", "next", "stop"]);
}
