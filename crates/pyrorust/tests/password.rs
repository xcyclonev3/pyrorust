//! enable_cloud_password, change_cloud_password and remove_cloud_password,
//! compared with every request pyrofork makes and with what it gives or
//! raises (tests/vectors/gen_password_vectors.py). The fake server gives
//! pyrofork's answers, in order. The new salt and the SRP proof are random:
//! their shape and the new password's verifier are checked, then they are
//! zeroed and the rest compared byte for byte.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::ClientError;
use pyrorust_crypto::{dh_mod_pow, password_hash};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{responder, started, WorkDir};

const REQUESTS: [u32; 2] = [
    functions::account::GetPassword::CONSTRUCTOR_ID,
    functions::account::UpdatePasswordSettings::CONSTRUCTOR_ID,
];

/// Checks then zeroes the random parts of account.updatePasswordSettings:
/// the SRP proof, and the 32 random bytes of the new salt with the verifier
/// of `password` made with them.
fn normalise(body: &[u8], password: Option<&str>) -> Vec<u8> {
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id != functions::account::UpdatePasswordSettings::CONSTRUCTOR_ID {
        return body.to_vec();
    }
    let mut q = functions::account::UpdatePasswordSettings::from_bytes(body).unwrap();
    if let enums::InputCheckPasswordSRP::InputCheckPasswordSRP(c) = &mut q.password {
        assert_eq!((c.A.len(), c.M1.len()), (256, 32));
        c.A = vec![0; 256];
        c.M1 = vec![0; 32];
    }
    let enums::account::PasswordInputSettings::PasswordInputSettings(s) = &mut q.new_settings;
    if let Some(
        enums::PasswordKdfAlgo::PasswordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow(
            a,
        ),
    ) = &mut s.new_algo
    {
        assert_eq!(a.salt1.len(), 3 + 32);
        let x = password_hash(&a.salt1, &a.salt2, password.unwrap().as_bytes());
        let verifier = dh_mod_pow(&a.g.to_be_bytes(), &x, &a.p).unwrap();
        assert_eq!(s.new_password_hash.as_deref(), Some(&verifier[..]));
        a.salt1.truncate(3);
        a.salt1.extend([0; 32]);
        s.new_password_hash = Some(vec![0; 256]);
    }
    q.to_bytes()
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if !REQUESTS.contains(&id) {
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
    let dir = WorkDir::new("password-golden");
    let client = started(&server, &dir).await;
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_password.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 7);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let (result, new_password) = match name {
            "enable" => (
                client
                    .enable_cloud_password("secret", "hint", Some("a@b.c"))
                    .await,
                Some("secret"),
            ),
            "enable plain" | "enable again" => (
                client.enable_cloud_password("secret", "", None).await,
                Some("secret"),
            ),
            "change" => (
                client.change_cloud_password("secret", "newer", "h2").await,
                Some("newer"),
            ),
            "change none" => (
                client.change_cloud_password("secret", "newer", "").await,
                Some("newer"),
            ),
            "remove" | "remove none" => (client.remove_cloud_password("secret").await, None),
            other => panic!("unknown case {other}"),
        };
        let got = match result {
            Ok(v) => json!({"value": v}),
            Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
            Err(e) => panic!("{name}: unexpected error {e:?}"),
        };
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(got, want, "{name}");
        let requests: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| hex::encode(normalise(&r.body, new_password)))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                hex::encode(normalise(
                    &hex::decode(r.as_str().unwrap()).unwrap(),
                    new_password,
                ))
            })
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}
