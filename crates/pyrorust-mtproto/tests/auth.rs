//! Auth key generation against a fake server holding a test RSA key.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust_crypto::RsaPublicKey;
use pyrorust_mtproto::auth::{self, AuthError};
use pyrorust_mtproto::connection::{connect, ConnectionConfig};
use pyrorust_mtproto::encryption::{pack_plain, unpack_plain, RandomError};
use pyrorust_mtproto::testing::{FakeAuthServer, Misbehaviour};
use pyrorust_mtproto::transport::TransportKind;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn test_key() -> (RsaPublicKey, Vec<u8>) {
    let text = include_str!("vectors/test_rsa_key.txt");
    let field = |name: &str| {
        let line = text
            .lines()
            .find(|l| l.starts_with(&format!("{name} ")))
            .unwrap();
        hex::decode(&line[name.len() + 1..])
            .unwrap_or_else(|_| hex::decode(format!("0{}", &line[name.len() + 1..])).unwrap())
    };
    let modulus: [u8; 256] = field("n").try_into().unwrap();
    let mut key = RsaPublicKey {
        fingerprint: 0,
        modulus,
        exponent: 65537,
    };
    key.fingerprint = key.computed_fingerprint();
    (key, field("d"))
}

/// Deterministic "random" bytes.
fn counter_rng() -> impl FnMut(&mut [u8]) -> Result<(), RandomError> {
    let mut n = 0u8;
    move |buf: &mut [u8]| {
        for b in buf.iter_mut() {
            n = n.wrapping_mul(31).wrapping_add(17);
            *b = n;
        }
        Ok(())
    }
}

fn exchange(misbehaviour: Misbehaviour) -> (Result<auth::GeneratedKey, AuthError>, FakeAuthServer) {
    let (key, d) = test_key();
    let mut server = FakeAuthServer::new(key.clone(), d, misbehaviour, 1_700_000_100);
    let mut rng = counter_rng();
    let result = (|| {
        let (s1, req) = auth::step1(&mut rng)?;
        let (s2, req) = auth::step2(
            s1,
            &server.handle(&req).unwrap(),
            std::slice::from_ref(&key),
            &mut rng,
        )?;
        let (s3, req) = auth::step3(s2, &server.handle(&req).unwrap(), 1_700_000_000, &mut rng)?;
        auth::finish(s3, &server.handle(&req).unwrap())
    })();
    (result, server)
}

#[test]
fn client_and_server_agree_on_the_key() {
    let (result, server) = exchange(Misbehaviour::None);
    let key = result.unwrap();
    assert_eq!(key.auth_key.to_bytes(), server.auth_key().unwrap());
    assert_eq!(key.time_offset, 100);
    assert_ne!(key.first_salt, 0);
}

#[test]
fn every_misbehaviour_is_caught() {
    let cases = [
        (Misbehaviour::WrongNonce, "Check"),
        (Misbehaviour::UnknownFingerprint, "UnknownFingerprints"),
        (Misbehaviour::PrimePq, "Crypto"),
        (Misbehaviour::DhParamsFail, "Refused"),
        (Misbehaviour::WrongDhPrime, "Crypto"),
        (Misbehaviour::BadGA, "Crypto"),
        (Misbehaviour::BadAnswerHash, "Check"),
        (Misbehaviour::DhGenFail, "Refused"),
        (Misbehaviour::BadNewNonceHash, "Check"),
    ];
    for (misbehaviour, expected) in cases {
        let (result, _) = exchange(misbehaviour);
        let err = result.expect_err(&format!("{misbehaviour:?} must fail"));
        let kind = format!("{err:?}");
        assert!(kind.starts_with(expected), "{misbehaviour:?}: {kind}");
    }
}

#[test]
fn the_dh_checks_run_before_g_b_is_sent() {
    // With a bad g_a the client must fail in step 3, i.e. never produce set_client_DH_params.
    let (key, d) = test_key();
    let mut server = FakeAuthServer::new(key.clone(), d, Misbehaviour::BadGA, 0);
    let mut rng = counter_rng();
    let (s1, req) = auth::step1(&mut rng).unwrap();
    let (s2, req) = auth::step2(s1, &server.handle(&req).unwrap(), &[key], &mut rng).unwrap();
    assert!(auth::step3(s2, &server.handle(&req).unwrap(), 0, &mut rng).is_err());
}

#[tokio::test]
async fn the_exchange_runs_over_tcp() {
    let (key, d) = test_key();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let server_key = key.clone();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut server = FakeAuthServer::new(server_key, d, Misbehaviour::None, 0);
        let mut codec = TransportKind::Abridged.codec_with_nonce(None).unwrap();
        let mut tag = [0u8; 1];
        socket.read_exact(&mut tag).await.unwrap();
        let mut buf = Vec::new();
        for _ in 0..3 {
            let request = loop {
                if let Some(p) = codec.decoder.decode(&mut buf).unwrap() {
                    break p;
                }
                let mut chunk = [0u8; 4096];
                let n = socket.read(&mut chunk).await.unwrap();
                buf.extend_from_slice(&chunk[..n]);
            };
            let body = unpack_plain(&request).unwrap();
            let answer = server.handle(&body).unwrap();
            let mut out = Vec::new();
            codec
                .encoder
                .encode(&pack_plain(1, &answer), &mut out)
                .unwrap();
            socket.write_all(&out).await.unwrap();
        }
        server.auth_key().unwrap()
    });
    let cfg = ConnectionConfig {
        transport: TransportKind::Abridged,
        attempts: 1,
        ..ConnectionConfig::default()
    };
    let (mut reader, mut writer) = connect(&addr, &cfg).await.unwrap();
    let generated = auth::generate_auth_key_with_keys(&mut reader, &mut writer, &[key])
        .await
        .unwrap();
    assert_eq!(generated.auth_key.to_bytes(), server.await.unwrap());
}
