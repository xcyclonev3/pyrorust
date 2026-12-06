//! Session against the fake server (ports of pyrofork tests/test_session_start.py,
//! test_session_order.py, test_session_restart.py and the session part of test_mtproto.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use pyrorust_errors::RpcErrorKind;
use pyrorust_mtproto::connection::ConnectionConfig;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply, Responder};
use pyrorust_session::{InvocationError, Session, SessionConfig};
use pyrorust_tl::{enums, functions, types, Deserializable, Serializable};

/// pyrofork's `types.config` with no optional field (golden vector).
const CONFIG: &str = "1e241acc000000000700000007000000b57572990700000015c4b51c010000000da1b718000000000700000001730000070000000173000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000001730000070000000700000007000000";
const NEAREST_DC: &str = "75171a8e017300000700000007000000";

const INVOKE_WITH_LAYER: u32 = 0xda9b0d0d;
const PING: u32 = 0x7abe77ec;
const MSGS_ACK: u32 = 0x62d6b459;

fn standard(
    extra: impl Fn(&ReceivedRequest) -> Option<Vec<Reply>> + Send + Sync + 'static,
) -> Responder {
    Arc::new(move |request: &ReceivedRequest| {
        if let Some(replies) = extra(request) {
            return replies;
        }
        match request.constructor_id() {
            INVOKE_WITH_LAYER => vec![Reply::Result(hex::decode(CONFIG).unwrap())],
            0x1fb33026 => vec![Reply::Result(hex::decode(NEAREST_DC).unwrap())], // help.getNearestDc
            _ => vec![],
        }
    })
}

fn config(server: &FakeServer) -> SessionConfig {
    SessionConfig {
        address: Some(server.address.clone()),
        connection: ConnectionConfig {
            transport: TransportKind::Abridged,
            attempts: 1,
            ..ConnectionConfig::default()
        },
        start_attempts: Some(1),
        request_timeout: Duration::from_secs(5),
        ..SessionConfig::default()
    }
}

async fn started(
    server: &FakeServer,
    cfg: SessionConfig,
) -> (Session, tokio::sync::mpsc::UnboundedReceiver<Vec<u8>>) {
    let (session, updates) = Session::new(cfg, server.auth_key.clone());
    session.start().await.unwrap();
    (session, updates)
}

/// test_first_request_of_a_session: initConnection learns the salt (no extra ping first).
#[tokio::test]
async fn the_first_request_is_init_connection_and_learns_the_salt() {
    let server = FakeServer::start(TransportKind::Abridged, standard(|_| None))
        .await
        .unwrap();
    let (session, _updates) = Session::new(config(&server), server.auth_key.clone());
    let config = session.start().await.unwrap();
    assert!(matches!(config, Some(enums::Config::Config(_))));
    let requests = server.requests();
    assert_eq!(requests[0].constructor_id(), INVOKE_WITH_LAYER);
    assert_eq!(requests[0].salt, 0, "a new session does not know the salt");
    assert_eq!(
        requests[1].constructor_id(),
        INVOKE_WITH_LAYER,
        "sent again after bad_server_salt"
    );
    assert_eq!(requests[1].salt, server.salt);
    assert_eq!(session.salt(), server.salt);
    session.stop().await;
}

#[tokio::test]
async fn cdn_sessions_start_with_a_ping() {
    let server = FakeServer::start(TransportKind::Abridged, standard(|_| None))
        .await
        .unwrap();
    let (session, _updates) = Session::new(
        SessionConfig {
            cdn: true,
            ..config(&server)
        },
        server.auth_key.clone(),
    );
    assert_eq!(session.start().await.unwrap(), None);
    assert_eq!(server.requests()[0].constructor_id(), PING);
    session.stop().await;
}

#[tokio::test]
async fn invoke_returns_the_typed_result() {
    let server = FakeServer::start(TransportKind::Intermediate, standard(|_| None))
        .await
        .unwrap();
    let cfg = SessionConfig {
        connection: ConnectionConfig {
            transport: TransportKind::Intermediate,
            attempts: 1,
            ..ConnectionConfig::default()
        },
        ..config(&server)
    };
    let (session, _updates) = started(&server, cfg).await;
    let nearest = session
        .invoke(&functions::help::GetNearestDc {})
        .await
        .unwrap();
    let enums::NearestDc::NearestDc(dc) = nearest;
    assert_eq!((dc.this_dc, dc.nearest_dc), (7, 7));
    session.stop().await;
}

#[tokio::test]
async fn rpc_errors_name_the_query() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        standard(|r| {
            (r.constructor_id() == 0x1fb33026)
                .then(|| vec![Reply::Error(400, "PEER_ID_INVALID".into())])
        }),
    )
    .await
    .unwrap();
    let (session, _updates) = started(&server, config(&server)).await;
    match session.invoke(&functions::help::GetNearestDc {}).await {
        Err(InvocationError::Rpc(e)) => {
            assert!(e.is(RpcErrorKind::PeerIdInvalid));
            assert_eq!(e.caused_by.as_deref(), Some("help.getNearestDc"));
        }
        other => panic!("{other:?}"),
    }
    session.stop().await;
}

#[tokio::test]
async fn short_flood_waits_are_waited_out() {
    let calls = Arc::new(AtomicUsize::new(0));
    let c = calls.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        standard(move |r| {
            (r.constructor_id() == 0x1fb33026 && c.fetch_add(1, Ordering::SeqCst) == 0)
                .then(|| vec![Reply::Error(420, "FLOOD_WAIT_1".into())])
        }),
    )
    .await
    .unwrap();
    let (session, _updates) = started(&server, config(&server)).await;
    let start = std::time::Instant::now();
    session
        .invoke(&functions::help::GetNearestDc {})
        .await
        .unwrap();
    assert!(start.elapsed() >= Duration::from_secs(1));
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    session.stop().await;
}

/// test_request_sent_again_after_a_bad_msg_notification_returns_its_answer
#[tokio::test]
async fn a_request_sent_again_after_bad_msg_notification_gets_its_answer() {
    let calls = Arc::new(AtomicUsize::new(0));
    let c = calls.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        standard(move |r| {
            if r.constructor_id() != 0x1fb33026 {
                return None;
            }
            Some(if c.fetch_add(1, Ordering::SeqCst) == 0 {
                let bad = types::BadMsgNotification {
                    bad_msg_id: r.msg_id,
                    bad_msg_seqno: r.seq_no,
                    error_code: 16,
                };
                vec![Reply::Body(enums::BadMsgNotification::from(bad).to_bytes())]
            } else {
                vec![Reply::Result(hex::decode(NEAREST_DC).unwrap())]
            })
        }),
    )
    .await
    .unwrap();
    let (session, _updates) = started(&server, config(&server)).await;
    session
        .invoke(&functions::help::GetNearestDc {})
        .await
        .unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    session.stop().await;
}

#[tokio::test]
async fn repeated_bad_msg_notifications_give_up() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        standard(|r| {
            (r.constructor_id() == 0x1fb33026).then(|| {
                let bad = types::BadMsgNotification {
                    bad_msg_id: r.msg_id,
                    bad_msg_seqno: r.seq_no,
                    error_code: 64,
                };
                vec![Reply::Body(enums::BadMsgNotification::from(bad).to_bytes())]
            })
        }),
    )
    .await
    .unwrap();
    let (session, _updates) = started(&server, config(&server)).await;
    let result = session.invoke(&functions::help::GetNearestDc {}).await;
    assert!(
        matches!(result, Err(InvocationError::BadMessage { code: 64, .. })),
        "{result:?}"
    );
    session.stop().await;
}

/// test_messages_are_sent_in_msg_id_order
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_sends_leave_in_msg_id_order() {
    let server = FakeServer::start(TransportKind::Abridged, standard(|_| None))
        .await
        .unwrap();
    let (session, _updates) = started(&server, config(&server)).await;
    let before = server.requests().len();
    let mut tasks = Vec::new();
    for i in 0..120i64 {
        let session = session.clone();
        tasks.push(tokio::spawn(async move {
            let size = [16usize, 200, 4000, 30000, 70000][i as usize % 5];
            let body = functions::upload::SaveFilePart {
                file_id: i,
                file_part: 0,
                bytes: vec![1; size],
            }
            .to_bytes();
            session
                .send(body, false, Duration::from_secs(1), "upload.saveFilePart")
                .await
                .unwrap();
        }));
    }
    for t in tasks {
        t.await.unwrap();
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let ids: Vec<i64> = server.requests()[before..]
        .iter()
        .filter(|r| r.constructor_id() == 0xb304a621)
        .map(|r| r.msg_id)
        .collect();
    assert_eq!(ids.len(), 120);
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(
        ids, sorted,
        "msg_ids must reach the server in increasing order"
    );
    session.stop().await;
}

/// test_received_messages_are_handled_in_order, and acks for content-related messages.
#[tokio::test]
async fn updates_arrive_in_order_and_are_acked() {
    let server = FakeServer::start(TransportKind::Abridged, standard(|_| None))
        .await
        .unwrap();
    let (session, mut updates) = started(&server, config(&server)).await;
    for i in 0..80 {
        let update = types::UpdateShortMessage {
            out: false,
            mentioned: false,
            media_unread: false,
            silent: false,
            id: i,
            user_id: 7,
            message: format!("{i}:{}", "x".repeat([16usize, 200, 4000][i as usize % 3])),
            pts: i,
            pts_count: 1,
            date: 1,
            fwd_from: None,
            via_bot_id: None,
            reply_to: None,
            entities: None,
            ttl_period: None,
        };
        assert!(server.push(Reply::Body(enums::Updates::from(update).to_bytes())));
    }
    for i in 0..80 {
        let body = tokio::time::timeout(Duration::from_secs(5), updates.recv())
            .await
            .unwrap()
            .unwrap();
        match enums::Updates::from_bytes(&body).unwrap() {
            enums::Updates::UpdateShortMessage(u) => assert_eq!(u.id, i),
            other => panic!("{other:?}"),
        }
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    let acked: usize = server
        .requests()
        .iter()
        .filter(|r| r.constructor_id() == MSGS_ACK)
        .map(|r| {
            enums::MsgsAck::from_bytes(&r.body)
                .map(|enums::MsgsAck::MsgsAck(a)| a.msg_ids.len())
                .unwrap_or(0)
        })
        .sum();
    assert!(acked >= 70, "acked {acked} of 80+ content-related messages");
    session.stop().await;
}

/// test_restarts_asked_at_once_restart_once
#[tokio::test]
async fn restarts_asked_at_once_restart_once() {
    let server = FakeServer::start(TransportKind::Abridged, standard(|_| None))
        .await
        .unwrap();
    let (session, _updates) = started(&server, config(&server)).await;
    assert_eq!(server.connections(), 1);
    tokio::join!(session.restart(), session.restart(), session.restart());
    assert_eq!(server.connections(), 2);
    assert!(session.is_started());
    session.stop().await;
}

/// test_an_error_while_receiving_restarts_the_session, and the retry of the request.
#[tokio::test]
async fn a_dropped_connection_restarts_and_the_request_is_retried() {
    let calls = Arc::new(AtomicUsize::new(0));
    let c = calls.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        standard(move |r| {
            (r.constructor_id() == 0x1fb33026 && c.fetch_add(1, Ordering::SeqCst) == 0)
                .then(|| vec![Reply::Close])
        }),
    )
    .await
    .unwrap();
    let (session, _updates) = started(&server, config(&server)).await;
    session
        .invoke(&functions::help::GetNearestDc {})
        .await
        .unwrap();
    assert_eq!(server.connections(), 2);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    session.stop().await;
}

/// A start whose connection drops gives up on it at once and tries again, instead of waiting out
/// `start_timeout` on a dead connection (thousands of clients starting through an unstable
/// network would each hang that long).
#[tokio::test]
async fn a_start_that_loses_its_connection_tries_again_at_once() {
    let calls = Arc::new(AtomicUsize::new(0));
    let c = calls.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        standard(move |r| {
            (r.constructor_id() == INVOKE_WITH_LAYER && c.fetch_add(1, Ordering::SeqCst) == 0)
                .then(|| vec![Reply::Close])
        }),
    )
    .await
    .unwrap();
    let cfg = SessionConfig {
        start_attempts: Some(2),
        start_timeout: Duration::from_secs(60),
        ..config(&server)
    };
    let (session, _updates) = Session::new(cfg, server.auth_key.clone());
    let begun = std::time::Instant::now();
    tokio::time::timeout(Duration::from_secs(10), session.start())
        .await
        .expect("not stuck on the dead connection")
        .unwrap();
    assert!(begun.elapsed() < Duration::from_secs(10));
    assert_eq!(server.connections(), 2);
    session.stop().await;
}

#[tokio::test]
async fn transport_error_404_means_the_auth_key_is_gone() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        standard(|r| (r.constructor_id() == 0x1fb33026).then(|| vec![Reply::TransportError(404)])),
    )
    .await
    .unwrap();
    let (session, _updates) = started(&server, config(&server)).await;
    let result = session.invoke(&functions::help::GetNearestDc {}).await;
    assert!(
        matches!(result, Err(InvocationError::AuthKeyNotFound)),
        "{result:?}"
    );
    assert!(!session.is_started());
    assert_eq!(server.connections(), 1, "no restart after 404");
}

/// A cancelled request leaves nothing behind (pyrofork: results popped on CancelledError).
#[tokio::test]
async fn a_cancelled_invoke_leaves_no_pending_request() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        standard(|r| (r.constructor_id() == 0x1fb33026).then(Vec::new)),
    )
    .await
    .unwrap();
    let (session, _updates) = started(&server, config(&server)).await;
    let result = tokio::time::timeout(
        Duration::from_millis(200),
        session.invoke(&functions::help::GetNearestDc {}),
    )
    .await;
    assert!(result.is_err());
    assert_eq!(session.pending_requests(), 0);
    session.stop().await;
}

#[tokio::test]
async fn pings_keep_flowing() {
    let server = FakeServer::start(TransportKind::Abridged, standard(|_| None))
        .await
        .unwrap();
    let cfg = SessionConfig {
        ping_interval: Duration::from_millis(100),
        ..config(&server)
    };
    let (session, _updates) = started(&server, cfg).await;
    tokio::time::sleep(Duration::from_millis(450)).await;
    let pings = server
        .requests()
        .iter()
        .filter(|r| r.constructor_id() == 0xf3427b8c)
        .count();
    assert!(pings >= 3, "{pings} pings");
    session.stop().await;
}

/// test_session_restart.py (disconnect handler part): every disconnection of
/// a started session is counted; stopping a stopped session is not one.
#[tokio::test]
async fn disconnections_are_counted() {
    let server = FakeServer::start(TransportKind::Abridged, standard(|_| None))
        .await
        .unwrap();
    let (session, _updates) = started(&server, config(&server)).await;
    let disconnects = session.watch_disconnects();
    assert_eq!(*disconnects.borrow(), 0);
    session.restart().await;
    assert!(session.is_started());
    assert_eq!(*disconnects.borrow(), 1, "a restart disconnects once");
    session.stop().await;
    assert_eq!(*disconnects.borrow(), 2);
    session.stop().await;
    assert_eq!(*disconnects.borrow(), 2, "already stopped");
}
