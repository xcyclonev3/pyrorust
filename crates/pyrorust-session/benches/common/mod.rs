//! A session started against the fake server, for the benchmarks.

use std::sync::Arc;
use std::time::Duration;

use pyrorust_mtproto::connection::ConnectionConfig;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_session::{Session, SessionConfig};

/// pyrofork's `types.config` with no optional field (golden vector).
const CONFIG: &str = "1e241acc000000000700000007000000b57572990700000015c4b51c010000000da1b718000000000700000001730000070000000173000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000001730000070000000700000007000000";
const INVOKE_WITH_LAYER: u32 = 0xda9b0d0d;

/// A fake server answering only initConnection, and a session started on it.
pub async fn started() -> (
    FakeServer,
    Session,
    tokio::sync::mpsc::UnboundedReceiver<Vec<u8>>,
) {
    let server = FakeServer::start(
        TransportKind::Abridged,
        Arc::new(|r: &ReceivedRequest| match r.constructor_id() {
            INVOKE_WITH_LAYER => vec![Reply::Result(hex::decode(CONFIG).unwrap())],
            _ => vec![],
        }),
    )
    .await
    .unwrap();
    let config = SessionConfig {
        address: Some(server.address.clone()),
        connection: ConnectionConfig {
            transport: TransportKind::Abridged,
            attempts: 1,
            ..ConnectionConfig::default()
        },
        start_attempts: Some(1),
        ping_interval: Duration::from_secs(3600),
        ..SessionConfig::default()
    };
    let (session, updates) = Session::new(config, server.auth_key.clone());
    session.start().await.unwrap();
    (server, session, updates)
}

pub fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap()
}
