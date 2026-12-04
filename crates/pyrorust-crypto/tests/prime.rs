//! pq factorisation and the DH prime (port of pyrogram/crypto/prime.py).

// Test-only code.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use proptest::prelude::*;
use pyrorust_crypto::{decompose, split_pq, CryptoError, CURRENT_DH_PRIME};

const VECTORS: &str = include_str!("vectors/pyrofork_prime.txt");

/// Trial division; fine for the < 2^40 values used here.
fn is_prime_u32(n: u64) -> bool {
    n >= 2
        && (2..)
            .take_while(|i| i * i <= n)
            .all(|i| !n.is_multiple_of(i))
}

#[test]
fn current_dh_prime_matches_pyrofork() {
    let line = VECTORS
        .lines()
        .find(|l| l.starts_with("dh_prime "))
        .expect("dh_prime line");
    assert_eq!(hex::encode(CURRENT_DH_PRIME), line["dh_prime ".len()..]);
}

/// Example from https://core.telegram.org/mtproto/samples-auth_key
#[test]
fn split_pq_telegram_docs_example() {
    let pq = 0x17ED_4894_1A08_F981;
    let g = decompose(pq).unwrap();
    assert!(g == 0x494C_553B || g == 0x5391_1073, "got {g:#x}");
    assert_eq!(split_pq(pq), Ok((0x494C_553B, 0x5391_1073)));
}

#[test]
fn split_pq_matches_pyrofork_vectors() {
    let mut cases = 0;
    for line in VECTORS.lines().filter(|l| l.starts_with("pq ")) {
        let f: Vec<u64> = line[3..]
            .split(' ')
            .map(|x| u64::from_str_radix(x, 16).expect("hex"))
            .collect();
        assert_eq!(
            split_pq(f[0]),
            Ok((f[1] as u32, f[2] as u32)),
            "pq {:#x}",
            f[0]
        );
        cases += 1;
    }
    assert_eq!(cases, 24);
}

#[test]
fn decompose_returns_2_for_even_numbers() {
    assert_eq!(decompose(2 * 0x5391_1073), Ok(2));
    assert_eq!(decompose(1 << 40), Ok(2));
}

#[test]
fn decompose_handles_square_of_a_prime() {
    let p: u64 = 4_294_967_291; // largest prime below 2^32
    assert_eq!(decompose(p * p), Ok(p));
}

#[test]
fn decompose_rejects_primes_instead_of_looping() {
    for prime in [3u64, 0x5391_1073, 18_446_744_073_709_551_557] {
        assert_eq!(decompose(prime), Err(CryptoError::InvalidPq { pq: prime }));
    }
}

#[test]
fn decompose_rejects_0_and_1() {
    assert_eq!(decompose(0), Err(CryptoError::InvalidPq { pq: 0 }));
    assert_eq!(decompose(1), Err(CryptoError::InvalidPq { pq: 1 }));
}

#[test]
fn split_pq_rejects_factors_wider_than_32_bits() {
    let pq = 2 * 4_294_967_311; // 4294967311 is the smallest prime above 2^32
    assert_eq!(split_pq(pq), Err(CryptoError::InvalidPq { pq }));
}

fn prime_in(lo: u64, hi: u64) -> impl Strategy<Value = u64> {
    (lo..hi).prop_map(|start| {
        (start..)
            .find(|&n| is_prime_u32(n))
            .expect("a prime exists")
    })
}

proptest! {
    #[test]
    fn split_pq_recovers_both_primes(p in prime_in(1 << 30, 1 << 31), q in prime_in(1 << 31, 1 << 32)) {
        prop_assert_eq!(split_pq(p * q), Ok((p as u32, q as u32)));
    }

    #[test]
    fn decompose_finds_a_non_trivial_factor(n in 4u64..1 << 40) {
        match decompose(n) {
            Ok(g) => {
                prop_assert!(g > 1 && g < n && n % g == 0, "n={} g={}", n, g);
            }
            Err(CryptoError::InvalidPq { pq }) => {
                prop_assert_eq!(pq, n);
                prop_assert!(is_prime_u32(n), "{} rejected but composite", n);
            }
            Err(other) => prop_assert!(false, "unexpected error {other:?}"),
        }
    }
}
