//! What many clients in one process cost: memory, file descriptors, tasks and idle CPU.
//!
//! Ignored by default (it needs a high file limit). Run it with, for example:
//!
//! ```sh
//! ulimit -n 65536
//! PYRORUST_SCALE_CLIENTS=1000 cargo test --release -p pyrorust --test scale -- --ignored --nocapture
//! ```
//!
//! The fake server runs in the same process, so the numbers include its side of every connection.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::time::{Duration, Instant};

use pyrorust::Client;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::FakeServer;

use common::{config, responder, session_file, WorkDir, BOT_ID};

fn ps(field: &str) -> String {
    let out = std::process::Command::new("ps")
        .args([
            "-o",
            &format!("{field}="),
            "-p",
            &std::process::id().to_string(),
        ])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn rss_mib() -> f64 {
    ps("rss").parse::<f64>().unwrap_or(0.0) / 1024.0
}

/// CPU time used so far, in seconds.
fn cpu_seconds() -> f64 {
    // [[dd-]hh:]mm:ss.cc
    let time = ps("time");
    let mut total = 0.0;
    for part in time.replace('-', ":").split(':') {
        total = total * 60.0 + part.parse::<f64>().unwrap_or(0.0);
    }
    total
}

fn open_fds() -> usize {
    std::fs::read_dir("/dev/fd").map(|d| d.count()).unwrap_or(0)
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a high file limit: run by hand"]
async fn many_clients() {
    let n: usize = std::env::var("PYRORUST_SCALE_CLIENTS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(200);
    let workers: Option<usize> = std::env::var("PYRORUST_SCALE_WORKERS")
        .ok()
        .and_then(|v| v.parse().ok());
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let metrics = tokio::runtime::Handle::current().metrics();
    let (rss0, fds0, tasks0) = (rss_mib(), open_fds(), metrics.num_alive_tasks());

    let started = Instant::now();
    let mut clients = Vec::with_capacity(n);
    let mut dirs = Vec::with_capacity(n);
    for _ in 0..n {
        let dir = WorkDir::new("scale");
        session_file(&dir, Some(BOT_ID));
        let mut config = config(&server, &dir);
        if let Some(workers) = workers {
            config.workers = workers;
        }
        clients.push(Client::new(config));
        dirs.push(dir);
    }
    let mut starts = tokio::task::JoinSet::new();
    for client in clients.clone() {
        starts.spawn(async move {
            client.connect().await.unwrap();
            client.initialize().await.unwrap();
        });
    }
    while let Some(r) = starts.join_next().await {
        r.unwrap();
    }
    let start_time = started.elapsed();
    let (rss1, fds1, tasks1) = (rss_mib(), open_fds(), metrics.num_alive_tasks());

    let cpu0 = cpu_seconds();
    let idle = Duration::from_secs(10);
    tokio::time::sleep(idle).await;
    let idle_cpu = cpu_seconds() - cpu0;

    println!(
        "clients:          {n} ({:?} workers each)",
        workers.unwrap_or(0)
    );
    println!("start, all:       {start_time:.2?}");
    println!(
        "memory:           {:.1} MiB, {:.1} KiB per client",
        rss1 - rss0,
        (rss1 - rss0) * 1024.0 / n as f64
    );
    println!(
        "file descriptors: {}, {:.1} per client",
        fds1 - fds0,
        (fds1 - fds0) as f64 / n as f64
    );
    println!(
        "tasks:            {}, {:.1} per client",
        tasks1 - tasks0,
        (tasks1 - tasks0) as f64 / n as f64
    );
    println!(
        "idle CPU:         {:.1}% of a core over {idle:?}",
        idle_cpu / idle.as_secs_f64() * 100.0
    );

    let stopped = Instant::now();
    let mut stops = tokio::task::JoinSet::new();
    for client in clients {
        stops.spawn(async move {
            client.terminate().await.unwrap();
            client.disconnect().await.unwrap();
        });
    }
    while let Some(r) = stops.join_next().await {
        r.unwrap();
    }
    println!("stop, all:        {:.2?}", stopped.elapsed());
    tokio::time::sleep(Duration::from_millis(500)).await;
    println!(
        "after stop:       {} tasks, {} file descriptors left",
        metrics.num_alive_tasks().saturating_sub(tasks0),
        open_fds().saturating_sub(fds0)
    );
    for dir in dirs {
        std::fs::remove_dir_all(&dir.0).ok();
    }
}
