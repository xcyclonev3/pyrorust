//! Updates from packets to a message handler: session, update state,
//! storage, dispatcher, parsing, handler (pyrofork
//! benchmarks/bench_pipeline.py: the same 2000 channel messages of
//! `tl_samples.py`, from 20 users, without their replies; best of 3). The
//! fake server encrypts and sends the packets over a loopback socket in the
//! same process, so its work is counted too; the session is a file, as
//! pyrofork's `SESSION=file`.
//!
//! Run: `cargo bench -p pyrorust --bench pipeline`

#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "../tests/common/mod.rs"]
mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pyrorust::Handler;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, Reply};
use pyrorust_tl::{enums, types, Deserializable, Serializable};

const COUNT: usize = 2000;

/// pyrofork's 1000 message history (crates/pyrorust-tl/benches/tl_samples.txt).
fn history() -> types::messages::ChannelMessages {
    let line = include_str!("../../pyrorust-tl/benches/tl_samples.txt")
        .lines()
        .find(|l| l.starts_with("history1000 "))
        .unwrap();
    let bytes = hex::decode(&line["history1000 ".len()..]).unwrap();
    match enums::messages::Messages::from_bytes(&bytes).unwrap() {
        enums::messages::Messages::ChannelMessages(h) => *h,
        other => panic!("{other:?}"),
    }
}

fn packets() -> Vec<Vec<u8>> {
    let h = history();
    let user = |id: i64| {
        h.users
            .iter()
            .find(|u| matches!(u, enums::User::User(u) if u.id == id))
            .unwrap()
            .clone()
    };
    (0..COUNT)
        .map(|i| {
            let enums::Message::Message(mut m) = h.messages[i % h.messages.len()].clone() else {
                panic!("not a message")
            };
            m.id = i as i32;
            m.from_id = Some(
                types::PeerUser {
                    user_id: (i % 20) as i64 + 1,
                }
                .into(),
            );
            // Replies are fetched from Telegram.
            m.reply_to = None;
            enums::Updates::from(types::Updates {
                updates: vec![types::UpdateNewChannelMessage {
                    message: enums::Message::Message(m),
                    pts: i as i32,
                    pts_count: 1,
                }
                .into()],
                users: vec![user((i % 20) as i64 + 1)],
                chats: h.chats.clone(),
                date: 0,
                seq: 0,
            })
            .to_bytes()
        })
        .collect()
}

async fn run() -> Duration {
    let server = FakeServer::start(TransportKind::Abridged, common::responder(|_| None))
        .await
        .unwrap();
    let dir = common::WorkDir::new("bench-pipeline");
    let client = common::started(&server, &dir).await;
    let handled = Arc::new(AtomicUsize::new(0));
    let done = Arc::new(tokio::sync::Notify::new());
    let (count, notify) = (handled.clone(), done.clone());
    client.add_handler(
        Handler::message(
            move |_, _| {
                let (count, notify) = (count.clone(), notify.clone());
                async move {
                    if count.fetch_add(1, Ordering::SeqCst) + 1 == COUNT {
                        notify.notify_one();
                    }
                    Ok(())
                }
            },
            None,
        ),
        0,
    );
    let packets = packets();
    let start = Instant::now();
    for p in packets {
        assert!(server.push(Reply::Body(p)));
    }
    tokio::time::timeout(Duration::from_secs(60), done.notified())
        .await
        .expect("every update handled");
    let elapsed = start.elapsed();
    client.stop().await;
    elapsed / COUNT as u32
}

fn main() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let mut best = Duration::MAX;
        for _ in 0..3 {
            best = best.min(run().await);
        }
        let us = best.as_secs_f64() * 1e6;
        println!(
            "update -> handler: {us:.1} us per update ({:.0} updates/s)",
            1e6 / us
        );
    });
}
