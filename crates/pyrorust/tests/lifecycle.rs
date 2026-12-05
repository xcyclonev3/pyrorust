//! connect / initialize / terminate / disconnect against the fake server, as
//! pyrofork's methods/auth/{initialize,terminate,disconnect}.py: their
//! checks, what each stops and what each keeps. pyrofork has no offline
//! tests for them; these follow its code.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use pyrorust::{Client, ClientConfig, ClientError, Handler, RawUpdate};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, Reply};
use pyrorust_tl::{enums, functions, types, Identifiable, Serializable};

use common::{
    config, next, peer_user, raw_message, raw_user, responder, session_file, updates, WorkDir,
    BOT_ID, USER_ID,
};

fn recorder(client: &Client) -> tokio::sync::mpsc::UnboundedReceiver<i32> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    client.add_handler(
        Handler::raw_update(move |_client, update: RawUpdate| {
            let tx = tx.clone();
            async move {
                if let enums::Update::UpdateNewMessage(u) = update.update {
                    if let enums::Message::Message(m) = u.message {
                        let _ = tx.send(m.id);
                    }
                }
                Ok(())
            }
        }),
        0,
    );
    rx
}

fn push(id: i32) -> Reply {
    let push = updates(
        vec![types::UpdateNewMessage {
            message: raw_message(id, peer_user(USER_ID), "hi", false),
            pts: 100 + id,
            pts_count: 1,
        }
        .into()],
        vec![raw_user(USER_ID, "Alice", None, false)],
    );
    Reply::Body(push.to_bytes())
}

async fn quiet(rx: &mut tokio::sync::mpsc::UnboundedReceiver<i32>) {
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(rx.try_recv().is_err(), "nothing handled");
}

#[tokio::test]
async fn each_step_checks_the_state_as_pyrofork() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("lifecycle-checks");
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(config(&server, &dir));
    // "Can't initialize a disconnected client" / "Client is already disconnected" /
    // "Client is already terminated".
    assert!(matches!(
        client.initialize().await,
        Err(ClientError::NotConnected)
    ));
    assert!(matches!(
        client.disconnect().await,
        Err(ClientError::NotConnected)
    ));
    assert!(matches!(
        client.terminate().await,
        Err(ClientError::NotInitialized)
    ));

    assert!(client.connect().await.unwrap(), "authorized session");
    assert!(!client.is_initialized());
    assert!(matches!(
        client.terminate().await,
        Err(ClientError::NotInitialized)
    ));
    client.initialize().await.unwrap();
    assert!(client.is_initialized());
    // "Client is already initialized" / "Can't disconnect an initialized client".
    assert!(matches!(
        client.initialize().await,
        Err(ClientError::AlreadyInitialized)
    ));
    assert!(matches!(
        client.disconnect().await,
        Err(ClientError::AlreadyInitialized)
    ));

    client.terminate().await.unwrap();
    assert!(!client.is_initialized());
    // Still connected.
    assert_eq!(client.get_me().await.unwrap().id, BOT_ID);
    assert!(matches!(
        client.terminate().await,
        Err(ClientError::NotInitialized)
    ));
    client.disconnect().await.unwrap();
    assert!(matches!(
        client.get_me().await,
        Err(ClientError::NotConnected)
    ));
    assert!(matches!(
        client.disconnect().await,
        Err(ClientError::NotConnected)
    ));

    // Connected again; start initializes and stop terminates.
    assert!(client.connect().await.unwrap());
    client.disconnect().await.unwrap();
    client.start().await.unwrap();
    assert!(client.is_initialized());
    client.stop().await;
    assert!(!client.is_initialized());
    assert!(matches!(
        client.terminate().await,
        Err(ClientError::NotInitialized)
    ));
    assert!(matches!(
        client.disconnect().await,
        Err(ClientError::NotConnected)
    ));
}

/// terminate (pyrofork's Dispatcher.stop): the queued updates are handled,
/// then the handlers are removed; the client stays connected and the
/// updates go to the handlers added before the next initialize.
#[tokio::test]
async fn terminate_drops_the_handlers_and_keeps_the_connection() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("lifecycle-terminate");
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(config(&server, &dir));
    client.start().await.unwrap();
    let mut before = recorder(&client);
    assert!(server.push(push(1)));
    assert_eq!(next(&mut before).await, 1);

    client.terminate().await.unwrap();
    assert!(before.recv().await.is_none(), "the handlers are gone");
    let mut after = recorder(&client);
    assert!(server.push(push(2)));
    // Queued while connected, handled from the next initialize on.
    quiet(&mut after).await;
    client.initialize().await.unwrap();
    assert_eq!(next(&mut after).await, 2);
    assert!(server.push(push(3)));
    assert_eq!(next(&mut after).await, 3);
    client.stop().await;
}

/// disconnect keeps the handlers (pyrofork's disconnect stops the session
/// alone) and calls the disconnect handler, as its Session.stop does;
/// terminate removes the others.
#[tokio::test]
async fn disconnect_keeps_the_handlers() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("lifecycle-disconnect");
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(config(&server, &dir));
    let disconnects = Arc::new(AtomicUsize::new(0));
    let seen = disconnects.clone();
    client.add_handler(
        Handler::disconnect(move |_client| {
            let seen = seen.clone();
            async move {
                seen.fetch_add(1, Ordering::SeqCst);
            }
        }),
        0,
    );
    let mut handled = recorder(&client);
    client.connect().await.unwrap();
    assert!(server.push(push(5)));
    // Queued, not handled before initialize; dropped with the connection.
    quiet(&mut handled).await;
    client.disconnect().await.unwrap();
    assert_eq!(disconnects.load(Ordering::SeqCst), 1);
    client.connect().await.unwrap();
    client.initialize().await.unwrap();
    // Telegram sends updates once getState is asked.
    client
        .invoke(&functions::updates::GetState {})
        .await
        .unwrap();
    assert!(server.push(push(4)));
    assert_eq!(next(&mut handled).await, 4);
    client.terminate().await.unwrap();
    client.disconnect().await.unwrap();
    // pyrofork's Dispatcher.stop keeps the disconnect handler.
    assert_eq!(disconnects.load(Ordering::SeqCst), 2);
    quiet(&mut handled).await;
}

/// initialize starts the updates watchdog and terminate stops it.
#[tokio::test]
async fn the_watchdog_runs_while_initialized() {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r| {
            if r.constructor_id() == functions::updates::GetState::CONSTRUCTOR_ID {
                seen.fetch_add(1, Ordering::SeqCst);
            }
            None
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("lifecycle-watchdog");
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(ClientConfig {
        updates_watchdog_interval: Duration::from_millis(50),
        ..config(&server, &dir)
    });
    client.connect().await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(calls.load(Ordering::SeqCst), 0, "not before initialize");
    client.initialize().await.unwrap();
    for _ in 0..100 {
        if calls.load(Ordering::SeqCst) >= 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(calls.load(Ordering::SeqCst) >= 2, "the watchdog asks");
    client.terminate().await.unwrap();
    let after = calls.load(Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        calls.load(Ordering::SeqCst),
        after,
        "stopped with terminate"
    );
    client.disconnect().await.unwrap();
}

/// pyrofork's Dispatcher.stop leaves the handlers of a no_updates client.
#[tokio::test]
async fn no_updates_clients_keep_their_handlers() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("lifecycle-no-updates");
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(ClientConfig {
        no_updates: true,
        ..config(&server, &dir)
    });
    let (handler, group) = client.add_handler(Handler::raw_update(|_, _| async { Ok(()) }), 3);
    client.start().await.unwrap();
    client.terminate().await.unwrap();
    client.initialize().await.unwrap();
    client.stop().await;
    assert!(client.remove_handler(&handler, group), "still there");
}
