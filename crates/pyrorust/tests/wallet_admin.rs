//! The TON wallet methods that change it or send, compared byte for byte
//! with every request pyrofork makes and field by field with what it gives
//! (tests/vectors/gen_wallet_admin_vectors.py). The fake server gives
//! pyrofork's answers, in order. The SRP proof of a password and the random
//! id of a transfer are zeroed, as the generator's.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod story_json;
mod wallet_json;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::TonWalletOwnershipProof;
use pyrorust::{Client, ClientConfig, ClientError, PeerRef};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{config, me, responder, session_file, test_rsa_key, WorkDir, BOT_ID};
use story_json::{client, is_get_me};
use wallet_json as w;

const CHANNEL: i64 = -1_000_000_000_400;
const DATE: i32 = 1_700_000_000;

const REQUESTS: [u32; 9] = [
    functions::account::GetPassword::CONSTRUCTOR_ID,
    functions::wallet::ReplaceWallet::CONSTRUCTOR_ID,
    functions::wallet::EnableBackup::CONSTRUCTOR_ID,
    functions::wallet::DisableBackup::CONSTRUCTOR_ID,
    functions::wallet::ExportSecretPhrase::CONSTRUCTOR_ID,
    functions::wallet::FetchEncryptedSecretPhrasePart::CONSTRUCTOR_ID,
    functions::wallet::SendTransfer::CONSTRUCTOR_ID,
    functions::help::GetConfig::CONSTRUCTOR_ID,
    functions::toncenter::PerformApiRequest::CONSTRUCTOR_ID,
];

fn zero_password(password: &mut Option<enums::InputCheckPasswordSRP>) {
    if let Some(enums::InputCheckPasswordSRP::InputCheckPasswordSRP(c)) = password {
        assert_eq!(c.srp_id, 99, "the SRP id of the password");
        c.A = vec![0; c.A.len()];
        c.M1 = vec![0; c.M1.len()];
    }
}

/// The request as the generator writes it: its random parts zeroed.
fn written(body: &[u8]) -> String {
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    let body = match id {
        _ if id == functions::wallet::ReplaceWallet::CONSTRUCTOR_ID => {
            let mut q = functions::wallet::ReplaceWallet::from_bytes(body).unwrap();
            zero_password(&mut q.password);
            q.to_bytes()
        }
        _ if id == functions::wallet::DisableBackup::CONSTRUCTOR_ID => {
            let mut q = functions::wallet::DisableBackup::from_bytes(body).unwrap();
            zero_password(&mut q.password);
            q.to_bytes()
        }
        _ if id == functions::wallet::ExportSecretPhrase::CONSTRUCTOR_ID => {
            let mut q = functions::wallet::ExportSecretPhrase::from_bytes(body).unwrap();
            zero_password(&mut q.password);
            q.to_bytes()
        }
        _ if id == functions::wallet::SendTransfer::CONSTRUCTOR_ID => {
            let mut q = functions::wallet::SendTransfer::from_bytes(body).unwrap();
            q.random_id = 0;
            q.to_bytes()
        }
        _ => body.to_vec(),
    };
    hex::encode(body)
}

/// pyrofork's ValueError is `InvalidArgument`, with its message.
fn value_error<T>(r: Result<T, ClientError>, ok: impl FnOnce(T) -> Value) -> Value {
    match r {
        Ok(v) => ok(v),
        Err(ClientError::InvalidArgument(e)) => json!(format!("ValueError: {e}")),
        Err(e) => panic!("{e:?}"),
    }
}

fn proof(key: usize, signature: usize) -> TonWalletOwnershipProof {
    TonWalletOwnershipProof {
        public_key: (0..32u8).collect::<Vec<_>>()[..key.min(32)].to_vec(),
        timestamp: DATE,
        signature: (0..signature)
            .map(|i| if i < 64 { i as u8 } else { b'x' })
            .collect(),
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
    let dir = WorkDir::new("wallet-admin-golden");
    let client = client(&server, &dir).await;
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_wallet_admin.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 25);
    let key: Vec<u8> = (0..32).collect();
    let good = proof(32, 64);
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
        let state = |r: Result<_, ClientError>| value_error(r, |s| w::state(&s));
        let got = match name {
            "delete" => state(c.delete_ton_wallet(None).await),
            "delete with password" => state(c.delete_ton_wallet(Some("secret")).await),
            "delete empty password" => state(c.delete_ton_wallet(Some("")).await),
            "replace" => state(
                c.replace_ton_wallet(&good, Some(b"anchor"), Some("secret"))
                    .await,
            ),
            "replace no anchor" => state(c.replace_ton_wallet(&good, Some(b""), None).await),
            "replace bad key" => state(
                c.replace_ton_wallet(&proof(31, 64), None, Some("secret"))
                    .await,
            ),
            "enable backup" => state(
                c.enable_ton_wallet_backup(vec![b"one".to_vec(), b"two".to_vec()], None)
                    .await,
            ),
            "enable backup with proof" => state(
                c.enable_ton_wallet_backup(vec![b"p".to_vec()], Some(&good))
                    .await,
            ),
            "enable backup bad signature" => state(
                c.enable_ton_wallet_backup(vec![b"p".to_vec()], Some(&proof(32, 65)))
                    .await,
            ),
            "disable backup" => state(c.disable_ton_wallet_backup(None).await),
            "disable backup with password" => {
                state(c.disable_ton_wallet_backup(Some("secret")).await)
            }
            "disable backup with proof" => {
                state(c.disable_ton_wallet_backup_with_proof(&good).await)
            }
            "disable backup bad key" => {
                state(c.disable_ton_wallet_backup_with_proof(&proof(31, 64)).await)
            }
            "export phrase" => w::phrase_parts(
                &c.export_ton_wallet_secret_phrase(Some("secret"))
                    .await
                    .unwrap(),
            ),
            "export phrase no password" => {
                w::phrase_parts(&c.export_ton_wallet_secret_phrase(None).await.unwrap())
            }
            "phrase part" => json!(hex::encode(
                c.get_ton_wallet_encrypted_secret_phrase_part("tok", &key, 2)
                    .await
                    .unwrap()
            )),
            "transfer" => w::transfer_result(
                c.send_ton_wallet_transfer(b"normal", Some(b"gasless"), Some(PeerRef::Id(8)))
                    .await
                    .unwrap()
                    .as_ref(),
            ),
            "transfer short" => w::transfer_result(
                c.send_ton_wallet_transfer(b"normal", Some(b""), None)
                    .await
                    .unwrap()
                    .as_ref(),
            ),
            "transfer none" => w::transfer_result(
                c.send_ton_wallet_transfer(b"normal", None, Some(PeerRef::Me))
                    .await
                    .unwrap()
                    .as_ref(),
            ),
            "transfer channel" => value_error(
                c.send_ton_wallet_transfer(b"normal", None, Some(PeerRef::Id(CHANNEL)))
                    .await,
                |t| w::transfer_result(t.as_ref()),
            ),
            "toncenter get" => json!(c
                .send_ton_center_api_request("getBalance", Some("a=1"), None)
                .await
                .unwrap()),
            "toncenter post" => json!(c
                .send_ton_center_api_request("send", None, Some("{}"))
                .await
                .unwrap()),
            "toncenter empty" => json!(c
                .send_ton_center_api_request("x", Some(""), None)
                .await
                .unwrap()),
            "toncenter empty payload" => json!(c
                .send_ton_center_api_request("x", None, Some(""))
                .await
                .unwrap()),
            "toncenter both" => value_error(
                c.send_ton_center_api_request("x", Some("q"), Some("p"))
                    .await,
                |s| json!(s),
            ),
            other => panic!("unknown case {other}"),
        };
        let sent: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| written(&r.body))
            .collect();
        assert_eq!(json!(sent), case["requests"], "{name}: requests");
        assert_eq!(got, case["result"], "{name}: result");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}

/// The secret phrase's token stays out of `Debug`, as pyrofork's
/// MASKED_ATTRIBUTES keep it out of its text.
#[test]
fn phrase_token_is_masked() {
    let parts = pyrorust::types::TonWalletSecretPhraseParts {
        token: "very-secret".into(),
        dc_ids: vec![1],
    };
    let text = format!("{parts:?}");
    assert!(!text.contains("very-secret"), "{text}");
    assert!(text.contains("dc_ids: [1]"), "{text}");
}

fn count(server: &FakeServer, id: u32) -> usize {
    server
        .requests()
        .iter()
        .filter(|r| r.constructor_id() == id)
        .count()
}

/// A phrase part is fetched from the data center asked for, and TON Center
/// requests run on the config's web file data center, read once: each with
/// a session of its own, as pyrofork's get_session.
#[tokio::test]
async fn other_data_centers_get_their_session() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_wallet_admin.json")).unwrap();
    let answer = |case: &str, n: usize| {
        let case = vectors["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["case"] == case)
            .unwrap();
        hex::decode(case["answers"][n].as_str().unwrap()).unwrap()
    };
    let enums::Config::Config(mut webfile) =
        enums::Config::from_bytes(&answer("toncenter get", 0)).unwrap();
    webfile.webfile_dc_id = 4;
    let config_answer = enums::Config::Config(webfile).to_bytes();
    let (part, response) = (answer("phrase part", 0), answer("toncenter post", 0));
    let serve = responder(move |r: &ReceivedRequest| match r.constructor_id() {
        functions::auth::ExportAuthorization::CONSTRUCTOR_ID => {
            let e: enums::auth::ExportedAuthorization = types::auth::ExportedAuthorization {
                id: 1,
                bytes: b"x".to_vec(),
            }
            .into();
            Some(vec![Reply::Result(e.to_bytes())])
        }
        functions::auth::ImportAuthorization::CONSTRUCTOR_ID => {
            let a: enums::auth::Authorization = types::auth::Authorization {
                setup_password_required: false,
                otherwise_relogin_days: None,
                tmp_sessions: None,
                future_auth_token: None,
                user: me(),
            }
            .into();
            Some(vec![Reply::Result(a.to_bytes())])
        }
        functions::help::GetConfig::CONSTRUCTOR_ID => {
            Some(vec![Reply::Result(config_answer.clone())])
        }
        functions::wallet::FetchEncryptedSecretPhrasePart::CONSTRUCTOR_ID => {
            Some(vec![Reply::Result(part.clone())])
        }
        functions::toncenter::PerformApiRequest::CONSTRUCTOR_ID => {
            Some(vec![Reply::Result(response.clone())])
        }
        _ => None,
    });
    let (rsa, d) = test_rsa_key();
    let server =
        FakeServer::start_with_key_exchange(TransportKind::Abridged, serve, rsa.clone(), d)
            .await
            .unwrap();
    let dir = WorkDir::new("wallet-other-dc");
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(ClientConfig {
        server_keys: vec![rsa],
        ..config(&server, &dir)
    });
    client.start().await.unwrap();
    let exported = || -> Vec<i32> {
        common::sent::<functions::auth::ExportAuthorization>(&server)
            .iter()
            .map(|e| e.dc_id)
            .collect()
    };

    let key: Vec<u8> = (0..32).collect();
    let got = client
        .get_ton_wallet_encrypted_secret_phrase_part("tok", &key, 3)
        .await
        .unwrap();
    assert_eq!(got, b"encrypted");
    assert_eq!(exported(), [3]);
    for _ in 0..2 {
        let got = client
            .send_ton_center_api_request("send", None, Some("{}"))
            .await
            .unwrap();
        assert_eq!(got, r#"{"ok": true}"#);
    }
    // The config was read once; data center 4 got one session for both.
    assert_eq!(exported(), [3, 4]);
    assert_eq!(
        count(&server, functions::help::GetConfig::CONSTRUCTOR_ID),
        1
    );
    assert_eq!(
        count(
            &server,
            functions::toncenter::PerformApiRequest::CONSTRUCTOR_ID
        ),
        2
    );
    client.stop().await;
}
