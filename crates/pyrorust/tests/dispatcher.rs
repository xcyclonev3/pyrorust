//! The dispatcher's propagation rules (port of the propagation part of
//! pyrofork tests/test_handler_callbacks.py, and of pyrogram/dispatcher.py's
//! `_dispatch_to_handlers`: typed and raw handlers share one pass).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use pyrorust::filters;
use pyrorust::{Client, ClientConfig, Dispatcher, Handler, HandlerError, RawUpdate, Update};
use pyrorust_tl::{enums, types};

use common::{peer_user, raw_message, raw_user};

type Log = Arc<Mutex<Vec<&'static str>>>;

fn message_update(text: &str) -> RawUpdate {
    RawUpdate {
        update: types::UpdateNewMessage {
            message: raw_message(1, peer_user(42), text, false),
            pts: 1,
            pts_count: 1,
        }
        .into(),
        users: HashMap::from([(42, raw_user(42, "Alice", None, false))]),
        chats: HashMap::new(),
    }
}

fn message(log: &Log, name: &'static str, end: fn() -> Result<(), HandlerError>) -> Handler {
    filtered(log, name, end, None)
}

fn filtered(
    log: &Log,
    name: &'static str,
    end: fn() -> Result<(), HandlerError>,
    filter: Option<filters::Filter>,
) -> Handler {
    let log = log.clone();
    Handler::message(
        move |_client, _message| {
            let log = log.clone();
            async move {
                log.lock().unwrap().push(name);
                end()
            }
        },
        filter,
    )
}

fn raw(log: &Log, name: &'static str, end: fn() -> Result<(), HandlerError>) -> Handler {
    let log = log.clone();
    Handler::raw_update(move |_client, _update| {
        let log = log.clone();
        async move {
            log.lock().unwrap().push(name);
            end()
        }
    })
}

fn ok() -> Result<(), HandlerError> {
    Ok(())
}

fn stop() -> Result<(), HandlerError> {
    Err(HandlerError::StopPropagation)
}

fn go_on() -> Result<(), HandlerError> {
    Err(HandlerError::ContinuePropagation)
}

fn fail() -> Result<(), HandlerError> {
    Err(HandlerError::other(std::io::Error::other("boom")))
}

async fn run(dispatcher: &Dispatcher, update: &RawUpdate) {
    let client = Client::new(ClientConfig::new("dispatcher", 1, "x"));
    let parsed = Update::parse(update);
    dispatcher.dispatch(&client, update, parsed.as_ref()).await;
}

fn taken(log: &Log) -> Vec<&'static str> {
    std::mem::take(&mut *log.lock().unwrap())
}

#[tokio::test]
async fn groups_run_in_ascending_order_with_one_handler_each() {
    let log = Log::default();
    let mut d = Dispatcher::default();
    d.add_handler(message(&log, "1a", ok), 1);
    d.add_handler(message(&log, "1b", ok), 1);
    d.add_handler(message(&log, "-5", ok), -5);
    d.add_handler(message(&log, "0", ok), 0);
    assert_eq!(d.len(), 4);
    run(&d, &message_update("hi")).await;
    assert_eq!(taken(&log), ["-5", "0", "1a"]);
}

#[tokio::test]
async fn continue_propagation_lets_the_next_handler_of_the_group_run() {
    let log = Log::default();
    let mut d = Dispatcher::default();
    d.add_handler(message(&log, "continue", go_on), 0);
    d.add_handler(message(&log, "next", ok), 0);
    d.add_handler(message(&log, "after", ok), 0);
    d.add_handler(message(&log, "group 1", ok), 1);
    run(&d, &message_update("hi")).await;
    assert_eq!(taken(&log), ["continue", "next", "group 1"]);
}

#[tokio::test]
async fn stop_propagation_skips_the_later_groups() {
    let log = Log::default();
    let mut d = Dispatcher::default();
    d.add_handler(message(&log, "stop", stop), 0);
    d.add_handler(message(&log, "same group", ok), 0);
    d.add_handler(message(&log, "group 1", ok), 1);
    d.add_handler(raw(&log, "raw group 2", ok), 2);
    run(&d, &message_update("hi")).await;
    assert_eq!(taken(&log), ["stop"]);
}

#[tokio::test]
async fn a_failing_handler_counts_as_having_handled_the_update() {
    let log = Log::default();
    let mut d = Dispatcher::default();
    d.add_handler(message(&log, "fails", fail), 0);
    d.add_handler(message(&log, "same group", ok), 0);
    d.add_handler(message(&log, "group 1", ok), 1);
    run(&d, &message_update("hi")).await;
    assert_eq!(taken(&log), ["fails", "group 1"]);
}

#[tokio::test]
async fn filters_choose_the_handler_of_a_group() {
    let log = Log::default();
    let mut d = Dispatcher::default();
    let start = filters::command(&["start"], filters::CommandOptions::default());
    d.add_handler(filtered(&log, "start", ok, Some(start)), 0);
    d.add_handler(filtered(&log, "any text", ok, Some(filters::text())), 0);
    run(&d, &message_update("/start")).await;
    run(&d, &message_update("hello")).await;
    assert_eq!(taken(&log), ["start", "any text"]);
}

/// pyrofork offers the parsed and the raw update in one pass: in a group, a
/// typed handler that handles the update keeps the raw handlers after it out.
#[tokio::test]
async fn typed_and_raw_handlers_share_the_groups() {
    let log = Log::default();
    let mut d = Dispatcher::default();
    d.add_handler(message(&log, "message", ok), 0);
    d.add_handler(raw(&log, "raw 0", ok), 0);
    d.add_handler(raw(&log, "raw 1", ok), 1);
    run(&d, &message_update("hi")).await;
    assert_eq!(taken(&log), ["message", "raw 1"]);

    // An update with no parser only reaches raw handlers.
    let other = RawUpdate {
        update: enums::Update::UpdateConfig,
        users: HashMap::new(),
        chats: HashMap::new(),
    };
    assert_eq!(Update::parse(&other), None);
    run(&d, &other).await;
    assert_eq!(taken(&log), ["raw 0", "raw 1"]);
}

#[tokio::test]
async fn deleted_messages_carry_the_channel() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut d = Dispatcher::default();
    let sink = seen.clone();
    d.add_handler(
        Handler::deleted_messages(move |_client, deleted| {
            let sink = sink.clone();
            async move {
                sink.lock().unwrap().push(deleted);
                Ok(())
            }
        }),
        0,
    );
    let private = RawUpdate {
        update: types::UpdateDeleteMessages {
            messages: vec![1, 2],
            pts: 3,
            pts_count: 2,
        }
        .into(),
        users: HashMap::new(),
        chats: HashMap::new(),
    };
    let channel = RawUpdate {
        update: types::UpdateDeleteChannelMessages {
            channel_id: 1234,
            messages: vec![5],
            pts: 3,
            pts_count: 1,
        }
        .into(),
        users: HashMap::new(),
        chats: HashMap::new(),
    };
    run(&d, &private).await;
    run(&d, &channel).await;
    assert_eq!(
        *seen.lock().unwrap(),
        [(vec![1, 2], None), (vec![5], Some(-1_000_000_001_234))]
    );
}

#[test]
fn edited_messages_parse_as_edits() {
    let raw = RawUpdate {
        update: types::UpdateEditMessage {
            message: raw_message(9, peer_user(42), "edited", false),
            pts: 1,
            pts_count: 1,
        }
        .into(),
        users: HashMap::new(),
        chats: HashMap::new(),
    };
    match Update::parse(&raw) {
        Some(Update::EditedMessage(m)) => {
            assert_eq!(m.id, 9);
            assert_eq!(m.text.as_deref(), Some("edited"));
        }
        other => panic!("{other:?}"),
    }
}
