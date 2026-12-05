//! Downloads and uploads over a simulated network (pyrofork
//! benchmarks/bench_transfer.py and fake_network.py: the same scenarios,
//! round trip times, shared bandwidth of 100 MB/s down and 50 MB/s up,
//! 5 ms of server time, and a session start costing two round trips).
//! The fake server delays each answer as pyrofork's fake network does.
//! Not ported: the download from another data center, whose cost in
//! pyrofork's fake network is a simulated key exchange the fake server here
//! does for real, without delays.
//!
//! Run: `cargo bench -p pyrorust --bench transfer`

#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "../tests/common/mod.rs"]
mod common;

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pyrorust::file_id::{FileId, FileLocation, FileType, MAJOR, MINOR};
use pyrorust::{Client, ClientConfig, DownloadOptions, UploadSource};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

const FILE: usize = 32 << 20;
const DOWN: f64 = 100e6;
const UP: f64 = 50e6;
const SERVER_TIME: Duration = Duration::from_millis(5);

/// The network: round trip time, when each shared link is free again, the
/// size of each file, and the sessions started.
struct Network {
    rtt: Duration,
    down_free: Instant,
    up_free: Instant,
    sizes: HashMap<i64, usize>,
    file: Arc<Vec<u8>>,
}

fn serve(
    net: Arc<Mutex<Network>>,
    starts: Arc<AtomicUsize>,
) -> pyrorust_session::testing::Responder {
    common::responder(move |r: &ReceivedRequest| {
        let mut n = net.lock().unwrap();
        let now = Instant::now();
        let rtt = n.rtt;
        match r.constructor_id() {
            // TCP connect and initConnection.
            common::INVOKE_WITH_LAYER => {
                starts.fetch_add(1, Ordering::SeqCst);
                Some(vec![Reply::After(
                    2 * rtt,
                    Box::new(Reply::Result(hex::decode(common::CONFIG).unwrap())),
                )])
            }
            functions::upload::GetFile::CONSTRUCTOR_ID => {
                let q = functions::upload::GetFile::from_bytes(&r.body).unwrap();
                let enums::InputFileLocation::InputDocumentFileLocation(l) = &q.location else {
                    panic!("{:?}", q.location)
                };
                let size = n.sizes.get(&l.id).copied().unwrap_or(FILE);
                let start = (q.offset as usize).min(size);
                let end = (start + q.limit as usize).min(size);
                let bytes = n.file[start..end].to_vec();
                let at_server = now + rtt / 2 + SERVER_TIME;
                let sent =
                    at_server.max(n.down_free) + Duration::from_secs_f64(bytes.len() as f64 / DOWN);
                n.down_free = sent;
                let file: enums::upload::File = types::upload::File {
                    r#type: enums::storage::FileType::FilePartial,
                    mtime: 0,
                    bytes,
                }
                .into();
                Some(vec![Reply::After(
                    sent + rtt / 2 - now,
                    Box::new(Reply::Result(file.to_bytes())),
                )])
            }
            id @ (functions::upload::SaveFilePart::CONSTRUCTOR_ID
            | functions::upload::SaveBigFilePart::CONSTRUCTOR_ID) => {
                let len = if id == functions::upload::SaveFilePart::CONSTRUCTOR_ID {
                    functions::upload::SaveFilePart::from_bytes(&r.body)
                        .unwrap()
                        .bytes
                        .len()
                } else {
                    functions::upload::SaveBigFilePart::from_bytes(&r.body)
                        .unwrap()
                        .bytes
                        .len()
                };
                let sent = now.max(n.up_free) + Duration::from_secs_f64(len as f64 / UP);
                n.up_free = sent;
                Some(vec![Reply::After(
                    sent + rtt + SERVER_TIME - now,
                    Box::new(Reply::Result(true.to_bytes())),
                )])
            }
            _ => None,
        }
    })
}

fn document(media_id: i64) -> FileId {
    FileId {
        major: MAJOR,
        minor: MINOR,
        file_type: FileType::Document,
        dc_id: 2,
        file_reference: b"r".to_vec(),
        location: FileLocation::Document {
            media_id,
            access_hash: 1,
        },
    }
}

fn data(size: usize) -> Vec<u8> {
    (0..size)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect()
}

struct Bench {
    net: Arc<Mutex<Network>>,
    client: Client,
    server: FakeServer,
    starts: Arc<AtomicUsize>,
    _dir: common::WorkDir,
}

async fn download(b: &Bench, size: usize) {
    let media_id = if size == FILE { 1 } else { size as i64 };
    b.net.lock().unwrap().sizes.insert(media_id, size);
    let mut d = b
        .client
        .get_file(
            &document(media_id),
            DownloadOptions {
                file_size: size as u64,
                ..DownloadOptions::default()
            },
        )
        .await
        .unwrap();
    let mut got = 0;
    while let Some(chunk) = d.next_chunk().await.unwrap() {
        got += chunk.len();
    }
    assert_eq!(got, size);
}

async fn upload(b: &Bench, data: Vec<u8>) {
    b.client
        .save_file(
            UploadSource::Bytes {
                data,
                name: "file.bin".into(),
            },
            None,
        )
        .await
        .unwrap();
}

async fn bench(rtt: Duration, file: Arc<Vec<u8>>) -> Bench {
    let now = Instant::now();
    let net = Arc::new(Mutex::new(Network {
        rtt,
        down_free: now,
        up_free: now,
        sizes: HashMap::new(),
        file,
    }));
    let starts = Arc::new(AtomicUsize::new(0));
    let server = FakeServer::start(TransportKind::Abridged, serve(net.clone(), starts.clone()))
        .await
        .unwrap();
    let dir = common::WorkDir::new("bench-transfer");
    common::session_file(&dir, Some(common::BOT_ID));
    let client = Client::new(ClientConfig {
        no_updates: true,
        ..common::config(&server, &dir)
    });
    client.start().await.unwrap();
    starts.store(0, Ordering::SeqCst);
    Bench {
        net,
        client,
        server,
        starts,
        _dir: dir,
    }
}

async fn scenario<F, Fut>(name: &str, rtt_ms: u64, file: &Arc<Vec<u8>>, run: F) -> Duration
where
    F: FnOnce(Arc<Bench>) -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    let b = Arc::new(bench(Duration::from_millis(rtt_ms), file.clone()).await);
    let start = Instant::now();
    run(b.clone()).await;
    let wall = start.elapsed();
    let in_flight = [
        functions::upload::GetFile::CONSTRUCTOR_ID,
        functions::upload::SaveFilePart::CONSTRUCTOR_ID,
        functions::upload::SaveBigFilePart::CONSTRUCTOR_ID,
    ]
    .iter()
    .map(|&id| b.server.max_outstanding_of(id))
    .max()
    .unwrap_or(0);
    println!(
        "  {name:<44} rtt {rtt_ms:>3} ms: {:7.2} s  starts {:>3}  max_in_flight {in_flight}",
        wall.as_secs_f64(),
        b.starts.load(Ordering::SeqCst)
    );
    b.client.stop().await;
    wall
}

fn main() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let file = Arc::new(data(FILE));
    runtime.block_on(async {
        for rtt in [50, 100, 150] {
            let w = scenario("download 32 MB", rtt, &file, |b| async move {
                download(&b, FILE).await
            })
            .await;
            println!(
                "{:48}-> {:6.1} MB/s",
                "",
                FILE as f64 / w.as_secs_f64() / 1e6
            );
        }
        scenario(
            "20 photos x 200 KB, same DC, one by one",
            100,
            &file,
            |b| async move {
                for _ in 0..20 {
                    download(&b, 200_000).await;
                }
            },
        )
        .await;
        for size in [8usize << 20, 40 << 20] {
            let w = scenario(
                &format!("upload {} MB", size >> 20),
                100,
                &file,
                |b| async move { upload(&b, data(size)).await },
            )
            .await;
            println!(
                "{:48}-> {:6.1} MB/s",
                "",
                size as f64 / w.as_secs_f64() / 1e6
            );
        }
        scenario(
            "20 uploads x 300 KB, one by one",
            100,
            &file,
            |b| async move {
                for i in 0..20 {
                    upload(&b, data(300_000 + i)).await;
                }
            },
        )
        .await;
    });
}
