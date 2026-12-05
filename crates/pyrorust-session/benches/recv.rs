//! Update packets received by a session, decrypted, checked and handed to
//! its updates channel (pyrofork benchmarks/bench_recv.py: same updates,
//! sizes, counts and output; best of 3). pyrofork runs `handle_packet` on
//! packets made in advance; here the fake server encrypts and sends them
//! over a loopback socket in the same process, so its work is counted too.
//!
//! Run: `cargo bench -p pyrorust-session --bench recv`

#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::{Duration, Instant};

use pyrorust_session::testing::Reply;
use pyrorust_tl::{enums, types, Serializable};

fn main() {
    common::runtime().block_on(async {
        for (size, count) in [
            (100, 4000),
            (4000, 3000),
            (16000, 1500),
            (60000, 600),
            (200000, 200),
        ] {
            let mut best = Duration::MAX;
            for _ in 0..3 {
                let (server, session, mut updates) = common::started().await;
                let bodies: Vec<Vec<u8>> = (0..count)
                    .map(|i| {
                        enums::Updates::from(types::UpdateShortMessage {
                            out: false,
                            mentioned: false,
                            media_unread: false,
                            silent: false,
                            id: i,
                            user_id: 7,
                            message: "x".repeat(size),
                            pts: i,
                            pts_count: 1,
                            date: 1,
                            fwd_from: None,
                            via_bot_id: None,
                            reply_to: None,
                            entities: None,
                            ttl_period: None,
                        })
                        .to_bytes()
                    })
                    .collect();
                let start = Instant::now();
                for body in bodies {
                    assert!(server.push(Reply::Body(body)));
                }
                for _ in 0..count {
                    updates.recv().await.unwrap();
                }
                best = best.min(start.elapsed() / count as u32);
                session.stop().await;
            }
            println!(
                "update packet {size:>7} B: {:8.1} us per packet",
                best.as_secs_f64() * 1e6
            );
        }
    });
}
