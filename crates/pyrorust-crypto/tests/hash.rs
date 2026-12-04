//! SHA-1 / SHA-256 helpers (pyrofork uses hashlib.sha1 / sha256 on concatenations).

// Test-only code.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use proptest::prelude::*;
use pyrorust_crypto::{sha1, sha256};

#[test]
fn sha1_fips_180_vectors() {
    assert_eq!(
        hex::encode(sha1(&[b"abc"])),
        "a9993e364706816aba3e25717850c26c9cd0d89d"
    );
    assert_eq!(
        hex::encode(sha1(&[])),
        "da39a3ee5e6b4b0d3255bfef95601890afd80709"
    );
}

#[test]
fn sha256_fips_180_vectors() {
    assert_eq!(
        hex::encode(sha256(&[b"abc"])),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        hex::encode(sha256(&[])),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

proptest! {
    #[test]
    fn hashing_parts_equals_hashing_their_concatenation(
        a in proptest::collection::vec(any::<u8>(), 0..200),
        b in proptest::collection::vec(any::<u8>(), 0..200),
    ) {
        let joined = [a.clone(), b.clone()].concat();
        prop_assert_eq!(sha1(&[&a, &b]), sha1(&[&joined]));
        prop_assert_eq!(sha256(&[&a, &b]), sha256(&[&joined]));
    }
}
