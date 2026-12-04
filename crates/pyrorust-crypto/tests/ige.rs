//! Port of tgcrypto-pyrofork `tests/ige/test_ige.py`.

// Test-only code: malformed test vectors should panic.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use proptest::prelude::*;
use pyrorust_crypto::{ige256_decrypt, ige256_encrypt, CryptoError};

fn h(s: &str) -> Vec<u8> {
    hex::decode(s).expect("valid hex in test vector")
}

fn arr<const N: usize>(s: &str) -> [u8; N] {
    h(s).try_into().expect("test vector length")
}

// TestIGE256KnownAnswer: computed with pyca/cryptography (AES-256-ECB) and the MTProto IGE definition.
const KEY: &str = "000102030405060708090A0B0C0D0E0F101112131415161718191A1B1C1D1E1F";
const IV: &str = "202122232425262728292A2B2C2D2E2F303132333435363738393A3B3C3D3E3F";
const PLAINTEXT: &str = "030A11181F262D343B424950575E656C737A81888F969DA4ABB2B9C0C7CED5DC\
                         E3EAF1F8FF060D141B222930373E454C535A61686F767D848B9299A0A7AEB5BC";
const CIPHERTEXT: &str = "62DDE7A435AFBC7BC6B16A3B7DE42D3EAEB02459B457BF8EA35B5A86E0FB4E58\
                          93593375F49AB3B91E6E1CFF638A85F9500B4EACC2A0F85AD429FA84C07271C2";

fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

#[test]
fn ige256_encrypt_known_answer() {
    let out = ige256_encrypt(&h(&clean(PLAINTEXT)), &arr(KEY), &arr(IV)).unwrap();
    assert_eq!(out, h(&clean(CIPHERTEXT)));
}

#[test]
fn ige256_decrypt_known_answer() {
    let out = ige256_decrypt(&h(&clean(CIPHERTEXT)), &arr(KEY), &arr(IV)).unwrap();
    assert_eq!(out, h(&clean(PLAINTEXT)));
}

/// TestIGE256Prefix: each output block depends only on the blocks before it.
#[test]
fn ige256_output_of_prefix_is_prefix_of_output() {
    let mut rng = proptest::test_runner::TestRng::deterministic_rng(
        proptest::test_runner::RngAlgorithm::ChaCha,
    );
    let data: Vec<u8> = (0..(1 << 20) + 48).map(|_| rng.random()).collect();
    let key: [u8; 32] = rng.random();
    let iv: [u8; 32] = rng.random();

    for f in [ige256_encrypt, ige256_decrypt] {
        let output = f(&data, &key, &iv).unwrap();
        assert_eq!(output.len(), data.len());
        for size in [16, 2032, 2048, 4096, 65552] {
            assert_eq!(f(&data[..size], &key, &iv).unwrap(), output[..size]);
        }
    }
}

#[test]
fn ige256_rejects_empty_data() {
    let (key, iv) = ([0u8; 32], [0u8; 32]);
    assert_eq!(ige256_encrypt(&[], &key, &iv), Err(CryptoError::EmptyData));
    assert_eq!(ige256_decrypt(&[], &key, &iv), Err(CryptoError::EmptyData));
}

#[test]
fn ige256_rejects_data_not_multiple_of_16() {
    let (key, iv) = ([0u8; 32], [0u8; 32]);
    for len in [1, 15, 17, 31] {
        let data = vec![0u8; len];
        assert_eq!(
            ige256_encrypt(&data, &key, &iv),
            Err(CryptoError::NotBlockAligned { len })
        );
        assert_eq!(
            ige256_decrypt(&data, &key, &iv),
            Err(CryptoError::NotBlockAligned { len })
        );
    }
}

fn blocks() -> impl Strategy<Value = Vec<u8>> {
    (1usize..=64).prop_flat_map(|n| proptest::collection::vec(any::<u8>(), n * 16))
}

proptest! {
    /// TestIGE256Random (encrypt then decrypt).
    #[test]
    fn ige256_encrypt_then_decrypt_roundtrips(data in blocks(), key in any::<[u8; 32]>(), iv in any::<[u8; 32]>()) {
        let enc = ige256_encrypt(&data, &key, &iv).unwrap();
        prop_assert_eq!(ige256_decrypt(&enc, &key, &iv).unwrap(), data);
    }

    /// TestIGE256Random (decrypt then encrypt).
    #[test]
    fn ige256_decrypt_then_encrypt_roundtrips(data in blocks(), key in any::<[u8; 32]>(), iv in any::<[u8; 32]>()) {
        let dec = ige256_decrypt(&data, &key, &iv).unwrap();
        prop_assert_eq!(ige256_encrypt(&dec, &key, &iv).unwrap(), data);
    }
}
