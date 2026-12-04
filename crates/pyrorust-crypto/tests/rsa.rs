//! Server RSA keys and textbook RSA encryption (port of pyrogram/crypto/rsa.py).

// Test-only code.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust_crypto::{rsa_encrypt, server_public_key, CryptoError, SERVER_PUBLIC_KEYS};

const VECTORS: &str = include_str!("vectors/pyrofork_rsa.txt");

fn lines(kind: &str) -> impl Iterator<Item = Vec<&'static str>> + '_ {
    VECTORS
        .lines()
        .filter(move |l| l.starts_with(kind))
        .map(|l| l.split(' ').skip(1).collect())
}

#[test]
fn key_table_matches_pyrofork() {
    let expected: Vec<Vec<&str>> = lines("key ").collect();
    assert_eq!(expected.len(), SERVER_PUBLIC_KEYS.len());
    for (key, fields) in SERVER_PUBLIC_KEYS.iter().zip(&expected) {
        assert_eq!(key.fingerprint.to_string(), fields[0]);
        assert_eq!(hex::encode(key.modulus), fields[1]);
        assert_eq!(format!("{:x}", key.exponent), fields[2]);
    }
}

/// The fingerprint is the lower 64 bits of sha1(TL bytes(n) + TL bytes(e)).
#[test]
fn every_server_key_fingerprint_matches_its_modulus() {
    for key in &SERVER_PUBLIC_KEYS {
        assert_eq!(key.computed_fingerprint(), key.fingerprint);
    }
}

#[test]
fn server_public_key_looks_up_by_fingerprint() {
    for key in &SERVER_PUBLIC_KEYS {
        assert_eq!(server_public_key(key.fingerprint), Some(key));
    }
    assert_eq!(server_public_key(42), None);
}

#[test]
fn rsa_encrypt_matches_pyrofork() {
    let mut cases = 0;
    for f in lines("enc ") {
        let fingerprint: i64 = f[0].parse().expect("fingerprint");
        let data = hex::decode(f[1]).expect("hex");
        let out = rsa_encrypt(&data, fingerprint).unwrap();
        assert_eq!(hex::encode(out), f[2], "fingerprint {fingerprint}");
        cases += 1;
    }
    assert_eq!(cases, 18);
}

#[test]
fn rsa_encrypt_rejects_unknown_fingerprint() {
    assert_eq!(
        rsa_encrypt(&[1; 255], 42),
        Err(CryptoError::UnknownFingerprint { fingerprint: 42 })
    );
}

#[test]
fn rsa_encrypt_rejects_oversized_data() {
    let fp = SERVER_PUBLIC_KEYS[0].fingerprint;
    // Longer than the modulus.
    assert_eq!(
        rsa_encrypt(&[1; 257], fp),
        Err(CryptoError::RsaInputTooLarge)
    );
    // As long as the modulus but numerically larger.
    assert_eq!(
        rsa_encrypt(&[0xff; 256], fp),
        Err(CryptoError::RsaInputTooLarge)
    );
}

#[test]
fn rsa_encrypt_pads_short_results_to_256_bytes() {
    // 1^e mod n == 1, which must still come back as 256 big-endian bytes.
    let out = rsa_encrypt(&[1], SERVER_PUBLIC_KEYS[0].fingerprint).unwrap();
    let mut expected = [0u8; 256];
    expected[255] = 1;
    assert_eq!(out, expected);
}
