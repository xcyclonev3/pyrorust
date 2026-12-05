//! `Session::send` without waiting for answers: message creation, packing
//! and writing to the connection (pyrofork benchmarks/bench_send.py: same
//! requests, counts and output; best of 3). pyrofork hands the payload to a
//! connection that drops it; here it goes over a loopback socket to the fake
//! server, which reads it in the same process.
//!
//! Run: `cargo bench -p pyrorust-session --bench send`

#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::{Duration, Instant};

use pyrorust_tl::{functions, types, Serializable};

fn main() {
    let random = |n: usize| (0..n).map(|i| (i * 131 % 251) as u8).collect::<Vec<u8>>();
    let requests: Vec<(&str, Vec<u8>, usize)> = vec![
        ("ping", functions::Ping { ping_id: 1 }.to_bytes(), 5000),
        (
            "sendMessage 300 chars",
            functions::messages::SendMessage {
                no_webpage: false,
                silent: false,
                background: false,
                clear_draft: false,
                noforwards: false,
                update_stickersets_order: false,
                invert_media: false,
                allow_paid_floodskip: false,
                peer: types::InputPeerSelf {}.into(),
                reply_to: None,
                message: "x".repeat(300),
                random_id: 1,
                reply_markup: None,
                entities: None,
                schedule_date: None,
                schedule_repeat_period: None,
                send_as: None,
                quick_reply_shortcut: None,
                effect: None,
                allow_paid_stars: None,
                suggested_post: None,
                rich_message: None,
            }
            .to_bytes(),
            5000,
        ),
        (
            "saveFilePart 512 KiB",
            functions::upload::SaveFilePart {
                file_id: 1,
                file_part: 0,
                bytes: random(524288),
            }
            .to_bytes(),
            200,
        ),
        (
            "saveBigFilePart 1 MiB",
            functions::upload::SaveBigFilePart {
                file_id: 1,
                file_part: 0,
                file_total_parts: 9,
                bytes: random(1048576),
            }
            .to_bytes(),
            120,
        ),
    ];
    common::runtime().block_on(async {
        for (name, body, n) in requests {
            let mut best = Duration::MAX;
            for _ in 0..3 {
                let (_server, session, _updates) = common::started().await;
                let start = Instant::now();
                for _ in 0..n {
                    session
                        .send(body.clone(), false, Duration::from_secs(15), name)
                        .await
                        .unwrap();
                }
                best = best.min(start.elapsed() / n as u32);
                session.stop().await;
            }
            println!("{name:<24} {:9.1} us per send", best.as_secs_f64() * 1e6);
        }
    });
}
