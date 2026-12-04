//! Port of tgcrypto-pyrofork `tests/cbc/test_cbc.py`, including every NIST
//! CAVP vector in `tests/vectors/cbc/*.rsp` (copied from tgcrypto-pyrofork).

// Test-only code: malformed test vectors should panic.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::Path;

use proptest::prelude::*;
use pyrorust_crypto::{cbc256_decrypt, cbc256_encrypt, CryptoError};

fn h(s: &str) -> Vec<u8> {
    let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    hex::decode(clean).expect("valid hex in test vector")
}

fn arr<const N: usize>(s: &str) -> [u8; N] {
    h(s).try_into().expect("test vector length")
}

// TestCBC256NIST: NIST SP 800-38A F.2.5 / F.2.6.
const NIST_KEY: &str = "603DEB10 15CA71BE 2B73AEF0 857D7781 1F352C07 3B6108D7 2D9810A3 0914DFF4";
const NIST_IV: &str = "00010203 04050607 08090A0B 0C0D0E0F";
const NIST_PLAIN: &str = "6BC1BEE2 2E409F96 E93D7E11 7393172A AE2D8A57 1E03AC9C 9EB76FAC 45AF8E51
                          30C81C46 A35CE411 E5FBC119 1A0A52EF F69F2445 DF4F9B17 AD2B417B E66C3710";
const NIST_CIPHER: &str = "F58C4C04 D6E5F1BA 779EABFB 5F7BFBD6 9CFC4E96 7EDB808D 679F777B C6702C7D
                           39F23369 A9D9BACF A530E263 04231461 B2EB05E2 C39BE9FC DA6C1907 8C6A9D1B";

#[test]
fn cbc256_encrypt_nist() {
    let mut iv = arr(NIST_IV);
    let out = cbc256_encrypt(&h(NIST_PLAIN), &arr(NIST_KEY), &mut iv).unwrap();
    assert_eq!(out, h(NIST_CIPHER));
}

#[test]
fn cbc256_decrypt_nist() {
    let mut iv = arr(NIST_IV);
    let out = cbc256_decrypt(&h(NIST_CIPHER), &arr(NIST_KEY), &mut iv).unwrap();
    assert_eq!(out, h(NIST_PLAIN));
}

/// TestCBC256Cryptography: every COUNT of every CAVP response file. As in the
/// Python test, the field after IV decides the direction: PLAINTEXT first
/// means an encryption case, CIPHERTEXT first a decryption case.
#[test]
fn cbc256_nist_cavp_vectors() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vectors/cbc");
    let mut cases = 0;
    let mut files = 0;
    for entry in std::fs::read_dir(&dir).expect("vectors dir") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("rsp") {
            continue;
        }
        files += 1;
        let text = std::fs::read_to_string(&path).expect("read .rsp");
        for record in text.split("\n\n") {
            let fields: Vec<(&str, &str)> = record
                .lines()
                .filter_map(|line| line.split_once(" = "))
                .collect();
            let [("COUNT", count), ("KEY", key), ("IV", iv), (first, input), (_, output)] =
                fields[..]
            else {
                continue;
            };
            let mut iv: [u8; 16] = arr(iv);
            let key: [u8; 32] = arr(key);
            let result = match first {
                "PLAINTEXT" => cbc256_encrypt(&h(input), &key, &mut iv),
                "CIPHERTEXT" => cbc256_decrypt(&h(input), &key, &mut iv),
                other => panic!("unexpected field {other} in {}", path.display()),
            };
            assert_eq!(
                result.unwrap(),
                h(output),
                "{} {first} COUNT = {count}",
                path.display()
            );
            cases += 1;
        }
    }
    assert_eq!(files, 5, "expected the 5 CAVP files");
    assert_eq!(cases, 830, "every CAVP case must be parsed");
}

/// TestCBC256Chain: the IV is left at the last ciphertext block, so chunked
/// calls equal one call.
#[test]
fn cbc256_chunked_calls_match_one_call() {
    let mut rng = proptest::test_runner::TestRng::deterministic_rng(
        proptest::test_runner::RngAlgorithm::ChaCha,
    );
    for encrypt in [true, false] {
        let f = if encrypt {
            cbc256_encrypt
        } else {
            cbc256_decrypt
        };
        for blocks in (1..40).chain([128, 129, 4100]) {
            let data: Vec<u8> = (0..blocks * 16).map(|_| rng.random()).collect();
            let key: [u8; 32] = rng.random();
            let iv: [u8; 16] = rng.random();

            let mut one_iv = iv;
            let expected = f(&data, &key, &mut one_iv).unwrap();

            let mut cuts: Vec<usize> = (0..4.min(blocks - 1))
                .map(|_| rng.random_range(1..blocks))
                .collect();
            cuts.sort_unstable();
            cuts.dedup();
            let bounds: Vec<usize> = std::iter::once(0).chain(cuts).chain([blocks]).collect();
            let mut chunk_iv = iv;
            let mut result = Vec::new();
            for w in bounds.windows(2) {
                result.extend(f(&data[w[0] * 16..w[1] * 16], &key, &mut chunk_iv).unwrap());
            }

            assert_eq!(result, expected, "encrypt={encrypt} blocks={blocks}");
            assert_eq!(chunk_iv, one_iv);
            let last_cipher = if encrypt { &expected } else { &data };
            assert_eq!(&one_iv[..], &last_cipher[last_cipher.len() - 16..]);
        }
    }
}

#[test]
fn cbc256_rejects_empty_data() {
    let (key, mut iv) = ([0u8; 32], [0u8; 16]);
    assert_eq!(
        cbc256_encrypt(&[], &key, &mut iv),
        Err(CryptoError::EmptyData)
    );
    assert_eq!(
        cbc256_decrypt(&[], &key, &mut iv),
        Err(CryptoError::EmptyData)
    );
}

#[test]
fn cbc256_rejects_data_not_multiple_of_16() {
    let key = [0u8; 32];
    for len in [1, 15, 17] {
        let mut iv = [7u8; 16];
        let data = vec![0u8; len];
        assert_eq!(
            cbc256_encrypt(&data, &key, &mut iv),
            Err(CryptoError::NotBlockAligned { len })
        );
        assert_eq!(
            cbc256_decrypt(&data, &key, &mut iv),
            Err(CryptoError::NotBlockAligned { len })
        );
        assert_eq!(iv, [7u8; 16], "rejected call must not touch the iv");
    }
}

fn blocks() -> impl Strategy<Value = Vec<u8>> {
    (1usize..=64).prop_flat_map(|n| proptest::collection::vec(any::<u8>(), n * 16))
}

proptest! {
    /// TestCBC256Random (encrypt then decrypt).
    #[test]
    fn cbc256_encrypt_then_decrypt_roundtrips(data in blocks(), key in any::<[u8; 32]>(), iv in any::<[u8; 16]>()) {
        let (mut a, mut b) = (iv, iv);
        let enc = cbc256_encrypt(&data, &key, &mut a).unwrap();
        prop_assert_eq!(cbc256_decrypt(&enc, &key, &mut b).unwrap(), data);
    }

    /// TestCBC256Random (decrypt then encrypt).
    #[test]
    fn cbc256_decrypt_then_encrypt_roundtrips(data in blocks(), key in any::<[u8; 32]>(), iv in any::<[u8; 16]>()) {
        let (mut a, mut b) = (iv, iv);
        let dec = cbc256_decrypt(&data, &key, &mut a).unwrap();
        prop_assert_eq!(cbc256_encrypt(&dec, &key, &mut b).unwrap(), data);
    }
}
