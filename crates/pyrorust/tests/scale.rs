//! What many clients in one process cost: memory, file descriptors, tasks and idle CPU.
//!
//! Ignored by default (it needs a high file limit). Run it with, for example:
//!
//! ```sh
//! ulimit -n 61440
//! PYRORUST_SCALE_CLIENTS=10000 PYRORUST_SCALE_STARTS=100 cargo test --release -p pyrorust --test scale -- --ignored --nocapture
//! ```
//!
//! The fake server runs in the same process, so the numbers include its side of every connection.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::time::{Duration, Instant};

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use pyrorust::{Client, Handler, RawUpdate};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, Reply};
use pyrorust_tl::{types, Serializable};

use common::{
    config, peer_user, raw_message, raw_user, responder, session_file, updates, WorkDir, BOT_ID,
    USER_ID,
};

/// New message `id` from a user, in the order of the account's updates (`pts`).
fn new_message(id: i32) -> Reply {
    let push = updates(
        vec![types::UpdateNewMessage {
            message: raw_message(id, peer_user(USER_ID), "hi", false),
            pts: 1 + id,
            pts_count: 1,
        }
        .into()],
        vec![raw_user(USER_ID, "Alice", None, false)],
    );
    Reply::Body(push.to_bytes())
}

/// Runs `ps` on this process. Through a shell started before the clients: with tens of thousands
/// of files open, this process can no longer start one.
struct Ps {
    stdin: std::process::ChildStdin,
    stdout: std::io::BufReader<std::process::ChildStdout>,
    _shell: std::process::Child,
}

impl Ps {
    fn start() -> Ps {
        use std::process::{Command, Stdio};
        let mut shell = Command::new("sh")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        Ps {
            stdin: shell.stdin.take().unwrap(),
            stdout: std::io::BufReader::new(shell.stdout.take().unwrap()),
            _shell: shell,
        }
    }

    fn field(&mut self, field: &str) -> String {
        use std::io::{BufRead, Write};
        writeln!(self.stdin, "ps -o {field}= -p {}", std::process::id()).unwrap();
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        line.trim().to_string()
    }

    /// Memory in use: macOS's physical footprint where there is one (its resident size leaves out
    /// the pages it compresses), the resident size elsewhere.
    fn memory_mib(&mut self) -> f64 {
        use std::io::{BufRead, Write};
        writeln!(
            self.stdin,
            "echo \"$(footprint -p {} 2>/dev/null | awk '/phys_footprint:/ {{ print $2, $3; exit }}')\"",
            std::process::id()
        )
        .unwrap();
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        let mut parts = line.split_whitespace();
        if let (Some(n), Some(unit)) = (parts.next(), parts.next()) {
            if let Ok(n) = n.parse::<f64>() {
                return match unit {
                    "KB" => n / 1024.0,
                    "GB" => n * 1024.0,
                    _ => n,
                };
            }
        }
        self.field("rss").parse::<f64>().unwrap_or(0.0) / 1024.0
    }

    /// CPU time used so far, in seconds.
    fn cpu_seconds(&mut self) -> f64 {
        // [[dd-]hh:]mm:ss.cc
        let time = self.field("time");
        let mut total = 0.0;
        for part in time.replace('-', ":").split(':') {
            total = total * 60.0 + part.parse::<f64>().unwrap_or(0.0);
        }
        total
    }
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
    let cache_size: Option<usize> = std::env::var("PYRORUST_SCALE_CACHE")
        .ok()
        .and_then(|v| v.parse().ok());
    let updates_each: usize = std::env::var("PYRORUST_SCALE_UPDATES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let rounds_count: usize = std::env::var("PYRORUST_SCALE_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3);
    let concurrent_starts: usize = std::env::var("PYRORUST_SCALE_STARTS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100);
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    server.forget_requests();
    let mut ps = Ps::start();
    let metrics = tokio::runtime::Handle::current().metrics();
    let (rss0, fds0, tasks0) = (ps.memory_mib(), open_fds(), metrics.num_alive_tasks());

    let handled = Arc::new(AtomicUsize::new(0));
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
        if let Some(size) = cache_size {
            config.max_message_cache_size = size;
        }
        let client = Client::new(config);
        let handled = handled.clone();
        client.add_handler(
            Handler::raw_update(move |_client, _update: RawUpdate| {
                handled.fetch_add(1, Ordering::Relaxed);
                async { Ok(()) }
            }),
            0,
        );
        clients.push(client);
        dirs.push(dir);
    }
    // Started in batches, as the guide advises: all at once, they overflow the listening queue
    // (128 connections on macOS) and back off.
    let gate = std::sync::Arc::new(tokio::sync::Semaphore::new(concurrent_starts));
    let mut starts = tokio::task::JoinSet::new();
    for client in clients.clone() {
        let gate = gate.clone();
        starts.spawn(async move {
            let _turn = gate.acquire_owned().await.unwrap();
            client.connect().await.unwrap();
            client.initialize().await.unwrap();
        });
    }
    while let Some(r) = starts.join_next().await {
        r.unwrap();
    }
    let start_time = started.elapsed();
    let (rss1, fds1, tasks1) = (ps.memory_mib(), open_fds(), metrics.num_alive_tasks());

    let cpu0 = ps.cpu_seconds();
    let idle = Duration::from_secs(10);
    tokio::time::sleep(idle).await;
    let idle_cpu = ps.cpu_seconds() - cpu0;

    // Rounds of updates: the memory after each shows whether it settles (what the allocator
    // keeps for the next round) or keeps growing (a leak).
    let mut rounds = Vec::new();
    for round in 0..rounds_count {
        if updates_each == 0 {
            break;
        }
        let before = handled.load(Ordering::Relaxed);
        let begun = Instant::now();
        for i in 1..=updates_each {
            let id = i32::try_from(round * updates_each + i).unwrap();
            assert_eq!(server.push_all(&new_message(id)), n);
        }
        let all = n * updates_each;
        tokio::time::timeout(Duration::from_secs(300), async {
            while handled.load(Ordering::Relaxed) < before + all {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("every update handled");
        let took = begun.elapsed();
        // Settled: the queues and buffers of the burst are freed.
        tokio::time::sleep(Duration::from_secs(2)).await;
        rounds.push((all, took, ps.memory_mib()));
    }

    println!(
        "clients:          {n} ({:?} workers each)",
        workers.unwrap_or(0)
    );
    println!("start, all:       {start_time:.2?} ({concurrent_starts} at a time)");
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

    for (round, (all, took, after)) in rounds.into_iter().enumerate() {
        println!(
            "round {}:          {all} updates ({updates_each} per client) in {took:.2?}, {:.0}/s; \
             memory {:+.1} MiB since idle",
            round + 1,
            all as f64 / took.as_secs_f64(),
            after - rss1
        );
    }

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
