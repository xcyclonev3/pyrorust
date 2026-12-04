//! The client against the fake server: start (session file, bot login, DC
//! migration), get_me, peers, send/edit/delete messages and updates reaching
//! handlers. pyrofork has no offline client tests for these paths; they are
//! written from the behaviour of pyrogram/client.py and pyrogram/methods.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use pyrorust::filters::{self, CommandOptions};
use pyrorust::parser::ParseMode;
use pyrorust::types::MessageEntityType;
use pyrorust::{Client, ClientConfig, ClientError, Handler, HandlerError, RawUpdate, SendOptions};
use pyrorust_crypto::RsaPublicKey;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{test_auth_key, FakeServer, ReceivedRequest, Reply, Responder};
use pyrorust_storage::{SqliteStorage, Storage};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

use common::{golden, peer_user, raw_message, raw_user, DATE};

/// pyrofork's `types.config` with no optional field (golden vector).
const CONFIG: &str = "1e241acc000000000700000007000000b57572990700000015c4b51c010000000da1b718000000000700000001730000070000000173000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000001730000070000000700000007000000";
const INVOKE_WITH_LAYER: u32 = 0xda9b0d0d;
const INVOKE_WITHOUT_UPDATES: u32 = 0xbf9459b7;
const BOT_ID: i64 = 5_000_000_001;
const USER_ID: i64 = 1_000_001;

fn me() -> enums::User {
    let enums::User::User(mut u) = raw_user(BOT_ID, "Test bot", Some("TestBot"), true) else {
        unreachable!()
    };
    u.is_self = true;
    enums::User::User(u)
}

fn updates(list: Vec<enums::Update>, users: Vec<enums::User>) -> enums::Updates {
    types::Updates {
        updates: list,
        users,
        chats: vec![],
        date: DATE,
        seq: 0,
    }
    .into()
}

fn bold(offset: i32, length: i32) -> enums::MessageEntity {
    types::MessageEntityBold { offset, length }.into()
}

/// Answers initConnection, users.getUsers([inputUserSelf]) and updates.getState; `extra` first.
fn responder(
    extra: impl Fn(&ReceivedRequest) -> Option<Vec<Reply>> + Send + Sync + 'static,
) -> Responder {
    Arc::new(move |request: &ReceivedRequest| {
        // Requests of no_updates clients come wrapped in invokeWithoutUpdates.
        let unwrapped;
        let request = if request.constructor_id() == INVOKE_WITHOUT_UPDATES {
            unwrapped = ReceivedRequest {
                body: request.body[4..].to_vec(),
                ..request.clone()
            };
            &unwrapped
        } else {
            request
        };
        if let Some(replies) = extra(request) {
            return replies;
        }
        match request.constructor_id() {
            INVOKE_WITH_LAYER => vec![Reply::Result(hex::decode(CONFIG).unwrap())],
            functions::users::GetUsers::CONSTRUCTOR_ID => {
                vec![Reply::Result(vec![me()].to_bytes())]
            }
            functions::updates::GetState::CONSTRUCTOR_ID => {
                let state: enums::updates::State = types::updates::State {
                    pts: 1,
                    qts: 0,
                    date: DATE,
                    seq: 0,
                    unread_count: 0,
                }
                .into();
                vec![Reply::Result(state.to_bytes())]
            }
            _ => vec![],
        }
    })
}

/// A temporary work directory, removed on drop.
struct WorkDir(PathBuf);

impl WorkDir {
    fn new(test: &str) -> WorkDir {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "pyrorust-client-{test}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        WorkDir(dir)
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A session file with the fake server's auth key (and a logged-in account if `user_id`).
fn session_file(dir: &WorkDir, user_id: Option<i64>) {
    let mut s = SqliteStorage::open_file(&dir.0.join("test.session")).unwrap();
    s.set_dc_id(2).unwrap();
    s.set_api_id(Some(12345)).unwrap();
    s.set_test_mode(false).unwrap();
    s.set_auth_key(Some(test_auth_key().to_bytes())).unwrap();
    s.set_user_id(user_id).unwrap();
    s.set_is_bot(user_id.map(|_| true)).unwrap();
    s.save().unwrap();
}

fn config(server: &FakeServer, dir: &WorkDir) -> ClientConfig {
    ClientConfig {
        workdir: dir.0.clone(),
        server_address: Some(server.address.clone()),
        ..ClientConfig::new("test", 12345, "0123456789abcdef0123456789abcdef")
    }
}

/// Requests with this constructor id, parsed.
fn sent<T: Deserializable + Identifiable>(server: &FakeServer) -> Vec<T> {
    server
        .requests()
        .iter()
        .filter(|r| r.constructor_id() == T::CONSTRUCTOR_ID)
        .map(|r| T::from_bytes(&r.body).unwrap())
        .collect()
}

async fn started(server: &FakeServer, dir: &WorkDir) -> Client {
    session_file(dir, Some(BOT_ID));
    let client = Client::new(config(server, dir));
    client.start().await.unwrap();
    client
}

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
        Err(ClientError::UnexpectedAnswer(_))
    ));
    assert!(matches!(
        client.get_me().await,
        Err(ClientError::NotConnected)
    ));
}

fn test_rsa_key() -> (RsaPublicKey, Vec<u8>) {
    let text = include_str!("../../pyrorust-mtproto/tests/vectors/test_rsa_key.txt");
    let field = |name: &str| {
        let line = text
            .lines()
            .find(|l| l.starts_with(&format!("{name} ")))
            .unwrap();
        hex::decode(&line[name.len() + 1..]).unwrap()
    };
    let mut key = RsaPublicKey {
        fingerprint: 0,
        modulus: field("n").try_into().unwrap(),
        exponent: 65537,
    };
    key.fingerprint = key.computed_fingerprint();
    (key, field("d"))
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

async fn next<T>(rx: &mut tokio::sync::mpsc::UnboundedReceiver<T>) -> T {
    tokio::time::timeout(Duration::from_secs(5), rx.recv())
        .await
        .expect("timed out")
        .expect("channel closed")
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
