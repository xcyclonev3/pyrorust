//! The TON wallet methods that read, compared byte for byte with every
//! request pyrofork makes and field by field with what it gives
//! (tests/vectors/gen_wallet_vectors.py). The fake server gives pyrofork's
//! answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod story_json;
mod wallet_json;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::TonNft;
use pyrorust::{ClientError, PeerRef};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Identifiable};
use serde_json::{json, Value};

use common::{responder, WorkDir};
use story_json::{client, is_get_me};
use wallet_json as w;

const CHANNEL: i64 = -1_000_000_000_400;

const REQUESTS: [u32; 11] = [
    functions::wallet::GetState::CONSTRUCTOR_ID,
    functions::wallet::GetTransactions::CONSTRUCTOR_ID,
    functions::wallet::GetTransactionsByIDs::CONSTRUCTOR_ID,
    functions::wallet::GetTransactionsByMsgHash::CONSTRUCTOR_ID,
    functions::wallet::GetNfts::CONSTRUCTOR_ID,
    functions::wallet::GetUserAddresses::CONSTRUCTOR_ID,
    functions::wallet::GetBackupHolderDcs::CONSTRUCTOR_ID,
    functions::wallet::GetGaslessInfo::CONSTRUCTOR_ID,
    functions::wallet::GetProofChallenge::CONSTRUCTOR_ID,
    functions::wallet::GetExistingWaltBalance::CONSTRUCTOR_ID,
    functions::toncenter::GetStreamingUrl::CONSTRUCTOR_ID,
];

/// pyrofork's ValueError is `InvalidArgument`, with its message.
fn value_error<T>(r: Result<T, ClientError>, ok: impl FnOnce(T) -> Value) -> Value {
    match r {
        Ok(v) => ok(v),
        Err(ClientError::InvalidArgument(e)) => json!(format!("ValueError: {e}")),
        Err(e) => panic!("{e:?}"),
    }
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if !REQUESTS.contains(&id) || is_get_me(r) {
            return None;
        }
        Some(vec![match answers.lock().unwrap().pop_front() {
            Some(answer) => Reply::Result(hex::decode(answer).unwrap()),
            // A request pyrofork doesn't make fails instead of waiting.
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("wallet-golden");
    let client = client(&server, &dir).await;
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_wallet.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 31);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let c = &client;
        let got = match name {
            "state empty" | "state" | "state no backup" => {
                w::state(&c.get_ton_wallet_state().await.unwrap())
            }
            "transactions" | "transactions empty" => w::transactions(
                &c.get_ton_wallet_transactions(0, "", false, false)
                    .await
                    .unwrap(),
            ),
            "transactions limit" => w::transactions(
                &c.get_ton_wallet_transactions(3, "o", true, false)
                    .await
                    .unwrap(),
            ),
            "transactions pages" => w::transactions(
                &c.get_ton_wallet_transactions(150, "", false, true)
                    .await
                    .unwrap(),
            ),
            "transaction" => {
                w::transactions(&c.get_ton_wallet_transaction(&["in", "out"]).await.unwrap())
            }
            "transaction by hash" => w::transactions(
                &c.get_ton_wallet_transaction_by_msg_hash(&["h1"])
                    .await
                    .unwrap(),
            ),
            "nfts" => w::nfts(&c.get_ton_wallet_nfts(0, "").await.unwrap()),
            "nfts limit" => w::nfts(&c.get_ton_wallet_nfts(25, "x").await.unwrap()),
            "nfts one" => w::nfts(&c.get_ton_wallet_nfts(1, "").await.unwrap()),
            "user addresses" => {
                let users = [PeerRef::Id(8), PeerRef::Id(9), PeerRef::Me];
                let got = c.get_user_ton_wallet_addresses(&users).await.unwrap();
                json!(got.iter().map(|a| w::address(Some(a))).collect::<Vec<_>>())
            }
            "address" => w::address(c.get_address_ton_wallet("EQcid").await.unwrap().as_ref()),
            "address unknown" => {
                w::address(c.get_address_ton_wallet("EQ?").await.unwrap().as_ref())
            }
            "create" | "create none" => {
                w::address(c.create_user_ton_wallet(8).await.unwrap().as_ref())
            }
            "create named" | "create zero" => {
                w::address(c.create_user_ton_wallet(9).await.unwrap().as_ref())
            }
            "create mine" => w::address(
                c.create_user_ton_wallet(PeerRef::Me)
                    .await
                    .unwrap()
                    .as_ref(),
            ),
            "create channel" => value_error(c.create_user_ton_wallet(CHANNEL).await, |a| {
                w::address(a.as_ref())
            }),
            "holder dcs" => {
                let dcs = c.get_ton_wallet_backup_holder_dcs().await.unwrap();
                json!(dcs.iter().map(w::holder).collect::<Vec<_>>())
            }
            "gasless" | "gasless short" | "gasless no relayer" | "gasless none" => w::gasless(
                c.get_ton_wallet_gasless_transfers_info()
                    .await
                    .unwrap()
                    .as_ref(),
            ),
            "challenge" | "challenge no expiry" => {
                w::challenge(&c.get_ton_wallet_ownership_proof_challenge().await.unwrap())
            }
            "bot balance" | "bot balance none" => {
                w::bot_balance(&c.check_wallet_bot_balance().await.unwrap())
            }
            "streaming url" => {
                w::streaming_url(&c.get_ton_center_streaming_api_url().await.unwrap())
            }
            other => panic!("unknown case {other}"),
        };
        let sent: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| hex::encode(&r.body))
            .collect();
        assert_eq!(json!(sent), case["requests"], "{name}: requests");
        assert_eq!(got, case["result"], "{name}: result");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}

/// An NFT whose attributes are an empty list has none, as pyrofork's
/// (pyrofork never sends one, so it isn't a golden case).
#[test]
fn empty_attributes_are_none() {
    let raw: enums::wallet::NftItem = types::wallet::NftItem {
        collection_address: None,
        address: "EQ".into(),
        owner_address: "EQo".into(),
        index: "1".into(),
        name: None,
        description: None,
        image: None,
        image_small: None,
        content_url: None,
        lottie: None,
        attributes: Some(Vec::new()),
        extra: None,
        gift: None,
    }
    .into();
    assert_eq!(TonNft::from_raw(&raw).attributes, None);
}
