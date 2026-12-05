//! The dispatcher's propagation rules (port of the propagation part of
//! pyrofork tests/test_handler_callbacks.py, and of pyrogram/dispatcher.py's
//! `_dispatch_to_handlers`: typed and raw handlers share one pass).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use pyrorust::filters;
use pyrorust::{
    Client, ClientConfig, Dispatcher, Handler, HandlerError, RawUpdate, SharedError, Update,
};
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

#[derive(Debug)]
struct Boom;

impl std::fmt::Display for Boom {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("boom")
    }
}

impl std::error::Error for Boom {}

fn boom() -> Result<(), HandlerError> {
    Err(HandlerError::other(Boom))
}

fn error_handler(log: &Log, name: &'static str, handles: bool) -> Handler {
    let log = log.clone();
    Handler::error(move |_client, update: Update, error: SharedError| {
        let log = log.clone();
        async move {
            assert!(matches!(update, Update::NewMessage(_)));
            // pyrofork's exceptions=... check: a downcast here.
            assert!(error.downcast_ref::<Boom>().is_some());
            log.lock().unwrap().push(name);
            handles
        }
    })
}

/// pyrofork _handle_exception: error handlers in order until one handles the error.
#[tokio::test]
async fn errors_go_to_the_error_handlers_in_order() {
    let log = Log::default();
    let mut d = Dispatcher::default();
    d.add_handler(message(&log, "fails", boom), 0);
    d.add_handler(message(&log, "group 1", ok), 1);
    d.add_handler(error_handler(&log, "not mine", false), 0);
    d.add_handler(error_handler(&log, "mine", true), 7);
    d.add_handler(error_handler(&log, "never", true), 0);
    assert_eq!(d.len(), 2, "error handlers are in no group");
    run(&d, &message_update("hi")).await;
    assert_eq!(taken(&log), ["fails", "not mine", "mine", "group 1"]);
}

/// pyrofork: errors of raw handlers for updates without a parser are only logged.
#[tokio::test]
async fn raw_only_updates_do_not_reach_error_handlers() {
    let log = Log::default();
    let mut d = Dispatcher::default();
    d.add_handler(raw(&log, "raw fails", boom), 0);
    d.add_handler(raw(&log, "same group", ok), 0);
    d.add_handler(raw(&log, "next group", ok), 1);
    d.add_handler(error_handler(&log, "error handler", true), 0);
    let other = RawUpdate {
        update: enums::Update::UpdateConfig,
        users: HashMap::new(),
        chats: HashMap::new(),
    };
    run(&d, &other).await;
    assert_eq!(taken(&log), ["raw fails", "next group"]);
}

/// pyrofork Dispatcher.stop(): handlers and error handlers go, the disconnect handler stays.
#[test]
fn reset_keeps_only_the_disconnect_handler() {
    let log = Log::default();
    let mut d = Dispatcher::default();
    d.add_handler(message(&log, "m", ok), 0);
    d.add_handler(error_handler(&log, "e", true), 0);
    d.add_handler(Handler::disconnect(|_client| async {}), 0);
    d.reset();
    assert!(d.is_empty());
    let shown = format!("{d:?}");
    assert!(
        shown.contains("error_handlers: 0") && shown.contains("disconnect: true"),
        "{shown}"
    );
}

#[tokio::test]
async fn user_status_updates_reach_user_status_handlers() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    let mut d = Dispatcher::default();
    d.add_handler(
        Handler::user_status(
            move |_client, user| {
                let sink = sink.clone();
                async move {
                    sink.lock().unwrap().push(user.id);
                    Ok(())
                }
            },
            Some(pyrorust::filters::Filter::new(
                |u: &pyrorust::types::User| u.id != 13,
            )),
        ),
        0,
    );
    for id in [12, 13] {
        let raw = RawUpdate {
            update: types::UpdateUserStatus {
                user_id: id,
                status: types::UserStatusRecently { by_me: false }.into(),
            }
            .into(),
            users: HashMap::new(),
            chats: HashMap::new(),
        };
        run(&d, &raw).await;
    }
    assert_eq!(*seen.lock().unwrap(), [12]);
}

fn ephemeral_update(update: enums::Update) -> RawUpdate {
    RawUpdate {
        update,
        users: HashMap::from([(99, raw_user(99, "Sender", None, false))]),
        chats: HashMap::new(),
    }
}

fn raw_ephemeral(id: i32, welcome_template: bool) -> enums::EphemeralMessage {
    types::EphemeralMessage {
        out: false,
        welcome_template,
        invert_media: false,
        noforwards: false,
        id,
        from_id: types::PeerUser { user_id: 99 }.into(),
        peer_id: Some(types::PeerChannel { channel_id: 123 }.into()),
        receiver_id: 7,
        top_msg_id: None,
        date: 1_700_000_000,
        message: "only for you".into(),
        entities: None,
        media: None,
        reply_markup: None,
        reply_to: None,
        rich_message: None,
        chat_instance: None,
        anchor_msg_id: None,
    }
    .into()
}

/// pyrofork test_ephemeral_message_updates and
/// test_deleted_ephemeral_messages_filters: new and edited ephemeral
/// messages reach their handlers (welcome templates don't), and a deleted
/// ephemeral messages handler runs when one of the messages passes its
/// filter.
#[tokio::test]
async fn ephemeral_messages_reach_their_handlers() {
    let log: Log = Arc::default();
    let mut d = Dispatcher::default();
    let named = |name: &'static str| {
        let log = log.clone();
        move |_client: Client, m: pyrorust::types::EphemeralMessage| {
            let log = log.clone();
            async move {
                assert_eq!(m.text.as_deref(), Some("only for you"));
                log.lock().unwrap().push(name);
                Ok(())
            }
        }
    };
    let chat = -1_000_000_000_123;
    d.add_handler(
        Handler::ephemeral_message(named("from 7"), Some(filters::ephemeral::user([7]))),
        0,
    );
    d.add_handler(
        Handler::ephemeral_message(named("new"), Some(filters::ephemeral::chat([chat]))),
        0,
    );
    d.add_handler(Handler::edited_ephemeral_message(named("edited"), None), 1);
    for (filter, name) in [(-1001, "deleted elsewhere"), (chat, "deleted here")] {
        let log = log.clone();
        d.add_handler(
            Handler::deleted_ephemeral_messages(
                move |_client, messages| {
                    let log = log.clone();
                    async move {
                        assert_eq!(messages.len(), 2);
                        log.lock().unwrap().push(name);
                        Ok(())
                    }
                },
                Some(filters::ephemeral::chat([filter])),
            ),
            2,
        );
    }
    let new = |id, template| {
        ephemeral_update(
            types::UpdateNewEphemeralMessage {
                message: raw_ephemeral(id, template),
            }
            .into(),
        )
    };
    run(&d, &new(5, false)).await;
    run(&d, &new(6, true)).await;
    run(
        &d,
        &ephemeral_update(
            types::UpdateEditEphemeralMessage {
                message: raw_ephemeral(5, false),
            }
            .into(),
        ),
    )
    .await;
    run(
        &d,
        &ephemeral_update(
            types::UpdateDeleteEphemeralMessages {
                peer: types::PeerChannel { channel_id: 123 }.into(),
                ids: vec![5, 6],
            }
            .into(),
        ),
    )
    .await;
    assert_eq!(taken(&log), ["new", "edited", "deleted here"]);
    // Filters of the other kinds.
    let m = match Update::parse(&new(5, false)) {
        Some(Update::EphemeralMessage(m)) => m,
        other => panic!("{other:?}"),
    };
    assert!(filters::ephemeral::user([99]).check(&m));
    assert!(!filters::ephemeral::user([7]).check(&m));
    assert!(filters::ephemeral::text().check(&m));
}

/// pyrofork test_feature_updates `test_typing_updates_still_reach_raw_handlers`:
/// a typing action that's no pending message nor stopped draft still goes
/// to the raw handlers.
#[tokio::test]
async fn typing_updates_still_reach_raw_handlers() {
    let log = Log::default();
    let mut d = Dispatcher::default();
    d.add_handler(raw(&log, "raw", ok), 0);
    let update = RawUpdate {
        update: types::UpdateUserTyping {
            user_id: 99,
            top_msg_id: None,
            action: types::SendMessageTypingAction {}.into(),
        }
        .into(),
        users: HashMap::new(),
        chats: HashMap::new(),
    };
    assert!(Update::parse(&update).is_none());
    run(&d, &update).await;
    assert_eq!(taken(&log), ["raw"]);
}
