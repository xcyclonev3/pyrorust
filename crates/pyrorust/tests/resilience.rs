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

/// Users and chats cached by requests reach the disk while the client runs, without an update
/// to trigger it: a crash loses at most the last second of them.
#[tokio::test]
async fn cached_peers_are_saved_while_running() {
    use pyrorust_storage::{SqliteStorage, Storage};
    use pyrorust_tl::{Deserializable, Identifiable};

    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(|r| {
            (r.constructor_id() == functions::contacts::ResolveUsername::CONSTRUCTOR_ID).then(
                || {
                    let asked = functions::contacts::ResolveUsername::from_bytes(&r.body).unwrap();
                    let id = if asked.username == "alice" {
                        USER_ID
                    } else {
                        USER_ID + 1
                    };
                    let resolved: enums::contacts::ResolvedPeer = types::contacts::ResolvedPeer {
                        peer: peer_user(id),
                        chats: vec![],
                        users: vec![raw_user(id, "Someone", Some(&asked.username), false)],
                    }
                    .into();
                    vec![Reply::Result(resolved.to_bytes())]
                },
            )
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("resilience-saved-peers");
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(config(&server, &dir));
    client.connect().await.unwrap();
    // Each is committed a second after it was cached, though nothing else happens: another
    // connection sees it. (That connection needs the write lock, so it opens between commits.)
    for (id, name) in [(USER_ID, "alice"), (USER_ID + 1, "bob")] {
        client.resolve_peer(name).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        let other = SqliteStorage::open_file(&dir.0.join("test.session")).unwrap();
        assert!(other.get_peer_by_id(id).is_ok(), "{name} is on disk");
        drop(other);
    }
    client.disconnect().await.unwrap();
}
