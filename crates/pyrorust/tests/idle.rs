//! pyrofork's `idle`, `run` and `compose`: they wait for SIGINT, SIGTERM or
//! SIGABRT (D147). A test binary of its own: the signals stay caught.

#![cfg(unix)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::time::Duration;

use pyrorust::{compose, idle, Client, ClientError};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::FakeServer;
use pyrorust_tl::{functions, Identifiable};
use tokio::signal::unix::{signal, Signal, SignalKind};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

use common::{config, responder, session_file, WorkDir, BOT_ID};

/// One test at a time: a signal reaches whichever waits.
static SIGNALS: Mutex<()> = Mutex::const_new(());

fn send(signal: &str) {
    let status = std::process::Command::new("kill")
        .args([&format!("-{signal}"), &std::process::id().to_string()])
        .status()
        .unwrap();
    assert!(status.success());
}

/// Catches the stop signals for the whole test, so that one sent before
/// the waiting began can't end the process.
fn caught() -> Vec<Signal> {
    [
        SignalKind::interrupt(),
        SignalKind::terminate(),
        SignalKind::from_raw(6),
    ]
    .into_iter()
    .map(|kind| signal(kind).unwrap())
    .collect()
}

/// Once `ready` holds and the waiting had time to begin, checks that
/// `waiting` still waits, then sends `signal` until it ends.
async fn signal_when<T>(signal: &str, ready: impl Fn() -> bool, waiting: &JoinHandle<T>) {
    for _ in 0..500 {
        if ready() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(ready(), "not ready for {signal}");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(!waiting.is_finished(), "done before SIG{signal}");
    for _ in 0..100 {
        send(signal);
        tokio::time::sleep(Duration::from_millis(50)).await;
        if waiting.is_finished() {
            return;
        }
    }
    panic!("still waiting after SIG{signal}");
}

fn started(server: &FakeServer) -> bool {
    server
        .requests()
        .iter()
        .any(|r| r.constructor_id() == functions::updates::GetState::CONSTRUCTOR_ID)
}

async fn offline(client: &Client) -> bool {
    matches!(client.ping().await, Err(ClientError::NotConnected))
}

#[tokio::test]
async fn idle_ends_on_each_stop_signal() {
    let _one = SIGNALS.lock().await;
    let _caught = caught();
    for signal in ["INT", "TERM", "ABRT"] {
        let waiting = tokio::spawn(idle());
        signal_when(signal, || true, &waiting).await;
        tokio::time::timeout(Duration::from_secs(5), waiting)
            .await
            .unwrap_or_else(|_| panic!("idle still waits after SIG{signal}"))
            .unwrap();
    }
}

#[tokio::test]
async fn run_starts_waits_and_stops() {
    let _one = SIGNALS.lock().await;
    let _caught = caught();
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("idle-run");
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(config(&server, &dir));
    let running = tokio::spawn({
        let client = client.clone();
        async move { client.run().await }
    });
    signal_when("INT", || started(&server), &running).await;
    let me = tokio::time::timeout(Duration::from_secs(5), running)
        .await
        .expect("run still waits")
        .unwrap()
        .unwrap();
    assert_eq!(me.id, BOT_ID);
    assert!(offline(&client).await);
}

#[tokio::test]
async fn compose_starts_and_stops_every_client() {
    let _one = SIGNALS.lock().await;
    let _caught = caught();
    for sequential in [false, true] {
        let servers = [
            FakeServer::start(TransportKind::Abridged, responder(|_| None))
                .await
                .unwrap(),
            FakeServer::start(TransportKind::Abridged, responder(|_| None))
                .await
                .unwrap(),
        ];
        let dirs = [
            WorkDir::new(&format!("idle-compose-a-{sequential}")),
            WorkDir::new(&format!("idle-compose-b-{sequential}")),
        ];
        let clients: Vec<Client> = servers
            .iter()
            .zip(&dirs)
            .map(|(server, dir)| {
                session_file(dir, Some(BOT_ID));
                Client::new(config(server, dir))
            })
            .collect();
        let running = tokio::spawn({
            let clients = clients.clone();
            async move { compose(&clients, sequential).await }
        });
        signal_when("TERM", || servers.iter().all(started), &running).await;
        tokio::time::timeout(Duration::from_secs(5), running)
            .await
            .expect("compose still waits")
            .unwrap()
            .unwrap();
        for client in &clients {
            assert!(offline(client).await, "sequential: {sequential}");
        }
    }
}

/// A client that can't start ends `compose` with its error, before any
/// wait: no signal is needed.
#[tokio::test]
async fn compose_fails_with_a_client_that_cannot_start() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let good = WorkDir::new("idle-compose-good");
    session_file(&good, Some(BOT_ID));
    // Not logged in, and no bot token: a login is needed.
    let bad = WorkDir::new("idle-compose-bad");
    session_file(&bad, None);
    let clients = [
        Client::new(config(&server, &good)),
        Client::new(config(&server, &bad)),
    ];
    for sequential in [false, true] {
        let error = tokio::time::timeout(Duration::from_secs(5), compose(&clients, sequential))
            .await
            .expect("compose waits")
            .unwrap_err();
        assert!(matches!(error, ClientError::LoginRequired(_)), "{error:?}");
        clients[0].stop().await;
    }
}
