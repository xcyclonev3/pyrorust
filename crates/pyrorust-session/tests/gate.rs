//! The request gate: peeling, the internal scope and the check in `invoke_with`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pyrorust_mtproto::connection::ConnectionConfig;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply, Responder};
use pyrorust_session::{
    internal, peel, GateSlot, Internal, InvocationError, RequestGate, Session, SessionConfig,
};
use pyrorust_tl::{functions, Serializable};

const CONFIG: &str = "1e241acc000000000700000007000000b57572990700000015c4b51c010000000da1b718000000000700000001730000070000000173000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000001730000070000000700000007000000";
const INVOKE_WITH_LAYER: u32 = 0xda9b0d0d;
const WITHOUT_UPDATES: u32 = 0xbf9459b7;
const BUSINESS: u32 = 0xdd289f8e;

fn get_config_id() -> u32 {
    use pyrorust_tl::Identifiable;
    functions::help::GetConfig::CONSTRUCTOR_ID
}

fn responder(
    extra: impl Fn(&ReceivedRequest) -> Option<Vec<Reply>> + Send + Sync + 'static,
) -> Responder {
    Arc::new(move |request: &ReceivedRequest| {
        if let Some(replies) = extra(request) {
            return replies;
        }
        match request.constructor_id() {
            INVOKE_WITH_LAYER => vec![Reply::Result(hex::decode(CONFIG).unwrap())],
            id if id == get_config_id() => vec![Reply::Result(hex::decode(CONFIG).unwrap())],
            _ => vec![],
        }
    })
}

async fn started(server: &FakeServer, slot: &GateSlot) -> Session {
    let cfg = SessionConfig {
        address: Some(server.address.clone()),
        connection: ConnectionConfig {
            transport: TransportKind::Abridged,
            attempts: 1,
            ..ConnectionConfig::default()
        },
        start_attempts: Some(1),
        request_timeout: Duration::from_secs(5),
        request_gate: slot.clone(),
        ..SessionConfig::default()
    };
    let (session, _updates) = Session::new(cfg, server.auth_key.clone());
    session.start().await.unwrap();
    session
}

fn get_config_requests(server: &FakeServer) -> usize {
    server
        .requests()
        .iter()
        .filter(|r| r.constructor_id() == get_config_id())
        .count()
}

fn deny(reason: &str) -> RequestGate {
    let reason = reason.to_string();
    Arc::new(move |_| Err(reason.clone()))
}

#[test]
fn peel_reports_inner_id_and_wrappers() {
    let request = functions::InvokeWithBusinessConnection {
        connection_id: "abc".into(),
        query: functions::InvokeWithoutUpdates {
            query: functions::help::GetConfig {},
        },
    };
    let (wrappers, id) = peel(&request.to_bytes());
    assert_eq!(wrappers, [BUSINESS, WITHOUT_UPDATES]);
    assert_eq!(id, get_config_id());
}

#[test]
fn unknown_wrapper_is_reported_as_itself() {
    use pyrorust_tl::Identifiable;
    let request = functions::InvokeAfterMsg {
        msg_id: 7,
        query: functions::help::GetConfig {},
    };
    let (wrappers, id) = peel(&request.to_bytes());
    assert!(wrappers.is_empty());
    assert_eq!(
        id,
        functions::InvokeAfterMsg::<functions::help::GetConfig>::CONSTRUCTOR_ID
    );
}

#[test]
fn truncated_wrapper_reports_outer_id() {
    let mut bytes = BUSINESS.to_le_bytes().to_vec();
    bytes.extend_from_slice(&[254, 200, 0, 0, 1, 2, 3]);
    let (wrappers, id) = peel(&bytes);
    assert!(wrappers.is_empty());
    assert_eq!(id, BUSINESS);
}

#[tokio::test]
async fn blocked_request_never_reaches_server() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let slot = GateSlot::default();
    let session = started(&server, &slot).await;
    slot.set(Some(deny("no")));
    let before = get_config_requests(&server);
    match session.invoke(&functions::help::GetConfig {}).await {
        Err(InvocationError::Blocked { name, reason }) => {
            assert_eq!((name, reason.as_str()), ("help.getConfig", "no"));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(get_config_requests(&server), before);
    session.stop().await;
}

#[tokio::test]
async fn no_gate_passes_everything() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let slot = GateSlot::default();
    let session = started(&server, &slot).await;
    session
        .invoke(&functions::help::GetConfig {})
        .await
        .unwrap();
    assert_eq!(get_config_requests(&server), 1);
    session.stop().await;
}

#[tokio::test]
async fn gate_sees_dc_and_internal() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let slot = GateSlot::default();
    let session = started(&server, &slot).await;
    let seen = Arc::new(Mutex::new(Vec::new()));
    let s = seen.clone();
    slot.set(Some(Arc::new(move |info| {
        s.lock()
            .unwrap()
            .push((info.internal, info.dc_id, info.name, info.id));
        Ok(())
    })));
    internal(Internal::BusinessConnection, async {
        internal(Internal::ClientWrapper, async {
            session
                .invoke(&functions::help::GetConfig {})
                .await
                .unwrap();
        })
        .await;
    })
    .await;
    session
        .invoke(&functions::help::GetConfig {})
        .await
        .unwrap();
    let seen = seen.lock().unwrap().clone();
    let dc = SessionConfig::default().dc_id;
    assert_eq!(
        *seen,
        [
            (
                Some(Internal::BusinessConnection),
                dc,
                "help.getConfig",
                get_config_id()
            ),
            (None, dc, "help.getConfig", get_config_id()),
        ]
    );
    session.stop().await;
}

#[tokio::test]
async fn gate_checked_once_across_flood_retry() {
    let flooded = Arc::new(AtomicUsize::new(0));
    let f = flooded.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r| {
            (r.constructor_id() == get_config_id() && f.fetch_add(1, Ordering::SeqCst) == 0)
                .then(|| vec![Reply::Error(420, "FLOOD_WAIT_1".into())])
        }),
    )
    .await
    .unwrap();
    let slot = GateSlot::default();
    let session = started(&server, &slot).await;
    let calls = Arc::new(AtomicUsize::new(0));
    let c = calls.clone();
    slot.set(Some(Arc::new(move |_| {
        c.fetch_add(1, Ordering::SeqCst);
        Ok(())
    })));
    session
        .invoke(&functions::help::GetConfig {})
        .await
        .unwrap();
    assert_eq!(
        flooded.load(Ordering::SeqCst),
        2,
        "the request was sent again"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    session.stop().await;
}

#[tokio::test]
async fn gate_replaced_on_running_session() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let slot = GateSlot::default();
    let session = started(&server, &slot).await;
    slot.set(Some(deny("later")));
    assert!(matches!(
        session.invoke(&functions::help::GetConfig {}).await,
        Err(InvocationError::Blocked { .. })
    ));
    slot.set(None);
    session
        .invoke(&functions::help::GetConfig {})
        .await
        .unwrap();
    session.stop().await;
}

#[tokio::test]
async fn raw_send_is_gated() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let slot = GateSlot::default();
    let session = started(&server, &slot).await;
    slot.set(Some(deny("raw")));
    let before = get_config_requests(&server);
    let body = functions::help::GetConfig {}.to_bytes();
    match session
        .send(body, true, Duration::from_secs(1), "help.getConfig")
        .await
    {
        Err(InvocationError::Blocked { name, reason }) => {
            assert_eq!((name, reason.as_str()), ("help.getConfig", "raw"));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(get_config_requests(&server), before);
    session.stop().await;
}
