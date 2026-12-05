//! Takeout sessions (pyrofork's `takeout=True`): a user account starts one
//! with account.initTakeoutSession in `start`, every request then goes in
//! invokeWithTakeout (around invokeWithoutUpdates), and `terminate` / `stop`
//! finish it with account.finishTakeoutSession. pyrofork has no offline
//! tests for it; these follow methods/utilities/start.py,
//! methods/advanced/invoke.py and methods/auth/terminate.py.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use pyrorust::{Client, ClientConfig, ClientError};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_storage::{SqliteStorage, Storage};
use pyrorust_tl::{enums, functions, types, Identifiable, Serializable};

use common::{
    config, raw_user, responder, session_file, WorkDir, BOT_ID, INVOKE_WITHOUT_UPDATES, USER_ID,
};

const INVOKE_WITH_TAKEOUT: u32 = 0xaca9_fd2e;
const TAKEOUT_ID: i64 = -77;

/// A request as sent: its takeout id, whether it was in invokeWithoutUpdates
/// and the request inside.
type Sent = (Option<i64>, bool, u32);

const SEEN: [u32; 5] = [
    functions::account::InitTakeoutSession::CONSTRUCTOR_ID,
    functions::account::FinishTakeoutSession::CONSTRUCTOR_ID,
    functions::updates::GetState::CONSTRUCTOR_ID,
    functions::users::GetUsers::CONSTRUCTOR_ID,
    functions::help::GetConfig::CONSTRUCTOR_ID,
];

struct Fake {
    server: FakeServer,
    sent: Arc<Mutex<Vec<Sent>>>,
    finish_fails: Arc<AtomicBool>,
}

impl Fake {
    async fn start() -> Fake {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let finish_fails = Arc::new(AtomicBool::new(false));
        let base = responder(|r| {
            // A user account: the takeout session is for users only.
            (r.constructor_id() == functions::users::GetUsers::CONSTRUCTOR_ID).then(|| {
                vec![Reply::Result(
                    vec![raw_user(USER_ID, "Alice", None, false)].to_bytes(),
                )]
            })
        });
        let (log, fails) = (sent.clone(), finish_fails.clone());
        let server = FakeServer::start(
            TransportKind::Abridged,
            Arc::new(move |r: &ReceivedRequest| {
                let mut r = r.clone();
                let takeout = (r.constructor_id() == INVOKE_WITH_TAKEOUT).then(|| {
                    let id = i64::from_le_bytes(r.body[4..12].try_into().unwrap());
                    r.body.drain(..12);
                    id
                });
                let no_updates = r.constructor_id() == INVOKE_WITHOUT_UPDATES;
                let inner = if no_updates {
                    u32::from_le_bytes(r.body[4..8].try_into().unwrap())
                } else {
                    r.constructor_id()
                };
                if SEEN.contains(&inner) {
                    log.lock().unwrap().push((takeout, no_updates, inner));
                }
                match inner {
                    functions::account::InitTakeoutSession::CONSTRUCTOR_ID => {
                        let takeout: enums::account::Takeout =
                            types::account::Takeout { id: TAKEOUT_ID }.into();
                        vec![Reply::Result(takeout.to_bytes())]
                    }
                    functions::account::FinishTakeoutSession::CONSTRUCTOR_ID => {
                        if fails.load(Ordering::SeqCst) {
                            vec![Reply::Error(400, "TAKEOUT_INVALID".into())]
                        } else {
                            vec![Reply::Result(true.to_bytes())]
                        }
                    }
                    _ => base(&r),
                }
            }),
        )
        .await
        .unwrap();
        Fake {
            server,
            sent,
            finish_fails,
        }
    }

    fn client(&self, dir: &WorkDir, takeout: bool, no_updates: bool, bot: bool) -> Client {
        session_file(dir, Some(if bot { BOT_ID } else { USER_ID }));
        let mut s = SqliteStorage::open_file(&dir.0.join("test.session")).unwrap();
        s.set_is_bot(Some(bot)).unwrap();
        s.save().unwrap();
        Client::new(ClientConfig {
            takeout,
            no_updates,
            ..config(&self.server, dir)
        })
    }

    /// What was sent since the last call, the requests sent together sorted.
    fn take(&self) -> Vec<Sent> {
        let mut sent: Vec<Sent> = std::mem::take(&mut *self.sent.lock().unwrap());
        sent.retain(|(_, _, id)| *id != functions::help::GetConfig::CONSTRUCTOR_ID);
        sent
    }
}

const INIT: u32 = functions::account::InitTakeoutSession::CONSTRUCTOR_ID;
const FINISH: u32 = functions::account::FinishTakeoutSession::CONSTRUCTOR_ID;
const GET_STATE: u32 = functions::updates::GetState::CONSTRUCTOR_ID;
const GET_USERS: u32 = functions::users::GetUsers::CONSTRUCTOR_ID;

fn sorted(mut v: Vec<Sent>) -> Vec<Sent> {
    v.sort_unstable();
    v
}

#[tokio::test]
async fn a_user_account_exports_through_its_takeout_session() {
    let fake = Fake::start().await;
    let dir = WorkDir::new("takeout-user");
    let client = fake.client(&dir, true, false, false);
    client.start().await.unwrap();
    assert_eq!(client.takeout_id(), Some(TAKEOUT_ID));
    let sent = fake.take();
    // initTakeoutSession itself is not in a takeout; what follows is.
    assert_eq!(sent[0], (None, false, INIT));
    assert_eq!(
        sorted(sent[1..].to_vec()),
        vec![
            (Some(TAKEOUT_ID), false, GET_USERS),
            (Some(TAKEOUT_ID), false, GET_STATE),
        ]
    );
    client
        .invoke(&functions::updates::GetState {})
        .await
        .unwrap();
    assert_eq!(fake.take(), vec![(Some(TAKEOUT_ID), false, GET_STATE)]);
    client.stop().await;
    assert_eq!(fake.take(), vec![(Some(TAKEOUT_ID), false, FINISH)]);
    assert_eq!(client.takeout_id(), None);

    // A new start makes a new takeout session.
    client.start().await.unwrap();
    assert_eq!(fake.take()[0], (None, false, INIT));
    client.terminate().await.unwrap();
    assert_eq!(fake.take(), vec![(Some(TAKEOUT_ID), false, FINISH)]);
    assert_eq!(client.takeout_id(), None);
    client
        .invoke(&functions::updates::GetState {})
        .await
        .unwrap();
    assert_eq!(
        fake.take(),
        vec![(None, false, GET_STATE)],
        "no takeout left"
    );
    client.disconnect().await.unwrap();
}

#[tokio::test]
async fn invoke_without_updates_goes_inside_the_takeout() {
    let fake = Fake::start().await;
    let dir = WorkDir::new("takeout-no-updates");
    let client = fake.client(&dir, true, true, false);
    client.start().await.unwrap();
    let sent = fake.take();
    assert_eq!(sent[0], (None, true, INIT));
    assert_eq!(
        sorted(sent[1..].to_vec()),
        vec![
            (Some(TAKEOUT_ID), true, GET_USERS),
            (Some(TAKEOUT_ID), true, GET_STATE),
        ]
    );
    client.stop().await;
    assert_eq!(fake.take(), vec![(Some(TAKEOUT_ID), true, FINISH)]);
}

#[tokio::test]
async fn bots_and_clients_without_takeout_use_none() {
    for (takeout, bot) in [(true, true), (false, false)] {
        let fake = Fake::start().await;
        let dir = WorkDir::new("takeout-none");
        let client = fake.client(&dir, takeout, false, bot);
        client.start().await.unwrap();
        assert_eq!(client.takeout_id(), None);
        assert_eq!(
            sorted(fake.take()),
            vec![(None, false, GET_USERS), (None, false, GET_STATE)]
        );
        client.stop().await;
        assert_eq!(fake.take(), vec![]);
    }
}

/// pyrofork's terminate raises the error of finishTakeoutSession before
/// anything else; stop goes on (it cannot fail) and drops the takeout.
#[tokio::test]
async fn a_failed_finish_fails_terminate_but_not_stop() {
    let fake = Fake::start().await;
    let dir = WorkDir::new("takeout-finish-fails");
    let client = fake.client(&dir, true, false, false);
    client.start().await.unwrap();
    fake.take();
    fake.finish_fails.store(true, Ordering::SeqCst);
    assert!(matches!(
        client.terminate().await,
        Err(ClientError::Invocation(_))
    ));
    assert!(client.is_initialized());
    assert_eq!(client.takeout_id(), Some(TAKEOUT_ID));
    client.stop().await;
    assert_eq!(
        fake.take(),
        vec![
            (Some(TAKEOUT_ID), false, FINISH),
            (Some(TAKEOUT_ID), false, FINISH)
        ]
    );
    assert_eq!(client.takeout_id(), None);
    assert!(!client.is_initialized());
}
