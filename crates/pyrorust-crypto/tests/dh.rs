//! DH parameter checks of pyrofork's auth flow (pyrogram/session/auth.py,
//! "Security checks"), following
//! https://core.telegram.org/mtproto/security_guidelines#g-a-and-g-b-validation

// Test-only code.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use num_bigint::BigUint;
use pyrorust_crypto::{
    check_dh_prime, check_dh_public_value, check_g, dh_mod_pow, CryptoError, CURRENT_DH_PRIME,
};

fn prime() -> BigUint {
    BigUint::from_bytes_be(&CURRENT_DH_PRIME)
}

fn bytes(n: &BigUint) -> Vec<u8> {
    n.to_bytes_be()
}

fn two_pow_1984() -> BigUint {
    BigUint::from(1u8) << 1984u32
}

fn failed(check: &'static str) -> Result<(), CryptoError> {
    Err(CryptoError::DhCheckFailed { check })
}

#[test]
fn check_dh_prime_accepts_only_the_current_prime() {
    assert_eq!(check_dh_prime(&CURRENT_DH_PRIME), Ok(()));
    // Leading zero bytes do not change the number.
    let padded = [&[0u8][..], &CURRENT_DH_PRIME[..]].concat();
    assert_eq!(check_dh_prime(&padded), Ok(()));
    let other = bytes(&(prime() - 2u8));
    assert_eq!(
        check_dh_prime(&other),
        failed("dh_prime == CURRENT_DH_PRIME")
    );
    assert_eq!(check_dh_prime(&[]), failed("dh_prime == CURRENT_DH_PRIME"));
}

#[test]
fn check_g_requires_1_lt_g_lt_p_minus_1() {
    let p = CURRENT_DH_PRIME;
    for g in [2, 3, 7] {
        assert_eq!(check_g(g, &p), Ok(()));
    }
    for g in [-2, 0, 1] {
        assert_eq!(check_g(g, &p), failed("1 < g < dh_prime - 1"), "g = {g}");
    }
    // p - 1 does not fit in an i32 for a real prime; use a tiny modulus.
    assert_eq!(check_g(6, &[7]), failed("1 < g < dh_prime - 1"));
    assert_eq!(check_g(5, &[7]), Ok(()));
}

#[test]
fn check_dh_public_value_enforces_the_2_pow_1984_margin() {
    let p = prime();
    let margin = two_pow_1984();
    let ok = [&margin + 1u8, &p - &margin - 1u8, &p >> 1u32];
    for v in &ok {
        assert_eq!(check_dh_public_value(&bytes(v), &CURRENT_DH_PRIME), Ok(()));
    }
    let too_small = [
        BigUint::from(0u8),
        BigUint::from(1u8),
        BigUint::from(2u8),
        margin.clone(),
    ];
    let too_big = [&p - &margin, &p - 1u8, p.clone(), &p + 1u8];
    for v in &too_small {
        assert!(
            check_dh_public_value(&bytes(v), &CURRENT_DH_PRIME).is_err(),
            "{v:x}"
        );
    }
    for v in &too_big {
        assert!(
            check_dh_public_value(&bytes(v), &CURRENT_DH_PRIME).is_err(),
            "{v:x}"
        );
    }
    assert_eq!(
        check_dh_public_value(&bytes(&margin), &CURRENT_DH_PRIME),
        failed("2^1984 < g_x < dh_prime - 2^1984")
    );
    assert_eq!(
        check_dh_public_value(&[1], &CURRENT_DH_PRIME),
        failed("1 < g_x < dh_prime - 1")
    );
}

#[test]
fn dh_mod_pow_returns_256_big_endian_bytes() {
    let out = dh_mod_pow(&[3], &[5], &[7]).unwrap();
    let mut expected = [0u8; 256];
    expected[255] = 5; // 3^5 = 243 = 34 * 7 + 5
    assert_eq!(out, expected);

    // g^a mod p with the real prime agrees with num-bigint.
    let a = [0x42u8; 256];
    let out = dh_mod_pow(&[3], &a, &CURRENT_DH_PRIME).unwrap();
    let expected = BigUint::from(3u8).modpow(&BigUint::from_bytes_be(&a), &prime());
    assert_eq!(BigUint::from_bytes_be(&out), expected);
}

#[test]
fn dh_mod_pow_rejects_bad_moduli() {
    assert!(dh_mod_pow(&[3], &[5], &[]).is_err(), "zero modulus");
    assert!(
        dh_mod_pow(&[3], &[5], &[0, 0]).is_err(),
        "zero modulus with leading zeros"
    );
    assert!(
        dh_mod_pow(&[3], &[5], &[1; 257]).is_err(),
        "wider than 2048 bits"
    );
}
