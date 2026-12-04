//! Port of tgcrypto-pyrofork `tests/ctr/test_ctr.py`.

// Test-only code: malformed test vectors should panic.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use proptest::prelude::*;
use pyrorust_crypto::{ctr256_decrypt, ctr256_encrypt, CryptoError};

fn h(s: &str) -> Vec<u8> {
    let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    hex::decode(clean).expect("valid hex in test vector")
}

fn arr<const N: usize>(s: &str) -> [u8; N] {
    h(s).try_into().expect("test vector length")
}

// TestCTR256NIST: NIST SP 800-38A F.5.5 / F.5.6.
const NIST_KEY: &str = "603DEB10 15CA71BE 2B73AEF0 857D7781 1F352C07 3B6108D7 2D9810A3 0914DFF4";
const NIST_IV: &str = "F0F1F2F3 F4F5F6F7 F8F9FAFB FCFDFEFF";
const NIST_PLAIN: &str = "6BC1BEE2 2E409F96 E93D7E11 7393172A AE2D8A57 1E03AC9C 9EB76FAC 45AF8E51
                          30C81C46 A35CE411 E5FBC119 1A0A52EF F69F2445 DF4F9B17 AD2B417B E66C3710";
const NIST_CIPHER: &str = "601EC313 775789A5 B7A7F504 BBF3D228 F443E3CA 4D62B59A CA84E990 CACAF5C5
                           2B0930DA A23DE94C E87017BA 2D84988D DFC9C58D B67AADA6 13C2DD08 457941A6";

#[test]
fn ctr256_encrypt_nist() {
    let (mut iv, mut state) = (arr(NIST_IV), 0u8);
    let out = ctr256_encrypt(&h(NIST_PLAIN), &arr(NIST_KEY), &mut iv, &mut state).unwrap();
    assert_eq!(out, h(NIST_CIPHER));
}

#[test]
fn ctr256_decrypt_nist() {
    let (mut iv, mut state) = (arr(NIST_IV), 0u8);
    let out = ctr256_decrypt(&h(NIST_CIPHER), &arr(NIST_KEY), &mut iv, &mut state).unwrap();
    assert_eq!(out, h(NIST_PLAIN));
}

// TestCTR256Cryptography: pyca/cryptography aes-256-ctr.txt.
#[test]
fn ctr256_encrypt_pyca_vectors() {
    let cases = [
        (
            "776BEFF2851DB06F4C8A0542C8696F6C6A81AF1EEC96B4D37FC1D689E6C1C104",
            "00000060DB5672C97AA8F0B200000001",
            "53696E676C6520626C6F636B206D7367",
            "145AD01DBF824EC7560863DC71E3E0C0",
        ),
        (
            "F6D66D6BD52D59BB0796365879EFF886C66DD51A5B6A99744B50590C87A23884",
            "00FAAC24C1585EF15A43D87500000001",
            "000102030405060708090A0B0C0D0E0F101112131415161718191A1B1C1D1E1F",
            "F05E231B3894612C49EE000B804EB2A9B8306B508F839D6A5530831D9344AF1C",
        ),
        (
            "FF7A617CE69148E4F1726E2F43581DE2AA62D9F805532EDFF1EED687FB54153D",
            "001CC5B751A51D70A1C1114800000001",
            "000102030405060708090A0B0C0D0E0F101112131415161718191A1B1C1D1E1F20212223",
            "EB6C52821D0BBBF7CE7594462ACA4FAAB407DF866569FD07F48CC0B583D6071F1EC0E6B8",
        ),
    ];
    for (key, iv, plain, cipher) in cases {
        let (mut iv, mut state) = (arr(iv), 0u8);
        let out = ctr256_encrypt(&h(plain), &arr(key), &mut iv, &mut state).unwrap();
        assert_eq!(out, h(cipher));
    }
}

const WRAP_KEY: &str = "000102030405060708090A0B0C0D0E0F101112131415161718191A1B1C1D1E1F";

/// TestCTR256CounterWrap: the IV is a 128-bit big-endian counter that wraps around.
#[test]
fn ctr256_counter_wraps_at_128_bits() {
    let mut iv: [u8; 16] = arr("FFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF");
    let mut state = 0u8;
    let plain = h("030A11181F262D343B424950575E656C737A81888F969DA4ABB2B9C0C7CED5DCE3EAF1F8FF060D141B222930373E454C");
    let cipher = h("EA93F50553815DEE68C5582B0AD1328281EA813EA5DF0274024123AA1AE0A25C13B78756B5BF92F1BDD4B2017FFC7371");
    assert_eq!(
        ctr256_encrypt(&plain, &arr(WRAP_KEY), &mut iv, &mut state).unwrap(),
        cipher
    );
    assert_eq!(iv, arr::<16>("00000000000000000000000000000002"));
    assert_eq!(state, 0);
}

#[test]
fn ctr256_counter_carries_across_64_bits() {
    let mut iv: [u8; 16] = arr("0000000000000000FFFFFFFFFFFFFFFF");
    let mut state = 5u8;
    let plain =
        h("030A11181F262D343B424950575E656C737A81888F969DA4ABB2B9C0C7CED5DCE3EAF1F8FF060D14");
    let cipher =
        h("E3770A40E2100C4387BD96014A8B8AF61B51FC2C100755C8E4C87A8002F23A4E0CC795C79C8D8F36");
    assert_eq!(
        ctr256_encrypt(&plain, &arr(WRAP_KEY), &mut iv, &mut state).unwrap(),
        cipher
    );
    assert_eq!(iv, arr::<16>("00000000000000010000000000000001"));
    assert_eq!(state, 13);
}

/// TestCTR256Stream: encrypting in chunks equals one call; IV and state advance by the bytes used.
#[test]
fn ctr256_chunked_calls_match_one_call() {
    let mut rng = proptest::test_runner::TestRng::deterministic_rng(
        proptest::test_runner::RngAlgorithm::ChaCha,
    );
    let sizes = (1..300).chain([2047, 2048, 4099, 65536 + 3]);
    for size in sizes {
        let data: Vec<u8> = (0..size).map(|_| rng.random()).collect();
        let key: [u8; 32] = rng.random();
        let iv: [u8; 16] = rng.random();
        let state: u8 = rng.random_range(0..16);

        let (mut one_iv, mut one_state) = (iv, state);
        let expected = ctr256_encrypt(&data, &key, &mut one_iv, &mut one_state).unwrap();

        let mut cuts: Vec<usize> = (0..5.min(size - 1))
            .map(|_| rng.random_range(1..size))
            .collect();
        cuts.sort_unstable();
        cuts.dedup();
        let bounds: Vec<usize> = std::iter::once(0).chain(cuts).chain([size]).collect();
        let (mut chunk_iv, mut chunk_state) = (iv, state);
        let mut result = Vec::new();
        for w in bounds.windows(2) {
            result.extend(
                ctr256_encrypt(&data[w[0]..w[1]], &key, &mut chunk_iv, &mut chunk_state).unwrap(),
            );
        }

        assert_eq!(result, expected, "size {size}");
        assert_eq!((chunk_iv, chunk_state), (one_iv, one_state));
        let advanced =
            u128::from_be_bytes(iv).wrapping_add(((usize::from(state) + size) / 16) as u128);
        assert_eq!(u128::from_be_bytes(one_iv), advanced);
        assert_eq!(usize::from(one_state), (usize::from(state) + size) % 16);
    }
}

#[test]
fn ctr256_rejects_empty_data() {
    let (key, mut iv, mut state) = ([0u8; 32], [0u8; 16], 0u8);
    assert_eq!(
        ctr256_encrypt(&[], &key, &mut iv, &mut state),
        Err(CryptoError::EmptyData)
    );
    assert_eq!(
        ctr256_decrypt(&[], &key, &mut iv, &mut state),
        Err(CryptoError::EmptyData)
    );
}

#[test]
fn ctr256_rejects_state_out_of_range() {
    let (key, mut iv) = ([0u8; 32], [0u8; 16]);
    for bad in [16u8, 17, 255] {
        let mut state = bad;
        assert_eq!(
            ctr256_encrypt(&[0u8; 8], &key, &mut iv, &mut state),
            Err(CryptoError::InvalidCtrState { state: bad })
        );
        assert_eq!(
            ctr256_decrypt(&[0u8; 8], &key, &mut iv, &mut state),
            Err(CryptoError::InvalidCtrState { state: bad })
        );
        assert_eq!(
            (iv, state),
            ([0u8; 16], bad),
            "rejected call must not touch iv/state"
        );
    }
}

proptest! {
    /// TestCTR256Random.
    #[test]
    fn ctr256_roundtrips(
        data in proptest::collection::vec(any::<u8>(), 1..=1024),
        key in any::<[u8; 32]>(),
        iv in any::<[u8; 16]>(),
        state in 0u8..16,
    ) {
        let (mut iv_a, mut state_a) = (iv, state);
        let enc = ctr256_encrypt(&data, &key, &mut iv_a, &mut state_a).unwrap();
        let (mut iv_b, mut state_b) = (iv, state);
        prop_assert_eq!(ctr256_decrypt(&enc, &key, &mut iv_b, &mut state_b).unwrap(), data);
        prop_assert_eq!((iv_a, state_a), (iv_b, state_b));
    }
}
