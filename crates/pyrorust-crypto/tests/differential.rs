//! Differential tests: replay outputs recorded from tgcrypto-pyrofork by
//! `tests/vectors/gen_tgcrypto_vectors.py` (fixed seed, see the script).

// Test-only code: malformed test vectors should panic.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust_crypto::{
    cbc256_decrypt, cbc256_encrypt, ctr256_decrypt, ctr256_encrypt, ige256_decrypt, ige256_encrypt,
};

const VECTORS: &str = include_str!("vectors/tgcrypto_random.txt");

fn h(s: &str) -> Vec<u8> {
    hex::decode(s).expect("valid hex in vector file")
}

fn arr<const N: usize>(s: &str) -> [u8; N] {
    h(s).try_into().expect("vector field length")
}

#[test]
fn matches_tgcrypto_outputs() {
    let mut counts = [0usize; 3];
    for (n, line) in VECTORS
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.starts_with('#'))
    {
        let f: Vec<&str> = line.split(' ').collect();
        let enc = match f[1] {
            "enc" => true,
            "dec" => false,
            other => panic!("line {}: bad op {other}", n + 1),
        };
        match f[0] {
            "ige" => {
                let (key, iv, input) = (arr(f[2]), arr(f[3]), h(f[4]));
                let out = if enc {
                    ige256_encrypt(&input, &key, &iv)
                } else {
                    ige256_decrypt(&input, &key, &iv)
                };
                assert_eq!(out.unwrap(), h(f[5]), "line {}", n + 1);
                counts[0] += 1;
            }
            "cbc" => {
                let (key, mut iv, input) = (arr(f[2]), arr::<16>(f[3]), h(f[4]));
                let out = if enc {
                    cbc256_encrypt(&input, &key, &mut iv)
                } else {
                    cbc256_decrypt(&input, &key, &mut iv)
                };
                assert_eq!(out.unwrap(), h(f[5]), "line {}", n + 1);
                assert_eq!(iv, arr::<16>(f[6]), "line {} iv_after", n + 1);
                counts[1] += 1;
            }
            "ctr" => {
                let (key, mut iv) = (arr(f[2]), arr::<16>(f[3]));
                let mut state: u8 = f[4].parse().expect("state");
                let input = h(f[5]);
                let out = if enc {
                    ctr256_encrypt(&input, &key, &mut iv, &mut state)
                } else {
                    ctr256_decrypt(&input, &key, &mut iv, &mut state)
                };
                assert_eq!(out.unwrap(), h(f[6]), "line {}", n + 1);
                assert_eq!(iv, arr::<16>(f[7]), "line {} iv_after", n + 1);
                assert_eq!(
                    state,
                    f[8].parse::<u8>().expect("state_after"),
                    "line {}",
                    n + 1
                );
                counts[2] += 1;
            }
            other => panic!("line {}: bad mode {other}", n + 1),
        }
    }
    assert_eq!(counts, [64, 64, 64], "every recorded case must be replayed");
}
