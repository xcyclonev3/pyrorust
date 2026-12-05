//! pyromod's listeners: `listen`, `ask`, `register_next_step_handler`,
//! stopping and finding them (port of pyrofork tests/test_pyromod.py's
//! listener cases and of test_handler_callbacks.py's listener case), and
//! pyrofork's Identifier matching (tests/vectors/gen_pyromod_vectors.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pyrorust::filters::Filter;
use pyrorust::types::{CallbackQuery, Chat, ChatType, ClickAlert, Identifier, Message, User};
use pyrorust::{
    Client, ClientConfig, ClientError, Dispatcher, Handler, HandlerError, ListenOptions, PeerRef,
    PyromodConfig, RawUpdate, SendOptions, Update,
};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::Value;

use common::{peer_user, raw_message, raw_user, responder, started, WorkDir};

type Log = Arc<Mutex<Vec<String>>>;

fn client() -> Client {
    Client::new(ClientConfig::new("pyromod", 1, "x"))
}

fn raw() -> RawUpdate {
    RawUpdate {
        update: types::UpdateNewMessage {
            message: raw_message(1, peer_user(7), "", false),
            pts: 1,
            pts_count: 1,
        }
        .into(),
        users: HashMap::from([(7, raw_user(7, "Alice", None, false))]),
        chats: HashMap::new(),
    }
}

fn user(id: i64, username: Option<&str>) -> User {
    User {
        id,
        username: username.map(str::to_string),
        ..User::default()
    }
}

fn message(id: i32, chat: i64, from: i64, text: &str) -> Message {
    let mut c = Chat::new(chat, ChatType::Private);
    c.username = Some("bob".into());
    Message {
        id,
        chat: Some(Box::new(c)),
        from_user: Some(user(from, Some("carol"))),
        text: Some(text.into()),
        ..Message::default()
    }
}

fn query(id: i64, chat: i64, message_id: i32, from: i64, data: &str) -> CallbackQuery {
    CallbackQuery {
        id,
        from_user: Some(user(from, None)),
        message: Some(Box::new(message(message_id, chat, 1, ""))),
        data: Some(data.as_bytes().to_vec()),
        ..CallbackQuery::default()
    }
}

fn chat(id: i64) -> Option<Vec<PeerRef>> {
    Some(vec![PeerRef::Id(id)])
}

fn options(identifier: Identifier) -> ListenOptions {
    ListenOptions {
        identifier,
        ..ListenOptions::default()
    }
}

fn in_chat(id: i64) -> ListenOptions {
    options(Identifier {
        chat_id: chat(id),
        ..Identifier::default()
    })
}

/// Message, business message and callback query handlers of groups 0 and 1
/// that log what they see.
fn dispatcher(log: &Log) -> Dispatcher {
    let mut dispatcher = Dispatcher::default();
    for group in [0, 1] {
        let l = log.clone();
        dispatcher.add_handler(
            Handler::message(
                move |_, m: Message| {
                    let l = l.clone();
                    async move {
                        l.lock()
                            .unwrap()
                            .push(format!("{group}:{}", m.text.unwrap_or_default()));
                        Ok::<(), HandlerError>(())
                    }
                },
                None,
            ),
            group,
        );
        let l = log.clone();
        dispatcher.add_handler(
            Handler::bot_business_message(
                move |_, m: Message| {
                    let l = l.clone();
                    async move {
                        l.lock()
                            .unwrap()
                            .push(format!("{group}:business {}", m.text.unwrap_or_default()));
                        Ok::<(), HandlerError>(())
                    }
                },
                None,
            ),
            group,
        );
        let l = log.clone();
        dispatcher.add_handler(
            Handler::callback_query(
                move |_, q: CallbackQuery| {
                    let l = l.clone();
                    async move {
                        let data = String::from_utf8(q.data.unwrap_or_default()).unwrap();
                        l.lock().unwrap().push(format!("{group}:{data}"));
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

async fn settle() {
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
}

async fn dispatch(client: &Client, dispatcher: &Dispatcher, update: Update) {
    dispatcher.dispatch(client, &raw(), Some(&update)).await;
}

fn listen<T: pyrorust::types::Listenable>(
    client: &Client,
    filter: Option<Filter<T>>,
    options: ListenOptions,
) -> tokio::task::JoinHandle<Result<Option<T>, ClientError>> {
    let client = client.clone();
    tokio::spawn(async move { client.listen(filter, options).await })
}

/// pyrofork tests/test_handler_callbacks.py: a matching listener gets the
/// update instead of the callback, and no later group sees it.
#[tokio::test]
async fn a_matching_listener_gets_the_update_instead_of_the_callback() {
    let client = client();
    let log = Log::default();
    let dispatcher = dispatcher(&log);

    let waiting = listen::<Message>(&client, None, in_chat(7));
    settle().await;
    assert_eq!(
        client
            .get_many_listeners_matching_with_data::<Message>(&Identifier::default())
            .len(),
        0
    );
    let update = message(3, 7, 9, "answer");
    dispatch(&client, &dispatcher, Update::NewMessage(update.clone())).await;
    assert_eq!(take(&log), Vec::<String>::new());
    assert_eq!(waiting.await.unwrap().unwrap(), Some(update));
    assert!(client
        .get_many_listeners_matching_with_identifier_pattern::<Message>(&Identifier::default())
        .is_empty());

    // Business messages too.
    let waiting = listen::<Message>(&client, None, in_chat(7));
    settle().await;
    let update = message(4, 7, 9, "business");
    dispatch(
        &client,
        &dispatcher,
        Update::BotBusinessMessage(update.clone()),
    )
    .await;
    assert_eq!(take(&log), Vec::<String>::new());
    assert_eq!(waiting.await.unwrap().unwrap(), Some(update));

    // And callback queries.
    let waiting = listen::<CallbackQuery>(&client, None, in_chat(7));
    settle().await;
    let update = query(1, 7, 3, 9, "press");
    dispatch(&client, &dispatcher, Update::CallbackQuery(update.clone())).await;
    assert_eq!(take(&log), Vec::<String>::new());
    assert_eq!(waiting.await.unwrap().unwrap(), Some(update));

    // Edited messages don't reach listeners.
    let waiting = listen::<Message>(&client, None, in_chat(7));
    settle().await;
    dispatch(
        &client,
        &dispatcher,
        Update::EditedMessage(message(3, 7, 9, "edit")),
    )
    .await;
    assert!(!waiting.is_finished());
    // Nor updates without a handler of their kind.
    let mut messages_only = Dispatcher::default();
    messages_only.add_handler(Handler::callback_query(|_, _| async { Ok(()) }, None), 0);
    dispatch(
        &client,
        &messages_only,
        Update::NewMessage(message(3, 7, 9, "x")),
    )
    .await;
    assert!(!waiting.is_finished());
    // Another chat is the handlers'.
    dispatch(
        &client,
        &dispatcher,
        Update::NewMessage(message(3, 8, 9, "other")),
    )
    .await;
    assert_eq!(take(&log), ["0:other", "1:other"]);
    waiting.abort();
}

#[tokio::test]
async fn a_listener_s_filter_leaves_the_others_to_the_handlers() {
    let client = client();
    let log = Log::default();
    let dispatcher = dispatcher(&log);
    let filter = Filter::new(|m: &Message| m.text.as_deref() == Some("yes"));
    let waiting = listen(&client, Some(filter), in_chat(7));
    settle().await;
    dispatch(
        &client,
        &dispatcher,
        Update::NewMessage(message(3, 7, 9, "no")),
    )
    .await;
    assert_eq!(take(&log), ["0:no", "1:no"]);
    // The handler's own filter refuses it: the listener still gets it.
    let mut refusing = Dispatcher::default();
    refusing.add_handler(
        Handler::message(|_, _| async { Ok(()) }, Some(Filter::new(|_| false))),
        0,
    );
    dispatch(
        &client,
        &refusing,
        Update::NewMessage(message(4, 7, 9, "yes")),
    )
    .await;
    assert_eq!(waiting.await.unwrap().unwrap().unwrap().id, 4);
}

#[tokio::test]
async fn usernames_and_message_ids_match_too() {
    let client = client();
    let log = Log::default();
    let dispatcher = dispatcher(&log);
    let by_name = listen::<Message>(
        &client,
        None,
        options(Identifier {
            chat_id: Some(vec!["bob".into()]),
            from_user_id: Some(vec!["carol".into()]),
            message_id: Some(vec![5, 6]),
            ..Identifier::default()
        }),
    );
    settle().await;
    dispatch(
        &client,
        &dispatcher,
        Update::NewMessage(message(4, 7, 9, "4")),
    )
    .await;
    dispatch(
        &client,
        &dispatcher,
        Update::NewMessage(message(6, 7, 9, "6")),
    )
    .await;
    assert_eq!(take(&log), ["0:4", "1:4"]);
    assert_eq!(by_name.await.unwrap().unwrap().unwrap().id, 6);
}

#[tokio::test]
async fn the_most_specific_listener_gets_the_update() {
    let client = client();
    let dispatcher = Dispatcher::default();
    let mut with_handler = dispatcher.clone();
    with_handler.add_handler(Handler::message(|_, _| async { Ok(()) }, None), 0);
    let chat_only = listen::<Message>(&client, None, in_chat(7));
    let chat_and_user = listen::<Message>(
        &client,
        None,
        options(Identifier {
            chat_id: chat(7),
            from_user_id: Some(vec![PeerRef::Id(9)]),
            ..Identifier::default()
        }),
    );
    settle().await;
    dispatch(
        &client,
        &with_handler,
        Update::NewMessage(message(3, 7, 9, "")),
    )
    .await;
    settle().await;
    assert!(chat_and_user.is_finished());
    assert!(!chat_only.is_finished());
    dispatch(
        &client,
        &with_handler,
        Update::NewMessage(message(4, 7, 9, "")),
    )
    .await;
    assert_eq!(chat_only.await.unwrap().unwrap().unwrap().id, 4);
}

#[tokio::test]
async fn next_step_handlers_get_the_update_once() {
    let client = client();
    let log = Log::default();
    let dispatcher = dispatcher(&log);
    let steps = Log::default();
    let s = steps.clone();
    let listener = client.register_next_step_handler(
        move |_, m: Message| {
            let s = s.clone();
            async move {
                s.lock().unwrap().push(m.text.unwrap_or_default());
                Ok(())
            }
        },
        None,
        in_chat(7),
    );
    assert!(listener.has_callback());
    assert!(!listener.has_future());
    assert!(!listener.is_waiting());
    dispatch(
        &client,
        &dispatcher,
        Update::NewMessage(message(3, 7, 9, "step")),
    )
    .await;
    dispatch(
        &client,
        &dispatcher,
        Update::NewMessage(message(4, 7, 9, "after")),
    )
    .await;
    assert_eq!(take(&steps), ["step"]);
    assert_eq!(take(&log), ["0:after", "1:after"]);

    // A failing next step is the handler's error; ContinuePropagation from
    // it lets the later groups see the update.
    let errors = Log::default();
    let e = errors.clone();
    let mut with_errors = dispatcher.clone();
    with_errors.add_handler(
        Handler::error(move |_, _, error| {
            let e = e.clone();
            async move {
                e.lock().unwrap().push(error.to_string());
                true
            }
        }),
        0,
    );
    client.register_next_step_handler(
        |_, _: Message| async { Err(HandlerError::other(ClientError::NotConnected)) },
        None,
        in_chat(7),
    );
    dispatch(
        &client,
        &with_errors,
        Update::NewMessage(message(5, 7, 9, "fails")),
    )
    .await;
    assert_eq!(take(&errors), ["client is not connected"]);
    assert_eq!(take(&log), ["1:fails"]);
    client.register_next_step_handler(
        |_, _: Message| async { Err(HandlerError::ContinuePropagation) },
        None,
        in_chat(7),
    );
    dispatch(
        &client,
        &dispatcher,
        Update::NewMessage(message(6, 7, 9, "goes on")),
    )
    .await;
    // The handler the listener took it from doesn't get it.
    assert_eq!(take(&log), ["1:goes on"]);
}

#[tokio::test]
async fn a_listen_times_out() {
    let client = client();
    let started = std::time::Instant::now();
    let mut options = in_chat(7);
    options.timeout = Some(Duration::from_millis(30));
    let result = client.listen::<Message>(None, options.clone()).await;
    assert!(
        matches!(result, Err(ClientError::ListenerTimeout(t)) if t == Duration::from_millis(30))
    );
    assert!(started.elapsed() >= Duration::from_millis(30));
    assert!(client
        .get_many_listeners_matching_with_identifier_pattern::<Message>(&Identifier::default())
        .is_empty());

    // Without exceptions: None.
    client.set_pyromod_config(PyromodConfig {
        throw_exceptions: false,
        ..PyromodConfig::default()
    });
    assert_eq!(
        client
            .listen::<Message>(None, options.clone())
            .await
            .unwrap(),
        None
    );

    // pyrofork test_plain_async_functions_as_stopped_and_timeout_handlers:
    // the handler is called, and the listen gives None.
    let calls = Log::default();
    let c = calls.clone();
    client.set_pyromod_config(PyromodConfig {
        timeout_handler: Some(Arc::new(move |identifier, listener, timeout| {
            let c = c.clone();
            Box::pin(async move {
                assert_eq!(identifier, listener.identifier);
                c.lock()
                    .unwrap()
                    .push(format!("timeout {:?} {timeout:?}", identifier.chat_id));
            })
        })),
        ..PyromodConfig::default()
    });
    assert_eq!(client.listen::<Message>(None, options).await.unwrap(), None);
    assert_eq!(take(&calls), ["timeout Some([Id(7)]) 30ms"]);
}

/// pyrofork test_stop_listener_raises_listener_stopped_in_listen.
#[tokio::test]
async fn stopping_a_listen_ends_it_with_listener_stopped() {
    let client = client();
    let waiting = listen::<Message>(&client, None, in_chat(7));
    settle().await;
    let listener = client
        .get_listener_matching_with_identifier_pattern::<Message>(&Identifier::default())
        .unwrap();
    assert!(listener.is_waiting());
    client.stop_listener(&listener).await;
    assert!(client
        .get_many_listeners_matching_with_identifier_pattern::<Message>(&Identifier::default())
        .is_empty());
    assert!(matches!(
        waiting.await.unwrap(),
        Err(ClientError::ListenerStopped)
    ));
    // Stopping it again does nothing.
    client.stop_listener(&listener).await;

    // A dropped listen no longer waits.
    let waiting = listen::<Message>(&client, None, in_chat(7));
    settle().await;
    let listener = client
        .get_listener_matching_with_identifier_pattern::<Message>(&Identifier::default())
        .unwrap();
    waiting.abort();
    assert!(waiting.await.unwrap_err().is_cancelled());
    assert!(listener.has_future());
    assert!(!listener.is_waiting());
}

/// pyrofork test_stop_listener_removes_a_next_step_listener and
/// test_stop_listener_calls_the_stopped_handler.
#[tokio::test]
async fn the_stopped_handler_is_called_for_waiting_listens_only() {
    let client = client();
    let calls = Log::default();
    let c = calls.clone();
    client.set_pyromod_config(PyromodConfig {
        stopped_handler: Some(Arc::new(move |identifier, listener| {
            let c = c.clone();
            Box::pin(async move {
                c.lock()
                    .unwrap()
                    .push(format!("{identifier:?} {:?}", listener.identifier.chat_id));
            })
        })),
        ..PyromodConfig::default()
    });
    let step =
        client.register_next_step_handler(|_, _: Message| async { Ok(()) }, None, in_chat(7));
    client.stop_listener(&step).await;
    assert!(client
        .get_many_listeners_matching_with_identifier_pattern::<Message>(&Identifier::default())
        .is_empty());
    assert!(take(&calls).is_empty());

    let waiting = listen::<Message>(&client, None, in_chat(7));
    settle().await;
    let listener = client
        .get_listener_matching_with_identifier_pattern::<Message>(&Identifier::default())
        .unwrap();
    client.stop_listener(&listener).await;
    assert_eq!(take(&calls), ["None Some([Id(7)])"]);
    // The listen goes on waiting, and is no longer listening.
    settle().await;
    assert!(!waiting.is_finished());
    assert!(listener.is_waiting());
    assert!(client
        .get_many_listeners_matching_with_identifier_pattern::<Message>(&Identifier::default())
        .is_empty());
    waiting.abort();

    // Without handler nor exceptions as well.
    client.set_pyromod_config(PyromodConfig {
        throw_exceptions: false,
        ..PyromodConfig::default()
    });
    let waiting = listen::<Message>(&client, None, in_chat(7));
    settle().await;
    client
        .stop_listening::<Message>(&Identifier::default())
        .await;
    settle().await;
    assert!(!waiting.is_finished());
    waiting.abort();
}

/// pyrofork test_stop_listening_stops_next_step_and_waiting_listeners.
#[tokio::test]
async fn stop_listening_stops_next_step_and_waiting_listeners() {
    let client = client();
    client.register_next_step_handler(|_, _: Message| async { Ok(()) }, None, in_chat(7));
    let waiting = listen::<Message>(&client, None, in_chat(7));
    settle().await;
    client.register_next_step_handler(|_, _: Message| async { Ok(()) }, None, in_chat(8));
    // Other types are left alone.
    let press = listen::<CallbackQuery>(&client, None, in_chat(7));
    let other_press = listen::<CallbackQuery>(&client, None, in_chat(8));
    settle().await;
    client
        .stop_listening::<Message>(&Identifier {
            chat_id: chat(7),
            ..Identifier::default()
        })
        .await;
    assert!(matches!(
        waiting.await.unwrap(),
        Err(ClientError::ListenerStopped)
    ));
    let left = client
        .get_many_listeners_matching_with_identifier_pattern::<Message>(&Identifier::default());
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].identifier().chat_id, chat(8));
    assert!(!press.is_finished());
    // Bound to a chat and a user.
    Chat::new(7, ChatType::Private)
        .stop_listening::<CallbackQuery>(&client, &Identifier::default())
        .await;
    assert!(matches!(
        press.await.unwrap(),
        Err(ClientError::ListenerStopped)
    ));
    // Not the presses of another chat.
    settle().await;
    assert!(!other_press.is_finished());
    other_press.abort();
    user(9, None)
        .stop_listening::<Message>(&client, &Identifier::default())
        .await;
    assert_eq!(
        client
            .get_many_listeners_matching_with_identifier_pattern::<Message>(&Identifier::default())
            .len(),
        1
    );
    let by_user = client.register_next_step_handler(
        |_, _: Message| async { Ok(()) },
        None,
        options(Identifier {
            from_user_id: Some(vec![PeerRef::Id(9)]),
            ..Identifier::default()
        }),
    );
    user(9, None)
        .stop_listening::<Message>(&client, &Identifier::default())
        .await;
    assert!(!client
        .get_many_listeners_matching_with_identifier_pattern::<Message>(&Identifier::default())
        .contains(&by_user));
}

#[tokio::test]
async fn bound_listens_of_chats_users_and_messages() {
    let client = client();
    let log = Log::default();
    let dispatcher = dispatcher(&log);
    let chat_listen = tokio::spawn({
        let client = client.clone();
        async move {
            Chat::new(7, ChatType::Private)
                .listen::<Message>(&client, None, in_chat(8))
                .await
        }
    });
    settle().await;
    dispatch(
        &client,
        &dispatcher,
        Update::NewMessage(message(3, 8, 9, "8")),
    )
    .await;
    dispatch(
        &client,
        &dispatcher,
        Update::NewMessage(message(4, 7, 9, "7")),
    )
    .await;
    assert_eq!(chat_listen.await.unwrap().unwrap().unwrap().id, 4);
    let user_listen = tokio::spawn({
        let client = client.clone();
        async move {
            user(10, None)
                .listen::<Message>(&client, None, ListenOptions::default())
                .await
        }
    });
    settle().await;
    dispatch(
        &client,
        &dispatcher,
        Update::NewMessage(message(5, 7, 9, "9")),
    )
    .await;
    dispatch(
        &client,
        &dispatcher,
        Update::NewMessage(message(6, 7, 10, "10")),
    )
    .await;
    assert_eq!(user_listen.await.unwrap().unwrap().unwrap().id, 6);
    assert_eq!(take(&log), ["0:8", "1:8", "0:9", "1:9"]);

    // wait_for_click: presses of this message, by these users.
    let clicked = tokio::spawn({
        let client = client.clone();
        async move {
            message(3, 7, 9, "")
                .wait_for_click(
                    &client,
                    Some(vec![PeerRef::Id(9)]),
                    Some(Duration::from_secs(5)),
                    None,
                    ClickAlert::Off,
                )
                .await
        }
    });
    settle().await;
    for q in [
        query(1, 7, 4, 9, "other message"),
        query(2, 8, 3, 9, "other chat"),
        query(3, 7, 3, 10, "other user"),
        query(4, 7, 3, 9, "yes"),
    ] {
        dispatch(&client, &dispatcher, Update::CallbackQuery(q)).await;
    }
    assert_eq!(clicked.await.unwrap().unwrap().unwrap().id, 4);
    assert_eq!(
        take(&log),
        [
            "0:other message",
            "1:other message",
            "0:other chat",
            "1:other chat",
            "0:other user",
            "1:other user"
        ]
    );
    assert!(matches!(
        Message::default()
            .wait_for_click(&client, None, None, None, ClickAlert::Default)
            .await,
        Err(ClientError::InvalidArgument(_))
    ));
}

/// The presses a listener's filter refuses get its alert, and go to the
/// next handler of the group (pyrofork `CallbackQueryHandler.check`).
#[tokio::test]
async fn refused_presses_get_the_listener_s_alert() {
    let serve = responder(|r: &ReceivedRequest| {
        (r.constructor_id() == functions::messages::SetBotCallbackAnswer::CONSTRUCTOR_ID)
            .then(|| vec![Reply::Result(true.to_bytes())])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("pyromod-alert");
    let client = started(&server, &dir).await;
    let log = Log::default();
    let dispatcher = dispatcher(&log);
    let answers = || -> Vec<(i64, Option<String>, bool)> {
        server
            .requests()
            .iter()
            .filter(|r| {
                r.constructor_id() == functions::messages::SetBotCallbackAnswer::CONSTRUCTOR_ID
            })
            .map(|r| {
                let a = functions::messages::SetBotCallbackAnswer::from_bytes(&r.body).unwrap();
                assert_eq!(a.cache_time, 0);
                assert!(a.url.is_none());
                (a.query_id, a.message, a.alert)
            })
            .collect()
    };
    let refuse = || {
        Some(Filter::new(|q: &CallbackQuery| {
            q.data.as_deref() == Some(b"yes".as_slice())
        }))
    };
    for (alert, text) in [
        (
            ClickAlert::Default,
            Some("[pyromod] You're not expected to click this button."),
        ),
        (ClickAlert::Text("Not you".into()), Some("Not you")),
        (ClickAlert::Text(String::new()), None),
        (ClickAlert::Off, None),
    ] {
        let before = answers().len();
        let mut options = in_chat(7);
        options.unallowed_click_alert = alert.clone();
        let waiting = listen(&client, refuse(), options);
        settle().await;
        dispatch(
            &client,
            &dispatcher,
            Update::CallbackQuery(query(11, 7, 3, 9, "no")),
        )
        .await;
        let answered: Vec<_> = answers()[before..].to_vec();
        match text {
            Some(text) => {
                // Each callback query handler (of groups 0 and 1) answers it
                // and lets the next one try, as pyrofork's.
                let answer = (11, Some(text.to_string()), false);
                assert_eq!(answered, [answer.clone(), answer], "{alert:?}");
                // The handlers don't see it.
                assert_eq!(take(&log), Vec::<String>::new(), "{alert:?}");
            }
            None => {
                assert!(answered.is_empty(), "{alert:?}");
                assert_eq!(take(&log), ["0:no", "1:no"], "{alert:?}");
            }
        }
        dispatch(
            &client,
            &dispatcher,
            Update::CallbackQuery(query(12, 7, 3, 9, "yes")),
        )
        .await;
        assert_eq!(waiting.await.unwrap().unwrap().unwrap().id, 12);
    }

    // The next handler of the group tries it too.
    let mut two = Dispatcher::default();
    for name in ["first", "second"] {
        let l = log.clone();
        two.add_handler(
            Handler::callback_query(
                move |_, _| {
                    let l = l.clone();
                    async move {
                        l.lock().unwrap().push(name.to_string());
                        Ok(())
                    }
                },
                None,
            ),
            0,
        );
    }
    let waiting = listen(&client, refuse(), in_chat(7));
    settle().await;
    let before = answers().len();
    dispatch(
        &client,
        &two,
        Update::CallbackQuery(query(13, 7, 3, 9, "no")),
    )
    .await;
    assert_eq!(take(&log), Vec::<String>::new());
    assert_eq!(answers().len(), before + 2);
    waiting.abort();

    // Not when the configuration says so.
    client.set_pyromod_config(PyromodConfig {
        unallowed_click_alert: false,
        ..PyromodConfig::default()
    });
    let before = answers().len();
    let waiting = listen(&client, refuse(), in_chat(7));
    settle().await;
    dispatch(
        &client,
        &dispatcher,
        Update::CallbackQuery(query(14, 7, 3, 9, "no")),
    )
    .await;
    assert_eq!(answers().len(), before);
    assert_eq!(take(&log), ["0:no", "1:no"]);
    waiting.abort();
    // The configured text.
    client.set_pyromod_config(PyromodConfig {
        unallowed_click_alert_text: "Hands off".into(),
        ..PyromodConfig::default()
    });
    let waiting = listen(&client, refuse(), in_chat(7));
    settle().await;
    dispatch(
        &client,
        &dispatcher,
        Update::CallbackQuery(query(15, 7, 3, 9, "no")),
    )
    .await;
    let answer = (15, Some("Hands off".to_string()), false);
    assert_eq!(answers()[before..], [answer.clone(), answer]);
    waiting.abort();
}

/// `ask`: the question, then the answer (pyrofork `Client.ask`, `Chat.ask`,
/// `User.ask`).
#[tokio::test]
async fn ask_sends_the_question_then_listens() {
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
    let dir = WorkDir::new("pyromod-listen-ask");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[
                raw_user(7, "Alice", None, false),
                raw_user(9, "Carol", None, false),
            ],
            &[],
        )
        .unwrap();
    let dispatcher = dispatcher(&Log::default());
    let sent = || -> Vec<(i64, String, Option<i32>)> {
        server
            .requests()
            .iter()
            .filter(|r| r.constructor_id() == functions::messages::SendMessage::CONSTRUCTOR_ID)
            .map(|r| {
                let q = functions::messages::SendMessage::from_bytes(&r.body).unwrap();
                let enums::InputPeer::InputPeerUser(p) = q.peer else {
                    panic!("{:?}", q.peer)
                };
                let reply = match q.reply_to {
                    Some(enums::InputReplyTo::InputReplyToMessage(r)) => Some(r.reply_to_msg_id),
                    _ => None,
                };
                (p.user_id, q.message, reply)
            })
            .collect()
    };
    async fn answer(
        client: &Client,
        dispatcher: &Dispatcher,
        m: Message,
        done: impl Fn() -> bool,
        rounds: usize,
    ) {
        for _ in 0..rounds {
            if done() {
                return;
            }
            dispatch(client, dispatcher, Update::NewMessage(m.clone())).await;
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }

    let asking = tokio::spawn({
        let client = client.clone();
        async move {
            let send = SendOptions {
                reply_to_message_id: Some(1),
                ..SendOptions::default()
            };
            client
                .ask::<Message>(7, "Name?", None, ListenOptions::default(), send)
                .await
        }
    });
    answer(
        &client,
        &dispatcher,
        message(3, 7, 9, "Ann"),
        || asking.is_finished(),
        500,
    )
    .await;
    let asked = asking.await.unwrap().unwrap().unwrap();
    assert_eq!(asked.response.id, 3);
    assert_eq!(asked.sent_message.unwrap().id, 2);
    assert_eq!(sent(), [(7, "Name?".to_string(), Some(1))]);

    // No text: nothing is sent. The chats of the options are listened to.
    let asking = tokio::spawn({
        let client = client.clone();
        async move {
            client
                .ask::<Message>(7, "", None, in_chat(8), SendOptions::default())
                .await
        }
    });
    answer(
        &client,
        &dispatcher,
        message(4, 8, 9, ""),
        || asking.is_finished(),
        500,
    )
    .await;
    let asked = asking.await.unwrap().unwrap().unwrap();
    assert_eq!((asked.response.id, asked.sent_message), (4, None));
    assert_eq!(sent().len(), 1);

    // Bound to a chat (its own chat only) and to a user (in the chat with
    // them, from them).
    let asking = tokio::spawn({
        let client = client.clone();
        async move {
            Chat::new(7, ChatType::Private)
                .ask::<Message>(&client, "Chat?", None, in_chat(8), SendOptions::default())
                .await
        }
    });
    answer(
        &client,
        &dispatcher,
        message(5, 8, 9, ""),
        || asking.is_finished(),
        25,
    )
    .await;
    assert!(!asking.is_finished());
    answer(
        &client,
        &dispatcher,
        message(6, 7, 9, ""),
        || asking.is_finished(),
        500,
    )
    .await;
    assert_eq!(asking.await.unwrap().unwrap().unwrap().response.id, 6);
    let asking = tokio::spawn({
        let client = client.clone();
        async move {
            user(9, None)
                .ask::<Message>(&client, "User?", None, in_chat(8), SendOptions::default())
                .await
        }
    });
    answer(
        &client,
        &dispatcher,
        message(7, 9, 10, ""),
        || asking.is_finished(),
        25,
    )
    .await;
    assert!(!asking.is_finished());
    answer(
        &client,
        &dispatcher,
        message(8, 9, 9, ""),
        || asking.is_finished(),
        500,
    )
    .await;
    assert_eq!(asking.await.unwrap().unwrap().unwrap().response.id, 8);
    assert_eq!(
        sent()[1..],
        [
            (7, "Chat?".to_string(), None),
            (9, "User?".to_string(), None)
        ]
    );

    // A timeout without exceptions: None.
    client.set_pyromod_config(PyromodConfig {
        throw_exceptions: false,
        ..PyromodConfig::default()
    });
    let mut options = in_chat(7);
    options.timeout = Some(Duration::from_millis(10));
    assert_eq!(
        client
            .ask::<Message>(7, "Late?", None, options, SendOptions::default())
            .await
            .unwrap(),
        None
    );
}

fn peers(value: &Value) -> Option<Vec<PeerRef>> {
    let one = |v: &Value| match v {
        Value::Number(n) => Some(PeerRef::Id(n.as_i64().unwrap())),
        Value::String(s) => Some(PeerRef::Name(s.clone())),
        Value::Null => None,
        other => panic!("{other}"),
    };
    match value {
        Value::Null => None,
        Value::Array(list) => Some(list.iter().filter_map(one).collect()),
        v => Some(one(v).into_iter().collect()),
    }
}

/// pyrofork's identifiers as pyrorust's: a value is a list of one, `None`
/// in an update's list (no username) is left out.
fn identifier(value: &Value) -> Identifier {
    let field = |name: &str| value.get(name).unwrap_or(&Value::Null);
    let strings = |v: &Value| match v {
        Value::Null => None,
        Value::Array(list) => Some(
            list.iter()
                .map(|s| s.as_str().unwrap().to_string())
                .collect(),
        ),
        v => Some(vec![v.as_str().unwrap().to_string()]),
    };
    let ints = |v: &Value| match v {
        Value::Null => None,
        Value::Array(list) => Some(list.iter().map(|n| n.as_i64().unwrap() as i32).collect()),
        v => Some(vec![v.as_i64().unwrap() as i32]),
    };
    Identifier {
        inline_message_id: strings(field("inline_message_id")),
        chat_id: peers(field("chat_id")),
        message_id: ints(field("message_id")),
        from_user_id: peers(field("from_user_id")),
    }
}

#[test]
fn identifiers_match_as_pyrofork_s() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_pyromod.json")).unwrap();
    let cases = vectors["matches"].as_array().unwrap();
    assert_eq!(cases.len(), 450);
    for case in cases {
        let (pattern, data) = (identifier(&case[0]), identifier(&case[1]));
        assert_eq!(pattern.matches(&data), case[2].as_bool().unwrap(), "{case}");
        assert_eq!(
            pattern.count_populated() as u64,
            case[3].as_u64().unwrap(),
            "{case}"
        );
    }
}

#[tokio::test]
async fn the_listener_chosen_is_pyrofork_s() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_pyromod.json")).unwrap();
    let client = client();
    let listeners: Vec<_> = vectors["listeners"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            client.register_next_step_handler(
                |_, _: Message| async { Ok(()) },
                None,
                options(identifier(l)),
            )
        })
        .collect();
    let index =
        |l: &pyrorust::types::Listener<Message>| listeners.iter().position(|x| x == l).unwrap();
    let choices = vectors["choices"].as_array().unwrap();
    assert_eq!(choices.len(), 11);
    for choice in choices {
        let id = identifier(&choice[1]);
        let (one, many) = if choice[0] == "data" {
            (
                client.get_listener_matching_with_data::<Message>(&id),
                client.get_many_listeners_matching_with_data::<Message>(&id),
            )
        } else {
            (
                client.get_listener_matching_with_identifier_pattern::<Message>(&id),
                client.get_many_listeners_matching_with_identifier_pattern::<Message>(&id),
            )
        };
        assert_eq!(
            one.as_ref().map(index).map(|i| i as u64),
            choice[2].as_u64(),
            "{choice}"
        );
        let many: Vec<u64> = many.iter().map(index).map(|i| i as u64).collect();
        let want: Vec<u64> = choice[3]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_u64().unwrap())
            .collect();
        assert_eq!(many, want, "{choice}");
    }
    // remove_listener removes that one only.
    client.remove_listener(&listeners[1]);
    let left = client
        .get_many_listeners_matching_with_identifier_pattern::<Message>(&Identifier::default());
    assert_eq!(left.len(), 6);
    assert!(!left.contains(&listeners[1]));
    client.remove_listener(&listeners[1]);
    assert_eq!(
        client
            .get_many_listeners_matching_with_identifier_pattern::<Message>(&Identifier::default())
            .len(),
        6
    );
}

#[test]
fn identifier_of_updates() {
    let m = message(3, 7, 9, "");
    assert_eq!(
        Identifier::from_message(&m),
        Identifier {
            inline_message_id: None,
            chat_id: Some(vec![PeerRef::Id(7), PeerRef::Name("bob".into())]),
            message_id: Some(vec![3]),
            from_user_id: Some(vec![PeerRef::Id(9), PeerRef::Name("carol".into())]),
        }
    );
    assert_eq!(
        Identifier::from_message(&Message::default()),
        Identifier {
            inline_message_id: None,
            chat_id: Some(vec![]),
            message_id: Some(vec![0]),
            from_user_id: Some(vec![]),
        }
    );
    let q = query(1, 7, 3, 9, "");
    assert_eq!(
        Identifier::from_callback_query(&q),
        Identifier {
            inline_message_id: None,
            chat_id: Some(vec![PeerRef::Id(7), PeerRef::Name("bob".into())]),
            message_id: Some(vec![3]),
            from_user_id: Some(vec![PeerRef::Id(9)]),
        }
    );
    let inline = CallbackQuery {
        inline_message_id: Some("AAA".into()),
        ..CallbackQuery::default()
    };
    assert_eq!(
        Identifier::from_callback_query(&inline),
        Identifier {
            inline_message_id: Some(vec!["AAA".into()]),
            chat_id: None,
            message_id: None,
            from_user_id: Some(vec![]),
        }
    );
}
