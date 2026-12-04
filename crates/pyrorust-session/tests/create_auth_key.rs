//! Auth key creation with retries (pyrofork Auth.create: MAX_RETRIES = 5, a new connection each time).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::time::Duration;

use pyrorust_crypto::RsaPublicKey;
use pyrorust_mtproto::connection::ConnectionConfig;
use pyrorust_mtproto::encryption::{pack_plain, unpack_plain};
use pyrorust_mtproto::testing::{FakeAuthServer, Misbehaviour};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::{create_auth_key_with_keys, SessionConfig};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn test_key() -> (RsaPublicKey, Vec<u8>) {
    let text = include_str!("../../pyrorust-mtproto/tests/vectors/test_rsa_key.txt");
    let field = |name: &str| {
        let line = text
            .lines()
            .find(|l| l.starts_with(&format!("{name} ")))
            .unwrap();
        hex::decode(&line[name.len() + 1..]).unwrap()
    };
    let mut key = RsaPublicKey {
        fingerprint: 0,
        modulus: field("n").try_into().unwrap(),
        exponent: 65537,
    };
    key.fingerprint = key.computed_fingerprint();
    (key, field("d"))
}

/// Accepts connections; the first `drop_first` are closed at once, the next runs the exchange.
async fn auth_server(
    key: RsaPublicKey,
    d: Vec<u8>,
    drop_first: usize,
) -> (String, tokio::sync::mpsc::UnboundedReceiver<[u8; 256]>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        let mut n = 0;
        while let Ok((mut socket, _)) = listener.accept().await {
            n += 1;
            if n <= drop_first {
                drop(socket);
                continue;
            }
            let mut server = FakeAuthServer::new(key.clone(), d.clone(), Misbehaviour::None, 0);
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
                    let read = socket.read(&mut chunk).await.unwrap();
                    buf.extend_from_slice(&chunk[..read]);
                };
                let answer = server.handle(&unpack_plain(&request).unwrap()).unwrap();
                let mut out = Vec::new();
                codec
                    .encoder
                    .encode(&pack_plain(1, &answer), &mut out)
                    .unwrap();
                socket.write_all(&out).await.unwrap();
            }
            tx.send(server.auth_key().unwrap()).unwrap();
        }
    });
    (address, rx)
}

#[tokio::test]
async fn a_broken_exchange_is_retried_on_a_new_connection() {
    let (key, d) = test_key();
    let (address, mut keys) = auth_server(key.clone(), d, 2).await;
    let config = SessionConfig {
        address: Some(address),
        connection: ConnectionConfig {
            attempts: 1,
            connect_timeout: Duration::from_secs(2),
            ..ConnectionConfig::default()
        },
        ..SessionConfig::default()
    };
    let generated = create_auth_key_with_keys(&config, &[key], 5, Duration::from_millis(10))
        .await
        .unwrap();
    assert_eq!(generated.auth_key.to_bytes(), keys.recv().await.unwrap());
}

#[tokio::test]
async fn retries_are_limited() {
    let (key, d) = test_key();
    let (address, _keys) = auth_server(key.clone(), d, 100).await;
    let config = SessionConfig {
        address: Some(address),
        connection: ConnectionConfig {
            attempts: 1,
            ..ConnectionConfig::default()
        },
        ..SessionConfig::default()
    };
    assert!(
        create_auth_key_with_keys(&config, &[key], 2, Duration::from_millis(10))
            .await
            .is_err()
    );
}
