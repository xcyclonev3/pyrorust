//! A client keeps working through what its handlers and the network do to it: panicking
//! handlers, many updates at once.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use pyrorust::{Client, Handler, HandlerPanic, RawUpdate};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, Reply};
use pyrorust_tl::{enums, functions, types, Serializable};

use common::{
    config, next, peer_user, raw_message, raw_user, responder, session_file, updates, WorkDir,
    BOT_ID, USER_ID,
};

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

fn message_id(update: &RawUpdate) -> Option<i32> {
    match &update.update {
        enums::Update::UpdateNewMessage(u) => match &u.message {
            enums::Message::Message(m) => Some(m.id),
            _ => None,
        },
        _ => None,
    }
}

/// More panics than workers: every worker survives them, and later updates are still handled.
#[tokio::test]
async fn panicking_handlers_do_not_stop_the_updates() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("resilience-panics");
    session_file(&dir, Some(BOT_ID));
    let mut config = config(&server, &dir);
    config.workers = 2;
    let client = Client::new(config);
    let (tx, mut handled) = tokio::sync::mpsc::unbounded_channel();
    client.add_handler(
        Handler::raw_update(move |_client, update: RawUpdate| {
            let tx = tx.clone();
            async move {
                let id = message_id(&update).unwrap_or_default();
                if id < 10 {
                    panic!("handler bug on message {id}");
                }
                let _ = tx.send(id);
                Ok(())
            }
        }),
        0,
    );
    let panics = Arc::new(AtomicUsize::new(0));
    let seen = panics.clone();
    client.add_handler(
        Handler::error(move |_client, _update, error| {
            let seen = seen.clone();
            async move {
                if error.downcast_ref::<HandlerPanic>().is_some() {
                    seen.fetch_add(1, Ordering::SeqCst);
                }
                true
            }
        }),
        0,
    );
    client.connect().await.unwrap();
    client.initialize().await.unwrap();
    client
        .invoke(&functions::updates::GetState {})
        .await
        .unwrap();
    for id in 1..=5 {
        assert!(server.push(push(id)));
    }
    assert!(server.push(push(10)));
    assert_eq!(next(&mut handled).await, 10);
    // The error handlers saw each panic as a HandlerPanic (two workers: maybe after message 10).
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while panics.load(Ordering::SeqCst) < 5 {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("five panics reach the error handlers");
    assert_eq!(panics.load(Ordering::SeqCst), 5);
    client.terminate().await.unwrap();
    client.disconnect().await.unwrap();
}
