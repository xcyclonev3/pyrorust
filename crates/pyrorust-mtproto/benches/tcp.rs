//! `ConnectionReader::recv` throughput against a local loopback server
//! sending abridged packets (pyrofork benchmarks/bench_tcp.py: same sizes,
//! counts and output; best of 3).
//!
//! Run: `cargo bench -p pyrorust-mtproto --bench tcp`

#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::time::{Duration, Instant};

use pyrorust_mtproto::connection::{connect, ConnectionConfig};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// A server sending `count` abridged packets of `size` bytes after the
/// transport's tag.
async fn serve(size: usize, count: usize) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut tag = [0u8; 1];
        socket.read_exact(&mut tag).await.unwrap();
        let n = size / 4;
        let mut packet = if n <= 126 {
            vec![n as u8]
        } else {
            let mut h = vec![0x7f];
            h.extend_from_slice(&(n as u32).to_le_bytes()[..3]);
            h
        };
        packet.extend((0..size).map(|i| (i * 31) as u8));
        // Packets written in batches of about 4 MiB, as pyrofork's drain.
        let per_batch = ((4 << 20) / packet.len()).max(1);
        let mut left = count;
        while left > 0 {
            let k = per_batch.min(left);
            socket.write_all(&packet.repeat(k)).await.unwrap();
            left -= k;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    });
    port
}

async fn run(size: usize, count: usize) -> Duration {
    let port = serve(size, count).await;
    let (mut reader, mut writer) =
        connect(&format!("127.0.0.1:{port}"), &ConnectionConfig::default())
            .await
            .unwrap();
    let start = Instant::now();
    for _ in 0..count {
        let data = reader.recv().await.unwrap();
        assert_eq!(data.len(), size);
    }
    let elapsed = start.elapsed();
    writer.close().await.ok();
    elapsed
}

fn main() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        for (size, count) in [(64, 20000), (4096, 10000), (65536, 2000), (1048576, 150)] {
            let mut best = Duration::MAX;
            for _ in 0..3 {
                best = best.min(run(size, count).await);
            }
            let secs = best.as_secs_f64();
            println!(
                "abridged {size:>8} B x {count:>5}: {:8.1} us/packet, {:8.1} MB/s",
                secs / count as f64 * 1e6,
                (size * count) as f64 / secs / 1e6
            );
        }
    });
}
