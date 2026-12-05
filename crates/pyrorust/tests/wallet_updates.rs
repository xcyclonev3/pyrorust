//! The wallet updates, the wallet service messages and the wallet card of a
//! chat, compared field by field with pyrofork's
//! (tests/vectors/gen_wallet_update_vectors.py): the updates as its
//! dispatcher parses them, with their handler.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod story_json;
mod wallet_json;

use std::collections::HashMap;

use pyrorust::dispatcher::{RawUpdate, Update};
use pyrorust::types::{Chat, Message};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::FakeServer;
use pyrorust_tl::{enums, Deserializable};
use serde_json::{json, Value};

use common::{raw_user, responder, WorkDir};
use story_json::{client, floats, upper};
use wallet_json as w;

fn vectors() -> Value {
    serde_json::from_str(include_str!("vectors/pyrofork_wallet_updates.json")).unwrap()
}

fn raw<T: Deserializable>(case: &Value, field: &str) -> T {
    T::from_bytes(&hex::decode(case[field].as_str().unwrap()).unwrap()).unwrap()
}

#[tokio::test]
async fn updates_match_pyrofork() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("wallet-updates");
    let client = client(&server, &dir).await;
    let vectors = vectors();
    let cases = vectors["updates"].as_array().unwrap();
    assert_eq!(cases.len(), 7);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        let update = RawUpdate {
            update: raw(case, "update"),
            users: HashMap::new(),
            chats: HashMap::new(),
        };
        let (handler, got) = match client.parse_update(&update).await {
            Some(Update::TonWalletState(s)) => ("TonWalletStateHandler", w::state(&s)),
            Some(Update::TonWalletGaslessTransfersInfo(i)) => {
                ("TonWalletGaslessTransfersInfoHandler", w::gasless(Some(&i)))
            }
            Some(Update::TonConnectSession(s)) => ("TonConnectSessionHandler", w::session(&s)),
            Some(Update::TonConnectPendingDisconnect(d)) => (
                "TonConnectPendingDisconnectHandler",
                json!({"session_ids": d.session_ids}),
            ),
            other => panic!("{name}: {other:?}"),
        };
        assert_eq!(handler, case["handler"], "{name}: handler");
        assert_eq!(got, case["result"], "{name}: result");
    }
}

#[test]
fn service_messages_match_pyrofork() {
    let vectors = vectors();
    let cases = vectors["messages"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    let users = HashMap::from([(8, raw_user(8, "Bob", Some("bob"), false))]);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        let m = Message::from_raw(&raw(case, "message"), &users, &HashMap::new());
        let got = json!([
            upper(format!("{:?}", m.service.unwrap())),
            w::transfer(m.ton_wallet_transfer.as_deref()),
            w::request(m.ton_connect_request.as_deref()),
        ]);
        assert_eq!(got, case["result"], "{name}");
    }
}

#[test]
fn wallet_cards_match_pyrofork() {
    let vectors = vectors();
    let cases = vectors["chats"].as_array().unwrap();
    assert_eq!(cases.len(), 3);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        let full: enums::users::UserFull = raw(case, "full");
        let chat = Chat::from_user_full(&full);
        let got = w::card(chat.ton_wallet_card.as_deref());
        assert_eq!(floats(got), floats(case["result"].clone()), "{name}");
    }
}

/// Each wallet update reaches its handlers, past their filter, and no
/// other handler.
#[tokio::test]
async fn handlers_get_their_updates() {
    use std::sync::{Arc, Mutex};

    use pyrorust::filters::Filter;
    use pyrorust::types::{
        TonConnectPendingDisconnect, TonConnectSession, TonWalletGaslessTransfersInfo,
        TonWalletState,
    };
    use pyrorust::{Client, ClientConfig, Dispatcher, Handler};

    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let mut d = Dispatcher::default();
    let push = |l: &Arc<Mutex<Vec<String>>>, s: String| l.lock().unwrap().push(s);
    let l = log.clone();
    d.add_handler(
        Handler::ton_wallet_state(
            move |_, s| {
                let l = l.clone();
                async move {
                    push(&l, format!("state {:?}", s.balance));
                    Ok(())
                }
            },
            Some(Filter::new(|s: &TonWalletState| s.balance.is_some())),
        ),
        0,
    );
    let l = log.clone();
    d.add_handler(
        Handler::ton_wallet_gasless_transfers_info(
            move |_, i| {
                let l = l.clone();
                async move {
                    push(&l, format!("gasless {}", i.left_count));
                    Ok(())
                }
            },
            Some(Filter::new(|i: &TonWalletGaslessTransfersInfo| {
                i.is_available
            })),
        ),
        1,
    );
    let l = log.clone();
    d.add_handler(
        Handler::ton_connect_session(
            move |_, s| {
                let l = l.clone();
                async move {
                    push(&l, format!("session {}", s.id));
                    Ok(())
                }
            },
            Some(Filter::new(|s: &TonConnectSession| s.id != 0)),
        ),
        2,
    );
    let l = log.clone();
    d.add_handler(
        Handler::ton_connect_pending_disconnect(
            move |_, p| {
                let l = l.clone();
                async move {
                    push(&l, format!("disconnect {:?}", p.session_ids));
                    Ok(())
                }
            },
            Some(Filter::new(|p: &TonConnectPendingDisconnect| {
                !p.session_ids.is_empty()
            })),
        ),
        3,
    );
    let client = Client::new(ClientConfig::new("wallet-handlers", 1, "x"));
    let raw = RawUpdate {
        update: enums::Update::UpdateConfig,
        users: HashMap::new(),
        chats: HashMap::new(),
    };
    let updates = [
        Update::TonWalletState(Box::default()),
        Update::TonWalletState(Box::new(TonWalletState {
            balance: Some(5),
            ..TonWalletState::default()
        })),
        Update::TonWalletGaslessTransfersInfo(Box::default()),
        Update::TonWalletGaslessTransfersInfo(Box::new(TonWalletGaslessTransfersInfo {
            is_available: true,
            left_count: 2,
            ..TonWalletGaslessTransfersInfo::default()
        })),
        Update::TonConnectSession(Box::default()),
        Update::TonConnectSession(Box::new(TonConnectSession {
            id: 7,
            ..TonConnectSession::default()
        })),
        Update::TonConnectPendingDisconnect(TonConnectPendingDisconnect::default()),
        Update::TonConnectPendingDisconnect(TonConnectPendingDisconnect {
            session_ids: vec![1, 2],
        }),
    ];
    for update in &updates {
        d.dispatch(&client, &raw, Some(update)).await;
    }
    assert_eq!(
        *log.lock().unwrap(),
        [
            "state Some(5)",
            "gasless 2",
            "session 7",
            "disconnect [1, 2]"
        ]
    );
    let names = [
        Handler::ton_wallet_state(|_, _| async { Ok(()) }, None),
        Handler::ton_wallet_gasless_transfers_info(|_, _| async { Ok(()) }, None),
        Handler::ton_connect_session(|_, _| async { Ok(()) }, None),
        Handler::ton_connect_pending_disconnect(|_, _| async { Ok(()) }, None),
    ]
    .iter()
    .map(|h| format!("{h:?}"))
    .collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            "Handler::TonWalletState",
            "Handler::TonWalletGaslessTransfersInfo",
            "Handler::TonConnectSession",
            "Handler::TonConnectPendingDisconnect"
        ]
    );
}
