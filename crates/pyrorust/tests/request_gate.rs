//! The client's request gate: what it is told about each request of each
//! session, and that a refusal reaches the caller without reaching Telegram.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::{Arc, Mutex};

use pyrorust::types::pack_inline_message_id;
use pyrorust::{Client, ClientConfig, ClientError, Internal, RequestGate, SendOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_session::InvocationError;
use pyrorust_tl::{enums, functions, types, Identifiable, Serializable};

use common::{
    config, me, peer_user, raw_message, responder, session_file, started, test_rsa_key, updates,
    WorkDir, BOT_ID, CONFIG, INVOKE_WITHOUT_UPDATES, INVOKE_WITH_LAYER, USER_ID,
};

const WRAP: u32 =
    functions::InvokeWithBusinessConnection::<functions::help::GetConfig>::CONSTRUCTOR_ID;
const READ: u32 = functions::account::GetBotBusinessConnection::CONSTRUCTOR_ID;
const GET_CONFIG: u32 = functions::help::GetConfig::CONSTRUCTOR_ID;
const SEND_MESSAGE: u32 = functions::messages::SendMessage::CONSTRUCTOR_ID;
const EXPORT: u32 = functions::auth::ExportAuthorization::CONSTRUCTOR_ID;
const IMPORT: u32 = functions::auth::ImportAuthorization::CONSTRUCTOR_ID;
const EDIT_INLINE: u32 = functions::messages::EditInlineBotMessage::CONSTRUCTOR_ID;

/// What the gate was told about one request.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Seen {
    id: u32,
    wrappers: Vec<u32>,
    internal: Option<Internal>,
}

type Log = Arc<Mutex<Vec<Seen>>>;

/// A gate that records every request and lets it through.
fn recording() -> (RequestGate, Log) {
    let log = Log::default();
    let sink = log.clone();
    let gate: RequestGate = Arc::new(move |info| {
        sink.lock().unwrap().push(Seen {
            id: info.id,
            wrappers: info.wrappers.to_vec(),
            internal: info.internal,
        });
        Ok(())
    });
    (gate, log)
}

fn seen(log: &Log, id: u32) -> Vec<Seen> {
    log.lock()
        .unwrap()
        .iter()
        .filter(|s| s.id == id)
        .cloned()
        .collect()
}

fn count(server: &FakeServer, id: u32) -> usize {
    server
        .requests()
        .iter()
        .filter(|r| r.constructor_id() == id)
        .count()
}

fn config_reply() -> Option<Vec<Reply>> {
    Some(vec![Reply::Result(hex::decode(CONFIG).unwrap())])
}

#[tokio::test]
async fn gate_sees_plain_invoke() {
    let serve = responder(|r: &ReceivedRequest| match r.constructor_id() {
        GET_CONFIG => config_reply(),
        _ => None,
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("gate-plain");
    let client = started(&server, &dir).await;
    let (gate, log) = recording();
    client.set_request_gate(Some(gate));
    client.invoke(&functions::help::GetConfig {}).await.unwrap();
    assert_eq!(
        *log.lock().unwrap(),
        vec![Seen {
            id: GET_CONFIG,
            wrappers: vec![],
            internal: None
        }]
    );
    client.stop().await;
}

fn business_serve() -> impl Fn(&ReceivedRequest) -> Option<Vec<Reply>> + Send + Sync + 'static {
    |r: &ReceivedRequest| match r.constructor_id() {
        READ => {
            let connection = types::BotBusinessConnection {
                disabled: false,
                connection_id: "bc1".into(),
                user_id: USER_ID,
                dc_id: 2,
                date: common::DATE,
                rights: None,
            };
            let update: enums::Update = types::UpdateBotBusinessConnect {
                connection: connection.into(),
                qts: 1,
            }
            .into();
            Some(vec![Reply::Result(
                updates(vec![update], vec![]).to_bytes(),
            )])
        }
        WRAP => {
            let update: enums::Update = types::UpdateNewMessage {
                message: raw_message(10, peer_user(USER_ID), "", true),
                pts: 2,
                pts_count: 1,
            }
            .into();
            Some(vec![Reply::Result(
                updates(vec![update], vec![]).to_bytes(),
            )])
        }
        _ => None,
    }
}

#[tokio::test]
async fn business_reply_is_wrapped_and_internal() {
    let server = FakeServer::start(TransportKind::Abridged, responder(business_serve()))
        .await
        .unwrap();
    let dir = WorkDir::new("gate-business");
    let client = started(&server, &dir).await;
    let (gate, log) = recording();
    client.set_request_gate(Some(gate));
    let options = SendOptions {
        business_connection_id: Some("bc1".to_string()),
        ..SendOptions::default()
    };
    client.send_message("me", "hi", options).await.unwrap();
    // The connection read before the send is an ordinary request of the client.
    assert_eq!(
        seen(&log, READ),
        vec![Seen {
            id: READ,
            wrappers: vec![],
            internal: None
        }]
    );
    assert_eq!(
        seen(&log, SEND_MESSAGE),
        vec![Seen {
            id: SEND_MESSAGE,
            wrappers: vec![WRAP],
            internal: Some(Internal::BusinessConnection)
        }]
    );
    client.stop().await;
}

fn inline_id(dc_id: i32) -> String {
    pack_inline_message_id(
        &types::InputBotInlineMessageID64 {
            dc_id,
            owner_id: BOT_ID,
            id: 77,
            access_hash: -5,
        }
        .into(),
    )
}

/// A client on a server that transfers authorizations and accepts inline edits.
async fn other_dc(test: &str) -> (Client, FakeServer, WorkDir) {
    let serve = responder(|r: &ReceivedRequest| match r.constructor_id() {
        EDIT_INLINE => Some(vec![Reply::Result(true.to_bytes())]),
        EXPORT => {
            let e: enums::auth::ExportedAuthorization = types::auth::ExportedAuthorization {
                id: 1,
                bytes: b"x".to_vec(),
            }
            .into();
            Some(vec![Reply::Result(e.to_bytes())])
        }
        IMPORT => {
            let a: enums::auth::Authorization = types::auth::Authorization {
                setup_password_required: false,
                otherwise_relogin_days: None,
                tmp_sessions: None,
                future_auth_token: None,
                user: me(),
            }
            .into();
            Some(vec![Reply::Result(a.to_bytes())])
        }
        _ => None,
    });
    let (rsa, d) = test_rsa_key();
    let server =
        FakeServer::start_with_key_exchange(TransportKind::Abridged, serve, rsa.clone(), d)
            .await
            .unwrap();
    let dir = WorkDir::new(test);
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(ClientConfig {
        server_keys: vec![rsa],
        ..config(&server, &dir)
    });
    client.start().await.unwrap();
    (client, server, dir)
}

#[tokio::test]
async fn dc_authorization_is_internal() {
    let (client, _server, _dir) = other_dc("gate-dc").await;
    let (gate, log) = recording();
    client.set_request_gate(Some(gate));
    assert!(client
        .edit_inline_reply_markup(&inline_id(4), None)
        .await
        .unwrap());
    let own = |id| Seen {
        id,
        wrappers: vec![],
        internal: Some(Internal::DcAuthorization),
    };
    assert_eq!(seen(&log, EXPORT), vec![own(EXPORT)]);
    assert_eq!(seen(&log, IMPORT), vec![own(IMPORT)]);
    assert_eq!(
        seen(&log, EDIT_INLINE),
        vec![Seen {
            id: EDIT_INLINE,
            wrappers: vec![],
            internal: None
        }]
    );
    client.stop().await;
}

#[tokio::test]
async fn raw_export_authorization_is_not_internal() {
    let (client, _server, _dir) = other_dc("gate-raw-export").await;
    let (gate, log) = recording();
    client.set_request_gate(Some(gate));
    client
        .invoke(&functions::auth::ExportAuthorization { dc_id: 4 })
        .await
        .unwrap();
    assert_eq!(
        *log.lock().unwrap(),
        vec![Seen {
            id: EXPORT,
            wrappers: vec![],
            internal: None
        }]
    );
    client.stop().await;
}

#[tokio::test]
async fn no_updates_wrapper_is_internal() {
    let serve = responder(|r: &ReceivedRequest| match r.constructor_id() {
        GET_CONFIG => config_reply(),
        _ => None,
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("gate-no-updates");
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(ClientConfig {
        no_updates: true,
        ..config(&server, &dir)
    });
    client.start().await.unwrap();
    let (gate, log) = recording();
    client.set_request_gate(Some(gate));
    client.invoke(&functions::help::GetConfig {}).await.unwrap();
    assert_eq!(
        *log.lock().unwrap(),
        vec![Seen {
            id: GET_CONFIG,
            wrappers: vec![INVOKE_WITHOUT_UPDATES],
            internal: Some(Internal::ClientWrapper)
        }]
    );
    client.stop().await;
}

#[tokio::test]
async fn blocked_request_is_client_error() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("gate-blocked");
    let client = started(&server, &dir).await;
    client.set_request_gate(Some(Arc::new(|info| {
        if info.id == SEND_MESSAGE {
            Err("no sending".to_string())
        } else {
            Ok(())
        }
    })));
    let err = client
        .send_message("me", "hi", SendOptions::default())
        .await
        .unwrap_err();
    match err {
        ClientError::Invocation(InvocationError::Blocked { reason, .. }) => {
            assert_eq!(reason, "no sending");
        }
        other => panic!("not Blocked: {other:?}"),
    }
    assert_eq!(count(&server, SEND_MESSAGE), 0);
    client.stop().await;
}

#[tokio::test]
async fn gate_set_later_reaches_cached_sessions() {
    let (client, server, _dir) = other_dc("gate-cached").await;
    let id = inline_id(4);
    assert!(client.edit_inline_reply_markup(&id, None).await.unwrap());
    assert_eq!(count(&server, EDIT_INLINE), 1);
    client.set_request_gate(Some(Arc::new(|_| Err("closed".to_string()))));
    let err = client
        .edit_inline_reply_markup(&id, None)
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            ClientError::Invocation(InvocationError::Blocked { .. })
        ),
        "{err:?}"
    );
    // The cached session on data center 4 refused it: nothing more was sent.
    assert_eq!(count(&server, EDIT_INLINE), 1);
    // The session was cached: no second authorization transfer was tried (it would have been
    // blocked, and the result the same).
    assert_eq!(count(&server, EXPORT), 1);
    assert_eq!(count(&server, IMPORT), 1);
    client.stop().await;
}

#[tokio::test]
async fn startup_is_not_gated() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("gate-startup");
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(config(&server, &dir));
    let (gate, log) = recording();
    client.set_request_gate(Some(gate));
    client.start().await.unwrap();
    let hidden = [
        INVOKE_WITH_LAYER,
        functions::InitConnection::<functions::help::GetConfig>::CONSTRUCTOR_ID,
        functions::Ping::CONSTRUCTOR_ID,
        functions::PingDelayDisconnect::CONSTRUCTOR_ID,
    ];
    client.stop().await;
    let log = log.lock().unwrap();
    // The session did start (initConnection reached the server) ...
    assert!(count(&server, INVOKE_WITH_LAYER) > 0);
    // ... and the gate was told of none of its startup requests. (The client stops long before
    // the first ping, so this does not observe pings; they are unreachable by the gate because
    // `ping_loop` calls the private `enqueue`.)
    assert!(
        log.iter()
            .any(|s| s.id == functions::updates::GetState::CONSTRUCTOR_ID),
        "the gate never reached the session: {log:?}"
    );
    assert!(
        log.iter().all(|s| !hidden.contains(&s.id)),
        "gate saw: {log:?}"
    );
}
