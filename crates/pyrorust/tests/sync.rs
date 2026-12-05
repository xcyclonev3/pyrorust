//! Synchronous calls (pyrofork `pyrogram.sync`, D177): a client started and
//! used from plain threads through `sync::block_on`, its tasks running on
//! the process-wide runtime between calls; and `block_on` called from
//! inside other runtimes.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use pyrorust::sync;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::FakeServer;

use common::{responder, started, WorkDir, BOT_ID};

#[test]
fn a_client_used_without_async() {
    let server = sync::block_on(FakeServer::start(
        TransportKind::Abridged,
        responder(|_| None),
    ))
    .unwrap()
    .unwrap();
    let dir = WorkDir::new("sync-client");
    let client = sync::block_on(started(&server, &dir)).unwrap();
    // Between the calls the session keeps running on the main runtime.
    std::thread::sleep(std::time::Duration::from_millis(50));
    let me = sync::block_on(client.get_me()).unwrap().unwrap();
    assert_eq!(me.id, BOT_ID);
    // From another thread too, as pyrofork's calls outside the main thread.
    let again = std::thread::scope(|s| {
        s.spawn(|| sync::block_on(client.get_me()).unwrap().unwrap())
            .join()
            .unwrap()
    });
    assert_eq!(again.id, BOT_ID);
    sync::block_on(client.stop()).unwrap();
    assert!(std::ptr::eq(
        sync::runtime().unwrap(),
        sync::runtime().unwrap()
    ));
}

#[tokio::test]
async fn inside_a_single_threaded_runtime() {
    let got = sync::block_on(async {
        tokio::task::yield_now().await;
        7
    })
    .unwrap();
    assert_eq!(got, 7);
}

#[tokio::test(flavor = "multi_thread")]
async fn inside_a_multi_threaded_runtime() {
    let got = sync::block_on(async {
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        "done"
    })
    .unwrap();
    assert_eq!(got, "done");
}
