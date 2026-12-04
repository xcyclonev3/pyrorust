//! The 2FA password check against pyrofork's compute_password_check
//! (vectors: tests/vectors/pyrofork_srp.txt, made by gen_srp_vectors.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust_crypto::{password_hash, srp_answer, CryptoError, SrpParams, CURRENT_DH_PRIME};

struct Case {
    salt1: Vec<u8>,
    salt2: Vec<u8>,
    g: i32,
    srp_b: Vec<u8>,
    password: Vec<u8>,
    a: [u8; 256],
    x: Vec<u8>,
    big_a: Vec<u8>,
    m1: Vec<u8>,
}

fn cases() -> Vec<Case> {
    include_str!("vectors/pyrofork_srp.txt")
        .lines()
        .map(|line| {
            let f: Vec<&str> = line.split(' ').collect();
            assert_eq!(f[6], "|");
            Case {
                salt1: hex::decode(f[0]).unwrap(),
                salt2: hex::decode(f[1]).unwrap(),
                g: f[2].parse().unwrap(),
                srp_b: hex::decode(f[3]).unwrap(),
                password: hex::decode(f[4]).unwrap(),
                a: hex::decode(f[5]).unwrap().try_into().unwrap(),
                x: hex::decode(f[7]).unwrap(),
                big_a: hex::decode(f[8]).unwrap(),
                m1: hex::decode(f[9]).unwrap(),
            }
        })
        .collect()
}

fn params(c: &Case) -> SrpParams<'_> {
    SrpParams {
        salt1: &c.salt1,
        salt2: &c.salt2,
        g: c.g,
        p: &CURRENT_DH_PRIME,
        srp_b: &c.srp_b,
    }
}

#[test]
fn matches_pyrofork() {
    let cases = cases();
    assert_eq!(cases.len(), 12);
    for c in &cases {
        assert_eq!(password_hash(&c.salt1, &c.salt2, &c.password).to_vec(), c.x);
        let answer = srp_answer(&params(c), &c.password, || Ok(c.a)).unwrap();
        assert_eq!(answer.a.to_vec(), c.big_a);
        assert_eq!(answer.m1.to_vec(), c.m1);
    }
}

#[test]
fn the_answer_is_not_printed() {
    let c = &cases()[0];
    let answer = srp_answer(&params(c), &c.password, || Ok(c.a)).unwrap();
    assert_eq!(format!("{answer:?}"), "SrpAnswer { .. }");
}

#[test]
fn bad_server_parameters_are_rejected() {
    let c = &cases()[0];
    let mut other_prime = CURRENT_DH_PRIME;
    other_prime[255] ^= 2;
    let bad = [
        SrpParams {
            p: &other_prime,
            ..params(c)
        },
        SrpParams { g: 1, ..params(c) },
        SrpParams { g: -3, ..params(c) },
        SrpParams {
            srp_b: &[0u8; 256],
            ..params(c)
        },
        SrpParams {
            srp_b: &CURRENT_DH_PRIME,
            ..params(c)
        },
    ];
    for p in bad {
        assert!(matches!(
            srp_answer(&p, b"pw", || Ok(c.a)),
            Err(CryptoError::DhCheckFailed { .. })
        ));
    }
}

#[test]
fn a_failing_random_source_is_an_error() {
    let c = &cases()[0];
    assert_eq!(
        srp_answer(&params(c), b"pw", || Err(CryptoError::EmptyData)),
        Err(CryptoError::EmptyData)
    );
}
