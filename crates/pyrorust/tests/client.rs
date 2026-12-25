//! The client against the fake server: start (session file, bot login, DC
//! migration), get_me, peers, send/edit/delete messages and updates reaching
//! handlers. pyrofork has no offline client tests for these paths; they are
//! written from the behaviour of pyrogram/client.py and pyrogram/methods.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use pyrorust::filters::{self, CommandOptions};
use pyrorust::parser::ParseMode;
use pyrorust::types::MessageEntityType;
use pyrorust::{Client, ClientConfig, ClientError, Handler, HandlerError, RawUpdate, SendOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{test_auth_key, FakeServer, Reply};
use pyrorust_storage::{SqliteStorage, Storage};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

use common::{
    bold, config, golden, me, next, peer_user, raw_message, raw_user, responder, sent,
    session_file, started, test_rsa_key, updates, WorkDir, BOT_ID, DATE, INVOKE_WITHOUT_UPDATES,
    USER_ID,
};

#[tokio::test]
async fn start_loads_the_account_and_caches_it() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("start");
    let client = started(&server, &dir).await;
    let me = client.me().unwrap();
    assert_eq!(me.id, BOT_ID);
    assert!(me.is_self && me.is_bot);
    assert_eq!(me.username.as_deref(), Some("TestBot"));
    // test_get_me.py: get_me asks for the account only.
    let get_users: Vec<functions::users::GetUsers> = sent(&server);
    assert_eq!(get_users.len(), 1);
    assert_eq!(get_users[0].id, vec![enums::InputUser::InputUserSelf]);
    // test_client_start.py: start also asks for the update state.
    assert_eq!(sent::<functions::updates::GetState>(&server).len(), 1);
    // The account is cached like any peer, under its lowercased username too.
    let by_name = client
        .with_storage(|s| s.get_peer_by_username("testbot"))
        .unwrap()
        .unwrap();
    assert_eq!(
        by_name,
        types::InputPeerUser {
            user_id: BOT_ID,
            access_hash: BOT_ID * 7
        }
        .into()
    );
    assert!(matches!(
        client.connect().await,
        Err(ClientError::AlreadyConnected)
    ));
    client.stop().await;
}

#[tokio::test]
async fn bots_log_in_with_their_token() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(|r| {
            (r.constructor_id() == functions::auth::ImportBotAuthorization::CONSTRUCTOR_ID).then(
                || {
                    let auth: enums::auth::Authorization = types::auth::Authorization {
                        setup_password_required: false,
                        otherwise_relogin_days: None,
                        tmp_sessions: None,
                        future_auth_token: None,
                        user: me(),
                    }
                    .into();
                    vec![Reply::Result(auth.to_bytes())]
                },
            )
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("bot");
    session_file(&dir, None);
    let client = Client::new(ClientConfig {
        bot_token: Some("123:secret".into()),
        ..config(&server, &dir)
    });
    let me = client.start().await.unwrap();
    assert_eq!(me.id, BOT_ID);
    let imports: Vec<functions::auth::ImportBotAuthorization> = sent(&server);
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].api_id, 12345);
    assert_eq!(imports[0].api_hash, "0123456789abcdef0123456789abcdef");
    assert_eq!(imports[0].bot_auth_token, "123:secret");
    client.stop().await;
    let storage = SqliteStorage::open_file(&dir.0.join("test.session")).unwrap();
    assert_eq!(storage.user_id().unwrap(), Some(BOT_ID));
    assert_eq!(storage.is_bot().unwrap(), Some(true));
}

#[tokio::test]
async fn without_a_token_an_unauthorized_start_fails_and_disconnects() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("unauthorized");
    session_file(&dir, None);
    let client = Client::new(config(&server, &dir));
    assert!(matches!(
        client.start().await,
        Err(ClientError::LoginRequired(_))
    ));
    assert!(matches!(
        client.get_me().await,
        Err(ClientError::NotConnected)
    ));
}

/// pyrofork sign_in_bot: USER_MIGRATE_X moves the session to DC X with a new auth key.
#[tokio::test]
async fn user_migrate_moves_the_login_to_another_dc() {
    let imports = Arc::new(AtomicUsize::new(0));
    let seen = imports.clone();
    let (rsa, d) = test_rsa_key();
    let server = FakeServer::start_with_key_exchange(
        TransportKind::Abridged,
        responder(move |r| {
            if r.constructor_id() != functions::auth::ImportBotAuthorization::CONSTRUCTOR_ID {
                return None;
            }
            if seen.fetch_add(1, Ordering::SeqCst) == 0 {
                return Some(vec![Reply::Error(303, "USER_MIGRATE_4".into())]);
            }
            let auth: enums::auth::Authorization = types::auth::Authorization {
                setup_password_required: false,
                otherwise_relogin_days: None,
                tmp_sessions: None,
                future_auth_token: None,
                user: me(),
            }
            .into();
            Some(vec![Reply::Result(auth.to_bytes())])
        }),
        rsa.clone(),
        d,
    )
    .await
    .unwrap();
    let dir = WorkDir::new("migrate");
    session_file(&dir, None);
    let client = Client::new(ClientConfig {
        bot_token: Some("123:secret".into()),
        server_keys: vec![rsa],
        ..config(&server, &dir)
    });
    assert_eq!(client.start().await.unwrap().id, BOT_ID);
    assert_eq!(imports.load(Ordering::SeqCst), 2);
    assert_eq!(server.key_exchanges(), 1);
    client.stop().await;
    let storage = SqliteStorage::open_file(&dir.0.join("test.session")).unwrap();
    assert_eq!(storage.dc_id().unwrap(), 4);
    let key = storage.auth_key().unwrap().unwrap();
    assert_ne!(key, test_auth_key().to_bytes(), "a new key for the new DC");
    assert_eq!(storage.user_id().unwrap(), Some(BOT_ID));
}

#[tokio::test]
async fn a_new_session_creates_its_auth_key() {
    let (rsa, d) = test_rsa_key();
    let server = FakeServer::start_with_key_exchange(
        TransportKind::Abridged,
        responder(|_| None),
        rsa.clone(),
        d,
    )
    .await
    .unwrap();
    let dir = WorkDir::new("new-key");
    let client = Client::new(ClientConfig {
        server_keys: vec![rsa],
        ..config(&server, &dir)
    });
    assert!(!client.connect().await.unwrap(), "not authorized yet");
    assert_eq!(server.key_exchanges(), 1);
    // The new key works: requests are answered.
    assert_eq!(client.get_me().await.unwrap().id, BOT_ID);
    client.stop().await;
    let storage = SqliteStorage::open_file(&dir.0.join("test.session")).unwrap();
    assert!(storage.auth_key().unwrap().is_some());
    assert_eq!(storage.api_id().unwrap(), Some(12345));
}

/// pyrofork start(): an error after connecting disconnects, so start() can be retried.
#[tokio::test]
async fn a_failing_start_can_be_retried() {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r| {
            (r.constructor_id() == functions::users::GetUsers::CONSTRUCTOR_ID
                && seen.fetch_add(1, Ordering::SeqCst) == 0)
                .then(|| vec![Reply::Error(401, "AUTH_KEY_UNREGISTERED".into())])
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("retry-start");
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(config(&server, &dir));
    let first = client.start().await.unwrap_err();
    assert!(
        first
            .rpc()
            .is_some_and(|e| e.is(pyrorust_errors::RpcErrorKind::AuthKeyUnregistered)),
        "{first:?}"
    );
    assert!(matches!(
        client.get_me().await,
        Err(ClientError::NotConnected)
    ));
    assert_eq!(client.start().await.unwrap().id, BOT_ID);
    client.stop().await;
}

/// test_client_start.py test_a_failing_request_disconnects[GetState]: a flood
/// wait above the threshold fails start, which disconnects and keeps no account.
#[tokio::test]
async fn a_failing_get_state_fails_start() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(|r| {
            (r.constructor_id() == functions::updates::GetState::CONSTRUCTOR_ID)
                .then(|| vec![Reply::Error(420, "FLOOD_WAIT_50".into())])
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("get-state");
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(config(&server, &dir));
    let error = client.start().await.unwrap_err();
    assert!(
        error
            .rpc()
            .is_some_and(|e| e.is(pyrorust_errors::RpcErrorKind::FloodWait) && e.value == Some(50)),
        "{error:?}"
    );
    assert!(client.me().is_none());
    assert!(matches!(
        client.get_me().await,
        Err(ClientError::NotConnected)
    ));
    // Both requests were sent: they are independent.
    assert_eq!(sent::<functions::users::GetUsers>(&server).len(), 1);
}

#[tokio::test]
async fn send_message_parses_the_text_and_returns_the_message() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(|r| {
            (r.constructor_id() == functions::messages::SendMessage::CONSTRUCTOR_ID).then(|| {
                let sent: enums::Updates = types::UpdateShortSentMessage {
                    out: true,
                    id: 55,
                    pts: 10,
                    pts_count: 1,
                    date: DATE,
                    media: None,
                    entities: Some(vec![bold(0, 5)]),
                    ttl_period: None,
                }
                .into();
                vec![Reply::Result(sent.to_bytes())]
            })
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("send");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(USER_ID, "Alice", Some("alice"), false)], &[])
        .unwrap();
    let message = client
        .send_message(
            USER_ID,
            "**Hello** world",
            SendOptions {
                disable_notification: true,
                reply_to_message_id: Some(3),
                ..SendOptions::default()
            },
        )
        .await
        .unwrap();
    let requests: Vec<functions::messages::SendMessage> = sent(&server);
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.message, "Hello world");
    assert_eq!(request.entities, Some(vec![bold(0, 5)]));
    assert_eq!(
        request.peer,
        types::InputPeerUser {
            user_id: USER_ID,
            access_hash: USER_ID * 7
        }
        .into()
    );
    assert!(request.silent);
    assert!(matches!(
        &request.reply_to,
        Some(enums::InputReplyTo::InputReplyToMessage(r)) if r.reply_to_msg_id == 3
    ));
    assert_eq!(message.id, 55);
    assert_eq!(message.text.as_deref(), Some("Hello world"));
    assert_eq!(message.entities.len(), 1);
    assert_eq!(message.entities[0].kind, MessageEntityType::Bold);
    assert_eq!(message.chat.as_ref().map(|c| c.id), Some(USER_ID));
    assert_eq!(message.from_user.as_ref().map(|u| u.id), Some(BOT_ID));
    assert!(message.outgoing);
    assert_eq!(message.html().as_deref(), Some("<b>Hello</b> world"));

    // Plain text with parse mode Disabled: no entities.
    client
        .send_message(
            "@Alice",
            "**raw**",
            SendOptions {
                parse_mode: Some(ParseMode::Disabled),
                ..SendOptions::default()
            },
        )
        .await
        .unwrap();
    let requests: Vec<functions::messages::SendMessage> = sent(&server);
    assert_eq!(requests[1].message, "**raw**");
    assert_eq!(requests[1].entities, None);
    assert_ne!(requests[0].random_id, requests[1].random_id);
    client.stop().await;
}

#[tokio::test]
async fn send_message_to_an_unknown_peer_fails_without_sending() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(|r| {
            (r.constructor_id() == functions::contacts::ResolveUsername::CONSTRUCTOR_ID)
                .then(|| vec![Reply::Error(400, "USERNAME_NOT_OCCUPIED".into())])
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("unknown-peer");
    let client = started(&server, &dir).await;
    let error = client
        .send_message("nobody_here", "hi", SendOptions::default())
        .await
        .unwrap_err();
    assert!(
        error
            .rpc()
            .is_some_and(|e| e.is(pyrorust_errors::RpcErrorKind::UsernameNotOccupied)),
        "{error:?}"
    );
    assert!(sent::<functions::messages::SendMessage>(&server).is_empty());
    client.stop().await;
}

#[tokio::test]
async fn edit_message_text_returns_the_edited_message() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(|r| {
            (r.constructor_id() == functions::messages::EditMessage::CONSTRUCTOR_ID).then(|| {
                let request = functions::messages::EditMessage::from_bytes(&r.body).unwrap();
                let enums::Message::Message(mut m) =
                    raw_message(request.id, peer_user(USER_ID), "", true)
                else {
                    unreachable!()
                };
                m.message = request.message.unwrap_or_default();
                m.entities = request.entities;
                m.edit_date = Some(DATE + 60);
                m.from_id = Some(peer_user(BOT_ID));
                let answer = updates(
                    vec![types::UpdateEditMessage {
                        message: enums::Message::Message(m),
                        pts: 11,
                        pts_count: 1,
                    }
                    .into()],
                    vec![me(), raw_user(USER_ID, "Alice", Some("alice"), false)],
                );
                vec![Reply::Result(answer.to_bytes())]
            })
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("edit");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(USER_ID, "Alice", Some("alice"), false)], &[])
        .unwrap();
    let message = client
        .edit_message_text(USER_ID, 55, "<b>new</b> text", SendOptions::default())
        .await
        .unwrap();
    assert_eq!(message.id, 55);
    assert_eq!(message.text.as_deref(), Some("new text"));
    assert_eq!(message.edit_date, Some(DATE + 60));
    assert_eq!(message.markdown().as_deref(), Some("**new** text"));
    assert_eq!(message.from_user.as_ref().map(|u| u.id), Some(BOT_ID));
    assert_eq!(message.chat.as_ref().map(|c| c.id), Some(USER_ID));
    let requests: Vec<functions::messages::EditMessage> = sent(&server);
    assert_eq!(requests[0].id, 55);
    assert_eq!(requests[0].entities, Some(vec![bold(0, 3)]));
    client.stop().await;
}

#[tokio::test]
async fn delete_messages_uses_the_channel_method_for_channels() {
    let affected = |count| {
        let a: enums::messages::AffectedMessages = types::messages::AffectedMessages {
            pts: 20,
            pts_count: count,
        }
        .into();
        vec![Reply::Result(a.to_bytes())]
    };
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r| match r.constructor_id() {
            functions::messages::DeleteMessages::CONSTRUCTOR_ID => Some(affected(2)),
            functions::channels::DeleteMessages::CONSTRUCTOR_ID => Some(affected(3)),
            _ => None,
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("delete");
    let client = started(&server, &dir).await;
    let enums::Chat::Channel(mut channel) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    channel.id = 1234;
    channel.access_hash = Some(99);
    channel.broadcast = true;
    client
        .fetch_peers(
            &[raw_user(USER_ID, "Alice", None, false)],
            &[enums::Chat::Channel(channel)],
        )
        .unwrap();
    assert_eq!(
        client
            .delete_messages(USER_ID, vec![1, 2], true)
            .await
            .unwrap(),
        2
    );
    assert_eq!(
        client
            .delete_messages(-1_000_000_001_234, vec![1, 2, 3], true)
            .await
            .unwrap(),
        3
    );
    let plain: Vec<functions::messages::DeleteMessages> = sent(&server);
    assert_eq!(plain[0].id, vec![1, 2]);
    assert!(plain[0].revoke);
    let channel: Vec<functions::channels::DeleteMessages> = sent(&server);
    assert_eq!(channel[0].id, vec![1, 2, 3]);
    assert_eq!(
        channel[0].channel,
        types::InputChannel {
            channel_id: 1234,
            access_hash: 99
        }
        .into()
    );
    client.stop().await;
}

#[tokio::test]
async fn usernames_are_resolved_once_then_cached() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(|r| {
            (r.constructor_id() == functions::contacts::ResolveUsername::CONSTRUCTOR_ID).then(
                || {
                    let resolved: enums::contacts::ResolvedPeer = types::contacts::ResolvedPeer {
                        peer: peer_user(USER_ID),
                        chats: vec![],
                        users: vec![raw_user(USER_ID, "Alice", Some("Alice"), false)],
                    }
                    .into();
                    vec![Reply::Result(resolved.to_bytes())]
                },
            )
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("resolve");
    let client = started(&server, &dir).await;
    let expected: enums::InputPeer = types::InputPeerUser {
        user_id: USER_ID,
        access_hash: USER_ID * 7,
    }
    .into();
    assert_eq!(client.resolve_peer("@Alice").await.unwrap(), expected);
    assert_eq!(client.resolve_peer("alice").await.unwrap(), expected);
    assert_eq!(client.resolve_peer(USER_ID).await.unwrap(), expected);
    assert_eq!(
        client.resolve_peer("me").await.unwrap(),
        enums::InputPeer::InputPeerSelf
    );
    let resolves: Vec<functions::contacts::ResolveUsername> = sent(&server);
    assert_eq!(resolves.len(), 1, "the later lookups hit the cache");
    assert_eq!(resolves[0].username, "alice");
    // Basic groups need no lookup.
    assert_eq!(
        client.resolve_peer(-42).await.unwrap(),
        types::InputPeerChat { chat_id: 42 }.into()
    );
    client.stop().await;
}

#[tokio::test]
async fn pushed_updates_reach_the_matching_handlers() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("updates");
    let client = started(&server, &dir).await;
    let (commands_tx, mut commands) = tokio::sync::mpsc::unbounded_channel();
    let (raw_tx, mut raw) = tokio::sync::mpsc::unbounded_channel();
    let (deleted_tx, mut deleted) = tokio::sync::mpsc::unbounded_channel();
    client.add_handler(
        Handler::message(
            move |_client, message| {
                let tx = commands_tx.clone();
                async move {
                    tx.send(message).unwrap();
                    Ok::<(), HandlerError>(())
                }
            },
            Some(filters::command(&["start"], CommandOptions::default()) & filters::private()),
        ),
        0,
    );
    client.add_handler(
        Handler::raw_update(move |_client, update| {
            let tx = raw_tx.clone();
            async move {
                tx.send(update).unwrap();
                Ok(())
            }
        }),
        1,
    );
    client.add_handler(
        Handler::deleted_messages(move |_client, ids| {
            let tx = deleted_tx.clone();
            async move {
                tx.send(ids).unwrap();
                Ok(())
            }
        }),
        2,
    );
    let alice = raw_user(USER_ID, "Alice", Some("alice"), false);
    for (id, text) in [(1, "hello"), (2, "/start now")] {
        let push = updates(
            vec![types::UpdateNewMessage {
                message: raw_message(id, peer_user(USER_ID), text, false),
                pts: 30 + id,
                pts_count: 1,
            }
            .into()],
            vec![alice.clone()],
        );
        assert!(server.push(Reply::Body(push.to_bytes())));
    }
    let message = next(&mut commands).await;
    assert_eq!(message.id, 2, "only the command matches the filter");
    assert_eq!(message.text.as_deref(), Some("/start now"));
    assert_eq!(message.from_user.as_ref().map(|u| u.id), Some(USER_ID));
    // Workers run concurrently: the raw updates may come in any order.
    let mut ids = Vec::new();
    for _ in 0..2 {
        match next(&mut raw).await {
            RawUpdate {
                update: enums::Update::UpdateNewMessage(u),
                users,
                ..
            } => {
                let enums::Message::Message(m) = u.message else {
                    panic!("not a message")
                };
                ids.push(m.id);
                assert!(users.contains_key(&USER_ID));
            }
            other => panic!("{other:?}"),
        }
    }
    ids.sort_unstable();
    assert_eq!(ids, [1, 2]);
    let delete: enums::Updates = types::UpdateShort {
        update: types::UpdateDeleteMessages {
            messages: vec![1, 2],
            pts: 40,
            pts_count: 2,
        }
        .into(),
        date: DATE,
    }
    .into();
    assert!(server.push(Reply::Body(delete.to_bytes())));
    assert_eq!(next(&mut deleted).await, (vec![1, 2], None));
    // The sender was cached from the update.
    assert!(client
        .with_storage(|s| s.get_peer_by_id(USER_ID))
        .unwrap()
        .is_ok());
    client.stop().await;
}

/// A handler may stop the client it runs in (stop() does not wait for its own worker).
#[tokio::test]
async fn a_handler_can_stop_its_client() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("stop-in-handler");
    let client = started(&server, &dir).await;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    client.add_handler(
        Handler::message(
            move |client, _message| {
                let tx = tx.clone();
                async move {
                    client.stop().await;
                    tx.send(client.get_me().await.is_err()).unwrap();
                    Ok(())
                }
            },
            None,
        ),
        0,
    );
    let push = updates(
        vec![types::UpdateNewMessage {
            message: raw_message(1, peer_user(USER_ID), "/stop", false),
            pts: 2,
            pts_count: 1,
        }
        .into()],
        vec![raw_user(USER_ID, "Alice", None, false)],
    );
    assert!(server.push(Reply::Body(push.to_bytes())));
    assert!(next(&mut rx).await, "disconnected");
    assert!(matches!(
        client.get_me().await,
        Err(ClientError::NotConnected)
    ));
}

/// updateShortMessage has no full message: pyrofork fetches it with updates.getDifference.
#[tokio::test]
async fn short_messages_are_completed_with_get_difference() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(|r| {
            (r.constructor_id() == functions::updates::GetDifference::CONSTRUCTOR_ID).then(|| {
                let difference: enums::updates::Difference = types::updates::Difference {
                    topics: None,
                    new_messages: vec![raw_message(7, peer_user(USER_ID), "short", false)],
                    new_encrypted_messages: vec![],
                    other_updates: vec![],
                    chats: vec![],
                    users: vec![raw_user(USER_ID, "Alice", Some("alice"), false)],
                    state: types::updates::State {
                        pts: 51,
                        qts: 0,
                        date: DATE,
                        seq: 0,
                        unread_count: 0,
                    }
                    .into(),
                }
                .into();
                vec![Reply::Result(difference.to_bytes())]
            })
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("short");
    let client = started(&server, &dir).await;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    client.add_handler(
        Handler::message(
            move |_client, message| {
                let tx = tx.clone();
                async move {
                    tx.send(message).unwrap();
                    Ok(())
                }
            },
            Some(filters::text()),
        ),
        0,
    );
    let short: enums::Updates = types::UpdateShortMessage {
        out: false,
        mentioned: false,
        media_unread: false,
        silent: false,
        id: 7,
        user_id: USER_ID,
        message: "short".into(),
        pts: 51,
        pts_count: 1,
        date: DATE,
        fwd_from: None,
        via_bot_id: None,
        reply_to: None,
        entities: None,
        ttl_period: None,
    }
    .into();
    assert!(server.push(Reply::Body(short.to_bytes())));
    let message = next(&mut rx).await;
    assert_eq!(message.id, 7);
    assert_eq!(message.text.as_deref(), Some("short"));
    assert_eq!(message.from_user.as_ref().map(|u| u.id), Some(USER_ID));
    let requests: Vec<functions::updates::GetDifference> = sent(&server);
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].pts, 50, "pts - pts_count");
    assert_eq!(requests[0].date, DATE);
    client.stop().await;
}

/// Nobody can ask again for the message of a short update, so a brief flood wait is waited out even by a client that never
/// waits (`sleep_threshold: 0`).
#[tokio::test]
async fn a_short_message_survives_a_brief_flood_wait_without_a_threshold() {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r| {
            (r.constructor_id() == functions::updates::GetDifference::CONSTRUCTOR_ID).then(|| {
                if seen.fetch_add(1, Ordering::SeqCst) == 0 {
                    return vec![Reply::Error(420, "FLOOD_WAIT_1".into())];
                }
                let difference: enums::updates::Difference = types::updates::Difference {
                    topics: None,
                    new_messages: vec![raw_message(7, peer_user(USER_ID), "short", false)],
                    new_encrypted_messages: vec![],
                    other_updates: vec![],
                    chats: vec![],
                    users: vec![raw_user(USER_ID, "Alice", Some("alice"), false)],
                    state: types::updates::State {
                        pts: 51,
                        qts: 0,
                        date: DATE,
                        seq: 0,
                        unread_count: 0,
                    }
                    .into(),
                }
                .into();
                vec![Reply::Result(difference.to_bytes())]
            })
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("short-flood");
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(ClientConfig {
        sleep_threshold: 0,
        ..config(&server, &dir)
    });
    client.start().await.unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    client.add_handler(
        Handler::message(
            move |_client, message| {
                let tx = tx.clone();
                async move {
                    tx.send(message).unwrap();
                    Ok(())
                }
            },
            Some(filters::text()),
        ),
        0,
    );
    let short: enums::Updates = types::UpdateShortMessage {
        out: false,
        mentioned: false,
        media_unread: false,
        silent: false,
        id: 7,
        user_id: USER_ID,
        message: "short".into(),
        pts: 51,
        pts_count: 1,
        date: DATE,
        fwd_from: None,
        via_bot_id: None,
        reply_to: None,
        entities: None,
        ttl_period: None,
    }
    .into();
    assert!(server.push(Reply::Body(short.to_bytes())));
    assert_eq!(next(&mut rx).await.text.as_deref(), Some("short"));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    client.stop().await;
}

#[tokio::test]
async fn a_stopped_client_rejects_requests_and_keeps_its_session() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("stop");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(USER_ID, "Alice", Some("alice"), false)], &[])
        .unwrap();
    client.stop().await;
    assert!(matches!(
        client.get_me().await,
        Err(ClientError::NotConnected)
    ));
    let storage = SqliteStorage::open_file(&dir.0.join("test.session")).unwrap();
    assert_eq!(storage.user_id().unwrap(), Some(BOT_ID));
    assert!(storage.get_peer_by_username("alice").is_ok());
}

/// pyrofork invoke(): the users and chats of any result (and of a nested
/// `updates`) are cached.
#[tokio::test]
async fn invoke_caches_the_peers_of_any_result() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(|r| match r.constructor_id() {
            functions::contacts::GetContacts::CONSTRUCTOR_ID => {
                let contacts: enums::contacts::Contacts = types::contacts::Contacts {
                    contacts: vec![],
                    saved_count: 0,
                    users: vec![raw_user(USER_ID, "Alice", Some("alice"), false)],
                }
                .into();
                Some(vec![Reply::Result(contacts.to_bytes())])
            }
            functions::messages::ImportChatInvite::CONSTRUCTOR_ID => {
                let enums::Chat::Channel(mut channel) =
                    enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
                else {
                    panic!("not a channel")
                };
                channel.id = 777;
                channel.access_hash = Some(5);
                channel.username = Some("SomeGroup".into());
                // Layer 234: the Updates come nested in chatInviteJoinResultOk.
                let joined: enums::messages::ChatInviteJoinResult =
                    types::messages::ChatInviteJoinResultOk {
                        updates: types::Updates {
                            updates: vec![],
                            users: vec![],
                            chats: vec![enums::Chat::Channel(channel)],
                            date: DATE,
                            seq: 0,
                        }
                        .into(),
                    }
                    .into();
                Some(vec![Reply::Result(joined.to_bytes())])
            }
            _ => None,
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("invoke-cache");
    let client = started(&server, &dir).await;
    client
        .invoke(&functions::contacts::GetContacts { hash: 0 })
        .await
        .unwrap();
    assert_eq!(
        client
            .with_storage(|s| s.get_peer_by_username("alice"))
            .unwrap()
            .unwrap(),
        types::InputPeerUser {
            user_id: USER_ID,
            access_hash: USER_ID * 7
        }
        .into()
    );
    client
        .invoke(&functions::messages::ImportChatInvite { hash: "abc".into() })
        .await
        .unwrap();
    assert_eq!(
        client.resolve_peer("@somegroup").await.unwrap(),
        types::InputPeerChannel {
            channel_id: 777,
            access_hash: 5
        }
        .into()
    );
    assert!(sent::<functions::contacts::ResolveUsername>(&server).is_empty());
    client.stop().await;
}

/// pyrofork invoke(): with no_updates, requests go in invokeWithoutUpdates.
#[tokio::test]
async fn no_updates_clients_wrap_their_requests() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("no-updates");
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(ClientConfig {
        no_updates: true,
        ..config(&server, &dir)
    });
    assert_eq!(client.start().await.unwrap().id, BOT_ID);
    let wrapped: Vec<functions::InvokeWithoutUpdates<functions::users::GetUsers>> = server
        .requests()
        .iter()
        .filter(|r| {
            r.constructor_id() == INVOKE_WITHOUT_UPDATES
                && r.body[4..8] == functions::users::GetUsers::CONSTRUCTOR_ID.to_le_bytes()
        })
        .map(|r| Deserializable::from_bytes(&r.body).unwrap())
        .collect();
    assert_eq!(wrapped.len(), 1);
    assert_eq!(wrapped[0].query.id, vec![enums::InputUser::InputUserSelf]);
    assert!(
        sent::<functions::users::GetUsers>(&server).is_empty(),
        "never sent unwrapped"
    );
    client.stop().await;
}

fn raw_recorder(client: &Client, group: i32) -> tokio::sync::mpsc::UnboundedReceiver<RawUpdate> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    client.add_handler(
        Handler::raw_update(move |_client, update| {
            let tx = tx.clone();
            async move {
                let _ = tx.send(update);
                Ok(())
            }
        }),
        group,
    );
    rx
}

fn new_message_push(id: i32, text: &str) -> Reply {
    let push = updates(
        vec![types::UpdateNewMessage {
            message: raw_message(id, peer_user(USER_ID), text, false),
            pts: 100 + id,
            pts_count: 1,
        }
        .into()],
        vec![raw_user(USER_ID, "Alice", None, false)],
    );
    Reply::Body(push.to_bytes())
}

/// test_dispatcher_lifecycle.py test_stop_drops_the_handlers...: as in
/// pyrofork, stop() removes the handlers; they are added again before a restart.
#[tokio::test]
async fn stop_removes_the_handlers() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("restart");
    let client = started(&server, &dir).await;
    let mut before = raw_recorder(&client, 0);
    let mut also_before = raw_recorder(&client, 1);
    assert!(server.push(new_message_push(1, "one")));
    next(&mut before).await;
    next(&mut also_before).await;
    client.stop().await;
    client.start().await.unwrap();
    let mut after = raw_recorder(&client, 0);
    assert!(server.push(new_message_push(2, "two")));
    let RawUpdate {
        update: enums::Update::UpdateNewMessage(u),
        ..
    } = next(&mut after).await
    else {
        panic!("not a new message")
    };
    assert!(matches!(u.message, enums::Message::Message(m) if m.id == 2));
    // The handlers of the first run are gone (their channels closed with them).
    assert!(before.recv().await.is_none());
    assert!(also_before.recv().await.is_none());
    client.stop().await;
}

fn channel(id: i64, min: bool) -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = id;
    c.min = min;
    c.access_hash = Some(7);
    c.title = if min { "min" } else { "full" }.into();
    enums::Chat::Channel(c)
}

const CHANNEL: i64 = 1_234_567;

fn channel_text_message() -> enums::Message {
    raw_message(
        10,
        types::PeerChannel {
            channel_id: CHANNEL,
        }
        .into(),
        "hi",
        false,
    )
}

/// A service message of the channel (someone joined, a message was pinned, ...).
fn channel_service_message() -> enums::Message {
    let enums::Message::MessageService(mut m) =
        enums::Message::from_bytes(&golden("types.messageService unset")).unwrap()
    else {
        panic!("not a service message")
    };
    m.id = 10;
    m.peer_id = types::PeerChannel {
        channel_id: CHANNEL,
    }
    .into();
    m.from_id = None;
    m.reply_to = None;
    m.reactions = None;
    m.ttl_period = None;
    enums::Message::MessageService(m)
}

/// test_update_errors.py: a new channel message with min peers and an update after it.
fn min_channel_push(message: enums::Message) -> Reply {
    let push: enums::Updates = types::Updates {
        updates: vec![
            types::UpdateNewChannelMessage {
                message,
                pts: 20,
                pts_count: 1,
            }
            .into(),
            types::UpdateUserStatus {
                user_id: 5,
                status: enums::UserStatus::UserStatusRecently(Box::new(
                    types::UserStatusRecently { by_me: false },
                )),
            }
            .into(),
        ],
        users: vec![],
        chats: vec![channel(CHANNEL, true)],
        date: DATE,
        seq: 0,
    }
    .into();
    Reply::Body(push.to_bytes())
}

async fn min_channel_case(known: bool, difference: Option<Reply>) -> (Vec<RawUpdate>, FakeServer) {
    min_channel_case_of(channel_text_message(), known, difference).await
}

async fn min_channel_case_of(
    message: enums::Message,
    known: bool,
    difference: Option<Reply>,
) -> (Vec<RawUpdate>, FakeServer) {
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r| match r.constructor_id() {
            functions::channels::GetChannels::CONSTRUCTOR_ID => {
                Some(vec![Reply::Error(400, "CHANNEL_INVALID".into())])
            }
            functions::updates::GetChannelDifference::CONSTRUCTOR_ID => Some(vec![difference
                .clone()
                .unwrap_or(Reply::Error(400, "CHANNEL_INVALID".into()))]),
            _ => None,
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("min-channel");
    let client = started(&server, &dir).await;
    if known {
        client.fetch_peers(&[], &[channel(CHANNEL, false)]).unwrap();
    }
    let mut raw = raw_recorder(&client, 0);
    assert!(server.push(min_channel_push(message)));
    let got = vec![next(&mut raw).await, next(&mut raw).await];
    client.stop().await;
    (got, server)
}

fn kinds(updates: &[RawUpdate]) -> Vec<&'static str> {
    let mut kinds: Vec<&'static str> = updates
        .iter()
        .map(|u| match u.update {
            enums::Update::UpdateNewChannelMessage(_) => "UpdateNewChannelMessage",
            enums::Update::UpdateUserStatus(_) => "UpdateUserStatus",
            _ => "other",
        })
        .collect();
    kinds.sort_unstable();
    kinds
}

/// test_a_channel_message_whose_full_peers_cant_be_fetched_is_still_handled.
#[tokio::test]
async fn min_channel_messages_are_handled_even_without_full_peers() {
    for known in [false, true] {
        let (got, server) = min_channel_case(known, None).await;
        assert_eq!(kinds(&got), ["UpdateNewChannelMessage", "UpdateUserStatus"]);
        let channels = sent::<functions::channels::GetChannels>(&server).len();
        let differences = sent::<functions::updates::GetChannelDifference>(&server).len();
        if known {
            assert_eq!(
                (channels, differences),
                (0, 1),
                "known: straight to the difference"
            );
        } else {
            assert_eq!((channels, differences), (1, 0), "unknown: resolving fails");
        }
    }
}

fn full_channel_difference() -> Reply {
    let difference: enums::updates::ChannelDifference = types::updates::ChannelDifference {
        r#final: true,
        pts: 20,
        timeout: None,
        topics: None,
        new_messages: vec![],
        other_updates: vec![],
        chats: vec![channel(CHANNEL, false)],
        users: vec![raw_user(USER_ID, "Alice", None, false)],
    }
    .into();
    Reply::Result(difference.to_bytes())
}

/// pyrofork asks the full peers of any new channel message but an empty one: service messages
/// too.
#[tokio::test]
async fn min_channel_service_messages_get_their_full_peers() {
    let (got, server) = min_channel_case_of(
        channel_service_message(),
        true,
        Some(full_channel_difference()),
    )
    .await;
    let request = &sent::<functions::updates::GetChannelDifference>(&server)[0];
    let enums::ChannelMessagesFilter::ChannelMessagesFilter(filter) = &request.filter else {
        panic!("not a filter of ranges")
    };
    let enums::MessageRange::MessageRange(range) = &filter.ranges[0];
    assert_eq!((range.min_id, range.max_id), (10, 10));
    let message = got
        .iter()
        .find(|u| matches!(u.update, enums::Update::UpdateNewChannelMessage(_)))
        .unwrap();
    assert!(matches!(
        message.chats.get(&CHANNEL),
        Some(enums::Chat::Channel(c)) if !c.min
    ));
}

/// pyrofork's handle_updates saves the state of every update with a pts: in the box of the
/// channel of its message or of its channel_id, else in the common box, and none for a pts of 0
/// or none.
#[tokio::test]
async fn every_update_with_a_pts_saves_its_state() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("pts-states");
    let client = started(&server, &dir).await;
    let mut raw = raw_recorder(&client, 0);
    let list: Vec<enums::Update> = vec![
        types::UpdateReadHistoryInbox {
            folder_id: None,
            peer: peer_user(USER_ID),
            top_msg_id: None,
            max_id: 5,
            still_unread_count: 0,
            pts: 30,
            pts_count: 1,
        }
        .into(),
        types::UpdatePinnedChannelMessages {
            pinned: true,
            channel_id: CHANNEL,
            messages: vec![3],
            pts: 40,
            pts_count: 1,
        }
        .into(),
        // No pts: nothing saved for this other channel.
        types::UpdateChannelTooLong {
            channel_id: CHANNEL + 1,
            pts: None,
            last_msg_id: None,
            last_msg_date: None,
        }
        .into(),
    ];
    let count = list.len();
    assert!(server.push(Reply::Body(updates(list, vec![]).to_bytes())));
    for _ in 0..count {
        next(&mut raw).await;
    }
    client.stop().await;
    let storage = SqliteStorage::open_file(&dir.0.join("test.session")).unwrap();
    let mut states: Vec<(i64, Option<i32>)> = storage
        .update_states()
        .unwrap()
        .iter()
        .map(|s| (s.id, s.pts))
        .collect();
    states.sort_unstable();
    assert_eq!(
        states,
        [
            (pyrorust::utils::get_channel_id(CHANNEL), Some(40)),
            (0, Some(30))
        ]
    );
}

#[tokio::test]
async fn min_channel_messages_get_their_full_peers() {
    let difference: enums::updates::ChannelDifference = types::updates::ChannelDifference {
        r#final: true,
        pts: 20,
        timeout: None,
        topics: None,
        new_messages: vec![],
        other_updates: vec![],
        chats: vec![channel(CHANNEL, false)],
        users: vec![raw_user(USER_ID, "Alice", None, false)],
    }
    .into();
    let (got, server) = min_channel_case(true, Some(Reply::Result(difference.to_bytes()))).await;
    let request = &sent::<functions::updates::GetChannelDifference>(&server)[0];
    assert_eq!(
        (request.pts, request.limit),
        (19, 20),
        "pts - pts_count, limit = pts"
    );
    let message = got
        .iter()
        .find(|u| matches!(u.update, enums::Update::UpdateNewChannelMessage(_)))
        .unwrap();
    assert!(matches!(
        message.chats.get(&CHANNEL),
        Some(enums::Chat::Channel(c)) if !c.min && c.title == "full"
    ));
    assert!(message.users.contains_key(&USER_ID));
}

/// test_a_short_message_whose_difference_cant_be_fetched_is_logged: dropped,
/// and the next updates still come.
#[tokio::test]
async fn a_short_message_without_its_difference_is_dropped() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(|r| {
            (r.constructor_id() == functions::updates::GetDifference::CONSTRUCTOR_ID)
                .then(|| vec![Reply::Error(400, "PERSISTENT_TIMESTAMP_INVALID".into())])
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("short-fails");
    let client = started(&server, &dir).await;
    let mut raw = raw_recorder(&client, 0);
    let short: enums::Updates = types::UpdateShortMessage {
        out: false,
        mentioned: false,
        media_unread: false,
        silent: false,
        id: 3,
        user_id: 5,
        message: "hi".into(),
        pts: 8,
        pts_count: 1,
        date: DATE,
        fwd_from: None,
        via_bot_id: None,
        reply_to: None,
        entities: None,
        ttl_period: None,
    }
    .into();
    assert!(server.push(Reply::Body(short.to_bytes())));
    assert!(server.push(new_message_push(4, "after")));
    let RawUpdate {
        update: enums::Update::UpdateNewMessage(u),
        ..
    } = next(&mut raw).await
    else {
        panic!("not the next message")
    };
    assert!(matches!(u.message, enums::Message::Message(m) if m.id == 4));
    assert_eq!(sent::<functions::updates::GetDifference>(&server).len(), 1);
    client.stop().await;
}

/// test_the_watchdog_outlives_a_failed_get_state.
#[tokio::test]
async fn the_watchdog_asks_for_the_state_and_survives_errors() {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r| {
            // start() gets its state; the watchdog's requests fail.
            (r.constructor_id() == functions::updates::GetState::CONSTRUCTOR_ID
                && seen.fetch_add(1, Ordering::SeqCst) > 0)
                .then(|| vec![Reply::Error(420, "FLOOD_WAIT_100".into())])
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("watchdog");
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(ClientConfig {
        updates_watchdog_interval: std::time::Duration::from_millis(50),
        ..config(&server, &dir)
    });
    client.start().await.unwrap();
    for _ in 0..100 {
        if calls.load(Ordering::SeqCst) >= 4 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(
        calls.load(Ordering::SeqCst) >= 4,
        "asked again after failures"
    );
    client.stop().await;
    let after_stop = calls.load(Ordering::SeqCst);
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(
        calls.load(Ordering::SeqCst),
        after_stop,
        "stopped with the client"
    );
}

/// pyrofork recover_gaps (skip_updates=False): the missed messages and
/// updates of every saved state are handled, then the state is dropped.
#[tokio::test]
async fn missed_updates_are_recovered_when_not_skipped() {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r| match r.constructor_id() {
            functions::updates::GetDifference::CONSTRUCTOR_ID => {
                let request = functions::updates::GetDifference::from_bytes(&r.body).unwrap();
                let state = |pts| -> enums::updates::State {
                    types::updates::State {
                        pts,
                        qts: 0,
                        date: DATE + 5,
                        seq: 0,
                        unread_count: 0,
                    }
                    .into()
                };
                let alice = raw_user(USER_ID, "Alice", None, false);
                let difference: enums::updates::Difference =
                    if seen.fetch_add(1, Ordering::SeqCst) == 0 {
                        assert_eq!((request.pts, request.date), (10, DATE));
                        types::updates::DifferenceSlice {
                            topics: None,
                            new_messages: vec![raw_message(1, peer_user(USER_ID), "a", false)],
                            new_encrypted_messages: vec![],
                            other_updates: vec![],
                            chats: vec![],
                            users: vec![alice],
                            intermediate_state: state(11),
                        }
                        .into()
                    } else {
                        assert_eq!((request.pts, request.date), (11, DATE + 5));
                        types::updates::Difference {
                            topics: None,
                            new_messages: vec![raw_message(2, peer_user(USER_ID), "b", false)],
                            new_encrypted_messages: vec![],
                            other_updates: vec![types::UpdateUserStatus {
                                user_id: USER_ID,
                                status: enums::UserStatus::UserStatusRecently(Box::new(
                                    types::UserStatusRecently { by_me: false },
                                )),
                            }
                            .into()],
                            chats: vec![],
                            users: vec![alice],
                            state: state(12),
                        }
                        .into()
                    };
                Some(vec![Reply::Result(difference.to_bytes())])
            }
            _ => None,
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("recover");
    session_file(&dir, Some(BOT_ID));
    {
        let mut s = SqliteStorage::open_file(&dir.0.join("test.session")).unwrap();
        s.update_state(pyrorust_storage::UpdateState {
            id: 0,
            pts: Some(10),
            qts: None,
            date: Some(DATE),
            seq: None,
        })
        .unwrap();
        s.save().unwrap();
    }
    let client = Client::new(ClientConfig {
        skip_updates: false,
        ..config(&server, &dir)
    });
    // Handlers first: the recovery runs during start().
    client.connect().await.unwrap();
    client.stop().await;
    let mut raw = raw_recorder(&client, 0);
    client.start().await.unwrap();
    let mut got = Vec::new();
    for _ in 0..3 {
        got.push(next(&mut raw).await);
    }
    let messages: Vec<(i32, i32)> = got
        .iter()
        .filter_map(|u| match &u.update {
            enums::Update::UpdateNewMessage(m) => match &m.message {
                enums::Message::Message(x) => Some((x.id, m.pts_count)),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(messages.len(), 2);
    assert!(messages.iter().all(|(_, pts_count)| *pts_count == -1));
    assert!(got
        .iter()
        .any(|u| matches!(u.update, enums::Update::UpdateUserStatus(_))));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    client.stop().await;
    let storage = SqliteStorage::open_file(&dir.0.join("test.session")).unwrap();
    assert!(
        storage
            .update_states()
            .unwrap()
            .iter()
            .all(|s| s.id != 0 || s.pts != Some(10)),
        "the recovered state is dropped"
    );
}

/// pyrofork export_session_string / ping / restart.
#[tokio::test]
async fn session_strings_ping_and_restart() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("utilities");
    let client = started(&server, &dir).await;
    assert!(client.ping().await.unwrap() < std::time::Duration::from_secs(5));
    let session_string = client.export_session_string().unwrap();
    assert_eq!(client.restart().await.unwrap().id, BOT_ID);
    client.stop().await;
    assert!(matches!(
        client.export_session_string(),
        Err(ClientError::NotConnected)
    ));

    // A client made from the string starts without a session file.
    let from_string = Client::new(ClientConfig {
        session_string: Some(session_string),
        ..config(&server, &WorkDir::new("from-string"))
    });
    assert_eq!(from_string.start().await.unwrap().id, BOT_ID);
    assert!(from_string.session_file().is_none());
    from_string.stop().await;
}

/// pyrofork start(): a failed start disconnects but keeps the handlers (only
/// stop() drops them).
#[tokio::test]
async fn a_failed_start_keeps_the_handlers() {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r| {
            (r.constructor_id() == functions::users::GetUsers::CONSTRUCTOR_ID
                && seen.fetch_add(1, Ordering::SeqCst) == 0)
                .then(|| vec![Reply::Error(401, "AUTH_KEY_UNREGISTERED".into())])
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("failed-start-handlers");
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(config(&server, &dir));
    let mut raw = raw_recorder(&client, 0);
    assert!(client.start().await.is_err());
    client.start().await.unwrap();
    assert!(server.push(new_message_push(1, "still handled")));
    next(&mut raw).await;
    client.stop().await;
}

/// A server answering USER_MIGRATE forever: the login gives up after a few migrations.
#[tokio::test]
async fn endless_migrations_are_bounded() {
    let (rsa, d) = test_rsa_key();
    let server = FakeServer::start_with_key_exchange(
        TransportKind::Abridged,
        responder(|r| {
            (r.constructor_id() == functions::auth::ImportBotAuthorization::CONSTRUCTOR_ID)
                .then(|| vec![Reply::Error(303, "USER_MIGRATE_3".into())])
        }),
        rsa.clone(),
        d,
    )
    .await
    .unwrap();
    let dir = WorkDir::new("endless-migrate");
    session_file(&dir, None);
    let client = Client::new(ClientConfig {
        bot_token: Some("123:secret".into()),
        server_keys: vec![rsa],
        ..config(&server, &dir)
    });
    let error = client.start().await.unwrap_err();
    assert!(error
        .rpc()
        .is_some_and(|e| e.is(pyrorust_errors::RpcErrorKind::UserMigrate)));
    assert_eq!(server.key_exchanges(), 5);
    assert_eq!(
        sent::<functions::auth::ImportBotAuthorization>(&server).len(),
        6
    );
}

/// pyrofork DisconnectHandler: called when the connection drops (before the
/// reconnection) and when stop() closes it.
#[tokio::test]
async fn the_disconnect_handler_runs_on_lost_connections_and_stop() {
    let closes = Arc::new(AtomicUsize::new(0));
    let closed = closes.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r| {
            (r.constructor_id() == functions::help::GetNearestDc::CONSTRUCTOR_ID).then(|| {
                // Closed once; the retry after the reconnection gets an answer.
                if closed.fetch_add(1, Ordering::SeqCst) == 0 {
                    vec![Reply::Close]
                } else {
                    let dc: enums::NearestDc = types::NearestDc {
                        country: "ID".into(),
                        this_dc: 2,
                        nearest_dc: 2,
                    }
                    .into();
                    vec![Reply::Result(dc.to_bytes())]
                }
            })
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("disconnect");
    let client = started(&server, &dir).await;
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    client.add_handler(
        Handler::disconnect(move |_client| {
            let seen = seen.clone();
            async move {
                seen.fetch_add(1, Ordering::SeqCst);
            }
        }),
        0,
    );
    // The server closes the connection: the session reconnects and invoke retries.
    client
        .invoke(&functions::help::GetNearestDc {})
        .await
        .unwrap();
    for _ in 0..100 {
        if calls.load(Ordering::SeqCst) >= 1 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(calls.load(Ordering::SeqCst), 1, "lost connection");
    assert!(server.connections() >= 2, "reconnected");
    client.stop().await;
    assert_eq!(calls.load(Ordering::SeqCst), 2, "stop");
}

/// `invoke_once` sends a request a single time: an answer lost with the connection, or a server
/// error, reaches the caller instead of a second request (which could make a second chat).
#[tokio::test]
async fn invoke_once_never_sends_a_request_again() {
    for lost in [true, false] {
        let sent = Arc::new(AtomicUsize::new(0));
        let count = sent.clone();
        let server = FakeServer::start(
            TransportKind::Abridged,
            responder(move |r| {
                (r.constructor_id() == functions::help::GetNearestDc::CONSTRUCTOR_ID).then(|| {
                    count.fetch_add(1, Ordering::SeqCst);
                    if lost {
                        vec![Reply::Close]
                    } else {
                        vec![Reply::Error(500, "INTERNAL".into())]
                    }
                })
            }),
        )
        .await
        .unwrap();
        let dir = WorkDir::new("invoke-once");
        let client = started(&server, &dir).await;
        let timeout = std::time::Duration::from_secs(5);
        let answer = client
            .invoke_once(&functions::help::GetNearestDc {}, timeout)
            .await;
        assert!(answer.is_err(), "lost: {lost}");
        // Longer than the pause before a retry.
        tokio::time::sleep(std::time::Duration::from_millis(900)).await;
        assert_eq!(sent.load(Ordering::SeqCst), 1, "lost: {lost}");
        client.stop().await;
    }
}

/// pyrogram's QR login reads `dispatcher.updates_queue` of a client that is only connected:
/// `take_updates` hands the raw updates over once, and `initialize` then starts no workers.
#[tokio::test]
async fn a_connected_client_hands_its_updates_over() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("take-updates");
    session_file(&dir, None);
    let client = Client::new(config(&server, &dir));
    client.connect().await.unwrap();
    let mut rx = client
        .take_updates()
        .expect("the queue of a connected client");
    assert!(client.take_updates().is_none(), "handed over once");
    let short: enums::Updates = types::UpdateShort {
        update: types::UpdateLoginToken {}.into(),
        date: DATE,
    }
    .into();
    assert!(server.push(Reply::Body(short.to_bytes())));
    let RawUpdate { update, .. } = next(&mut rx).await;
    assert!(matches!(update, enums::Update::UpdateLoginToken));
    client.disconnect().await.unwrap();
}

fn short_message(id: i32, pts: i32) -> enums::Updates {
    types::UpdateShortMessage {
        out: false,
        mentioned: false,
        media_unread: false,
        silent: false,
        id,
        user_id: USER_ID,
        message: "short".into(),
        pts,
        pts_count: 1,
        date: DATE,
        fwd_from: None,
        via_bot_id: None,
        reply_to: None,
        entities: None,
        ttl_period: None,
    }
    .into()
}

/// A pyrofork subclass overriding `handle_updates` (a filter before `super().handle_updates`): the
/// gate sees every container first; what it drops costs no request (a short message's difference)
/// and reaches no handler, what it changes is handled as changed.
#[tokio::test]
async fn the_update_gate_sees_the_updates_first() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(|r| {
            // the difference of a short message the gate let through fails: the next updates still come
            (r.constructor_id() == functions::updates::GetDifference::CONSTRUCTOR_ID)
                .then(|| vec![Reply::Error(400, "PERSISTENT_TIMESTAMP_INVALID".into())])
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("update-gate");
    let client = started(&server, &dir).await;
    let seen = Arc::new(AtomicUsize::new(0));
    let counted = seen.clone();
    client.set_update_gate(Some(Arc::new(move |updates| {
        counted.fetch_add(1, Ordering::SeqCst);
        match updates {
            enums::Updates::Updates(mut u) => {
                // keeps only the new messages, and changes their text
                u.updates
                    .retain(|x| matches!(x, enums::Update::UpdateNewMessage(_)));
                for x in &mut u.updates {
                    if let enums::Update::UpdateNewMessage(n) = x {
                        if let enums::Message::Message(m) = &mut n.message {
                            m.message = "gated".into();
                        }
                    }
                }
                Some(enums::Updates::Updates(u))
            }
            _ => None,
        }
    })));
    let mut raw = raw_recorder(&client, 0);
    assert!(server.push(Reply::Body(short_message(7, 51).to_bytes())));
    assert!(server.push(new_message_push(4, "after")));
    let RawUpdate {
        update: enums::Update::UpdateNewMessage(u),
        ..
    } = next(&mut raw).await
    else {
        panic!("not the kept message")
    };
    assert!(matches!(&u.message, enums::Message::Message(m) if m.id == 4 && m.message == "gated"));
    assert_eq!(seen.load(Ordering::SeqCst), 2);
    assert!(sent::<functions::updates::GetDifference>(&server).is_empty());
    // removed: the next short message is fetched and handled again
    client.set_update_gate(None);
    assert!(server.push(Reply::Body(short_message(8, 52).to_bytes())));
    assert!(server.push(new_message_push(9, "last")));
    loop {
        if let RawUpdate {
            update: enums::Update::UpdateNewMessage(u),
            ..
        } = next(&mut raw).await
        {
            if matches!(&u.message, enums::Message::Message(m) if m.id == 9) {
                break;
            }
        }
    }
    assert_eq!(sent::<functions::updates::GetDifference>(&server).len(), 1);
    client.stop().await;
}

/// A pyrofork subclass whose `fetch_peers` returns False: a channel message with min peers is
/// handled with them, without asking the channel's difference.
#[tokio::test]
async fn min_peers_stay_min_when_full_peers_are_off() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("min-off");
    let client = started(&server, &dir).await;
    client.fetch_peers(&[], &[channel(CHANNEL, false)]).unwrap();
    client.set_full_min_peers(false);
    let mut raw = raw_recorder(&client, 0);
    assert!(server.push(min_channel_push(channel_text_message())));
    let got = vec![next(&mut raw).await, next(&mut raw).await];
    assert_eq!(kinds(&got), ["UpdateNewChannelMessage", "UpdateUserStatus"]);
    let message = got
        .iter()
        .find(|u| matches!(u.update, enums::Update::UpdateNewChannelMessage(_)))
        .unwrap();
    assert!(matches!(
        message.chats.get(&CHANNEL),
        Some(enums::Chat::Channel(c)) if c.min
    ));
    assert!(sent::<functions::updates::GetChannelDifference>(&server).is_empty());
    client.stop().await;
}
