//! User login against the fake server (pyrofork's authorize, send_code,
//! sign_in, check_password, log_out; port of tests/test_sent_code.py).
//! The fake server checks the SRP proof with its own computation of the
//! server side, so a wrong client computation cannot pass.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::io::Read;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use num_bigint::BigUint;
use pyrorust::types::{NextCodeType, SentCode, SentCodeType};
use pyrorust::{Client, ClientConfig, ClientError, LoginFuture, LoginInput, StaticLogin};
use pyrorust_crypto::{password_hash, sha256, CURRENT_DH_PRIME};
use pyrorust_errors::RpcErrorKind;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, Reply};
use pyrorust_storage::{SqliteStorage, Storage};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

use common::{config, golden, raw_user, responder, sent, session_file, test_rsa_key, WorkDir};

const USER: i64 = 4242;
const PHONE: &str = "+1 5550000000";

fn account() -> enums::User {
    let enums::User::User(mut u) = raw_user(USER, "Ann", Some("ann"), false) else {
        unreachable!()
    };
    u.is_self = true;
    enums::User::User(u)
}

fn authorization() -> Vec<u8> {
    let a: enums::auth::Authorization = types::auth::Authorization {
        setup_password_required: false,
        otherwise_relogin_days: None,
        tmp_sessions: None,
        future_auth_token: None,
        user: account(),
    }
    .into();
    a.to_bytes()
}

fn sent_code(kind: enums::auth::SentCodeType) -> Vec<u8> {
    let s: enums::auth::SentCode = types::auth::SentCode {
        r#type: kind,
        phone_code_hash: "hash".into(),
        next_type: Some(enums::auth::CodeType::CodeTypeCall),
        timeout: Some(60),
    }
    .into();
    s.to_bytes()
}

fn missed_call() -> enums::auth::SentCodeType {
    types::auth::SentCodeTypeMissedCall {
        prefix: "+1555".into(),
        length: 5,
    }
    .into()
}

/// Answers the user login requests; getUsers answers with the user account.
fn login_responder(
    extra: impl Fn(u32, &[u8]) -> Option<Vec<Reply>> + Send + Sync + 'static,
) -> pyrorust_session::testing::Responder {
    responder(move |r| {
        if let Some(replies) = extra(r.constructor_id(), &r.body) {
            return Some(replies);
        }
        match r.constructor_id() {
            functions::auth::SendCode::CONSTRUCTOR_ID => {
                Some(vec![Reply::Result(sent_code(missed_call()))])
            }
            functions::users::GetUsers::CONSTRUCTOR_ID => {
                Some(vec![Reply::Result(vec![account()].to_bytes())])
            }
            _ => None,
        }
    })
}

fn static_login(code: &str, password: Option<&str>) -> StaticLogin {
    StaticLogin {
        phone_number: PHONE.into(),
        phone_code: code.into(),
        password: password.map(Into::into),
    }
}

/// test_sent_code.py: every code type of the schema parses and is described.
#[test]
fn every_sent_code_type_parses_and_has_a_description() {
    let gz = include_bytes!("../../pyrorust-tl/tests/vectors/pyrofork_combinators.txt.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(&gz[..])
        .read_to_string(&mut text)
        .unwrap();
    let mut kinds = Vec::new();
    for line in text.lines() {
        if line.starts_with("types.auth.sentCodeType") && line.contains(" unset ") {
            let name = line.split(' ').next().unwrap();
            let raw =
                enums::auth::SentCodeType::from_bytes(&golden(&format!("{name} unset"))).unwrap();
            let kind = SentCodeType::from_raw(&raw);
            assert!(!kind.description().is_empty(), "{name}");
            kinds.push(kind);
        }
    }
    assert_eq!(kinds.len(), 11);
    kinds.dedup();
    assert_eq!(kinds.len(), 11, "one type per constructor");
    assert_eq!(
        SentCodeType::MissedCall.description(),
        "phone missed call (the code is the last digits of the calling number)"
    );
}

#[test]
fn sent_codes_parse() {
    let enums::auth::SentCode::SentCode(raw) =
        enums::auth::SentCode::from_bytes(&sent_code(missed_call())).unwrap()
    else {
        panic!("not a sentCode")
    };
    assert_eq!(
        SentCode::from_raw(&raw),
        SentCode {
            kind: SentCodeType::MissedCall,
            phone_code_hash: "hash".into(),
            next_type: Some(NextCodeType::Call),
            timeout: Some(60),
            length: Some(5),
        }
    );
}

/// test_login_with_a_code_sent_by_missed_call: phone, code, signed in.
#[tokio::test]
async fn users_log_in_with_a_code() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        login_responder(|id, _| {
            (id == functions::auth::SignIn::CONSTRUCTOR_ID)
                .then(|| vec![Reply::Result(authorization())])
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("login");
    session_file(&dir, None);
    let client = Client::new(config(&server, &dir));
    let me = client
        .start_with_login(&static_login("12345", None))
        .await
        .unwrap();
    assert_eq!(me.id, USER);
    let codes: Vec<functions::auth::SendCode> = sent(&server);
    assert_eq!(codes[0].phone_number, "1 5550000000", "strip(' +')");
    assert_eq!(codes[0].api_id, 12345);
    let sign_ins: Vec<functions::auth::SignIn> = sent(&server);
    assert_eq!(sign_ins.len(), 1);
    assert_eq!(sign_ins[0].phone_code_hash, "hash");
    assert_eq!(sign_ins[0].phone_code.as_deref(), Some("12345"));
    client.stop().await;
    let storage = SqliteStorage::open_file(&dir.0.join("test.session")).unwrap();
    assert_eq!(storage.user_id().unwrap(), Some(USER));
    assert_eq!(storage.is_bot().unwrap(), Some(false));
}

/// pyrofork send_code: PHONE_MIGRATE_X moves to DC X with a new key, then sends again.
#[tokio::test]
async fn phone_migrate_moves_the_login() {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let (rsa, d) = test_rsa_key();
    let server = FakeServer::start_with_key_exchange(
        TransportKind::Abridged,
        login_responder(move |id, _| match id {
            functions::auth::SendCode::CONSTRUCTOR_ID
                if seen.fetch_add(1, Ordering::SeqCst) == 0 =>
            {
                Some(vec![Reply::Error(303, "PHONE_MIGRATE_5".into())])
            }
            functions::auth::SignIn::CONSTRUCTOR_ID => Some(vec![Reply::Result(authorization())]),
            _ => None,
        }),
        rsa.clone(),
        d,
    )
    .await
    .unwrap();
    let dir = WorkDir::new("phone-migrate");
    session_file(&dir, None);
    let client = Client::new(ClientConfig {
        server_keys: vec![rsa],
        ..config(&server, &dir)
    });
    client.connect().await.unwrap();
    let code = client.send_code(PHONE).await.unwrap();
    assert_eq!(code.kind, SentCodeType::MissedCall);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(server.key_exchanges(), 1);
    assert_eq!(client.with_storage(|s| s.dc_id()).unwrap().unwrap(), 5);
    client.stop().await;
}

/// The server side of SRP for a password, as Telegram computes it.
struct SrpServer {
    salt1: Vec<u8>,
    salt2: Vec<u8>,
    g: u32,
    v: BigUint,
    b: BigUint,
    big_b: [u8; 256],
}

fn pad(x: &BigUint) -> [u8; 256] {
    let bytes = x.to_bytes_be();
    let mut out = [0u8; 256];
    out[256 - bytes.len()..].copy_from_slice(&bytes);
    out
}

impl SrpServer {
    fn new(password: &str) -> SrpServer {
        let p = BigUint::from_bytes_be(&CURRENT_DH_PRIME);
        let (salt1, salt2, g) = (vec![1u8; 40], vec![2u8; 16], 3u32);
        let x = BigUint::from_bytes_be(&password_hash(&salt1, &salt2, password.as_bytes()));
        let gb = BigUint::from(g);
        let v = gb.modpow(&x, &p);
        let k = BigUint::from_bytes_be(&sha256(&[&CURRENT_DH_PRIME, &pad(&gb)]));
        let b = BigUint::from_bytes_be(&[0x5b; 256]);
        let big_b = pad(&((k * &v + gb.modpow(&b, &p)) % &p));
        SrpServer {
            salt1,
            salt2,
            g,
            v,
            b,
            big_b,
        }
    }

    fn password(&self) -> Vec<u8> {
        let enums::account::Password::Password(mut p) =
            enums::account::Password::from_bytes(&golden("types.account.password unset")).unwrap();
        p.has_password = true;
        p.hint = Some("the usual".into());
        p.current_algo = Some(
            types::PasswordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow {
                salt1: self.salt1.clone(),
                salt2: self.salt2.clone(),
                g: self.g as i32,
                p: CURRENT_DH_PRIME.to_vec(),
            }
            .into(),
        );
        p.srp_B = Some(self.big_b.to_vec());
        p.srp_id = Some(777);
        enums::account::Password::Password(p).to_bytes()
    }

    /// Whether the client's A and M1 prove the password.
    fn verify(&self, a: &[u8], m1: &[u8]) -> bool {
        let p = BigUint::from_bytes_be(&CURRENT_DH_PRIME);
        let a_int = BigUint::from_bytes_be(a);
        let u = BigUint::from_bytes_be(&sha256(&[a, &self.big_b]));
        let s = (a_int * self.v.modpow(&u, &p)).modpow(&self.b, &p);
        let k = sha256(&[&pad(&s)]);
        let hp = sha256(&[&CURRENT_DH_PRIME]);
        let hg = sha256(&[&pad(&BigUint::from(self.g))]);
        let xored: Vec<u8> = hp.iter().zip(hg.iter()).map(|(l, r)| l ^ r).collect();
        let expected = sha256(&[
            &xored,
            &sha256(&[&self.salt1]),
            &sha256(&[&self.salt2]),
            a,
            &self.big_b,
            &k,
        ]);
        expected[..] == *m1
    }
}

/// A server for an account with two-step verification ("secret").
async fn password_server() -> FakeServer {
    let srp = Arc::new(SrpServer::new("secret"));
    FakeServer::start(
        TransportKind::Abridged,
        login_responder(move |id, body| match id {
            functions::auth::SignIn::CONSTRUCTOR_ID => {
                Some(vec![Reply::Error(401, "SESSION_PASSWORD_NEEDED".into())])
            }
            functions::account::GetPassword::CONSTRUCTOR_ID => {
                Some(vec![Reply::Result(srp.password())])
            }
            functions::auth::CheckPassword::CONSTRUCTOR_ID => {
                let check = functions::auth::CheckPassword::from_bytes(body).unwrap();
                let enums::InputCheckPasswordSRP::InputCheckPasswordSRP(c) = check.password else {
                    panic!("no SRP check")
                };
                assert_eq!(c.srp_id, 777);
                Some(vec![if srp.verify(&c.A, &c.M1) {
                    Reply::Result(authorization())
                } else {
                    Reply::Error(400, "PASSWORD_HASH_INVALID".into())
                }])
            }
            _ => None,
        }),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn two_step_verification_proves_the_password_with_srp() {
    let server = password_server().await;
    let dir = WorkDir::new("2fa");
    session_file(&dir, None);
    let client = Client::new(config(&server, &dir));
    let me = client
        .start_with_login(&static_login("12345", Some("secret")))
        .await
        .unwrap();
    assert_eq!(me.id, USER);
    assert_eq!(client.get_password_hint().await.unwrap(), "the usual");
    client.stop().await;
}

#[tokio::test]
async fn a_wrong_password_is_rejected() {
    let server = password_server().await;
    let dir = WorkDir::new("2fa-wrong");
    session_file(&dir, None);
    let client = Client::new(config(&server, &dir));
    let error = client
        .start_with_login(&static_login("12345", Some("guess")))
        .await
        .unwrap_err();
    assert!(
        error
            .rpc()
            .is_some_and(|e| e.is(RpcErrorKind::PasswordHashInvalid)),
        "{error:?}"
    );
    // A failed start disconnects.
    assert!(matches!(
        client.get_me().await,
        Err(ClientError::NotConnected)
    ));
    let missing = Client::new(config(&server, &dir));
    assert!(matches!(
        missing.start_with_login(&static_login("12345", None)).await,
        Err(ClientError::LoginRequired(_))
    ));
}

/// An interactive input: answers from queues, records rejections.
#[derive(Default)]
struct Queue {
    codes: Mutex<VecDeque<&'static str>>,
    rejected: Mutex<Vec<String>>,
}

impl LoginInput for Queue {
    fn phone_number(&self) -> LoginFuture<'_, String> {
        Box::pin(async { Ok(PHONE.to_string()) })
    }

    fn code<'a>(&'a self, sent: &'a SentCode) -> LoginFuture<'a, String> {
        Box::pin(async move {
            assert_eq!(sent.kind, SentCodeType::MissedCall);
            Ok(self.codes.lock().unwrap().pop_front().unwrap().to_string())
        })
    }

    fn password<'a>(&'a self, _hint: &'a str) -> LoginFuture<'a, String> {
        Box::pin(async { Err(ClientError::LoginRequired("no password")) })
    }

    fn rejected(&self, error: ClientError) -> Result<(), ClientError> {
        let name = error.rpc().map(|e| e.message.clone()).unwrap_or_default();
        self.rejected.lock().unwrap().push(name);
        Ok(())
    }
}

/// pyrofork authorize(): a wrong code (BadRequest) is asked again.
#[tokio::test]
async fn a_wrong_code_is_asked_again() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        login_responder(|id, body| {
            (id == functions::auth::SignIn::CONSTRUCTOR_ID).then(|| {
                let request = functions::auth::SignIn::from_bytes(body).unwrap();
                vec![if request.phone_code.as_deref() == Some("12345") {
                    Reply::Result(authorization())
                } else {
                    Reply::Error(400, "PHONE_CODE_INVALID".into())
                }]
            })
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("wrong-code");
    session_file(&dir, None);
    let client = Client::new(config(&server, &dir));
    let input = Queue::default();
    input.codes.lock().unwrap().extend(["00000", "12345"]);
    assert_eq!(client.start_with_login(&input).await.unwrap().id, USER);
    assert_eq!(*input.rejected.lock().unwrap(), ["PHONE_CODE_INVALID"]);
    assert_eq!(sent::<functions::auth::SignIn>(&server).len(), 2);
    client.stop().await;
}

/// pyrofork sign_in: numbers without an account cannot sign up.
#[tokio::test]
async fn unregistered_numbers_are_phone_number_unoccupied() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        login_responder(|id, _| {
            (id == functions::auth::SignIn::CONSTRUCTOR_ID).then(|| {
                let a: enums::auth::Authorization = types::auth::AuthorizationSignUpRequired {
                    terms_of_service: None,
                }
                .into();
                vec![Reply::Result(a.to_bytes())]
            })
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("sign-up");
    session_file(&dir, None);
    let client = Client::new(config(&server, &dir));
    client.connect().await.unwrap();
    let sent = client.send_code(PHONE).await.unwrap();
    let error = client
        .sign_in(PHONE, &sent.phone_code_hash, "12345")
        .await
        .unwrap_err();
    let rpc = error.rpc().unwrap();
    assert!(rpc.is(RpcErrorKind::PhoneNumberUnoccupied));
    assert_eq!(rpc.caused_by.as_deref(), Some("auth.signIn"));
    client.stop().await;
}

/// pyrofork log_out: logs out, stops and deletes the session file.
#[tokio::test]
async fn log_out_deletes_the_session_file() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        login_responder(|id, _| {
            (id == functions::auth::LogOut::CONSTRUCTOR_ID).then(|| {
                let out: enums::auth::LoggedOut = types::auth::LoggedOut {
                    future_auth_token: None,
                }
                .into();
                vec![Reply::Result(out.to_bytes())]
            })
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("log-out");
    session_file(&dir, Some(USER));
    let client = Client::new(config(&server, &dir));
    client.start().await.unwrap();
    let file = client.session_file().unwrap();
    assert!(file.exists());
    client.log_out().await.unwrap();
    assert!(!file.exists());
    assert!(matches!(
        client.get_me().await,
        Err(ClientError::NotConnected)
    ));
    assert_eq!(sent::<functions::auth::LogOut>(&server).len(), 1);
}
