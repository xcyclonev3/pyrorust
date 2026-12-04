//! SHA-1 and SHA-256 over a list of byte slices.
//!
//! MTProto hashes concatenations everywhere (`sha1(new_nonce + server_nonce)`,
//! `sha256(auth_key[88:120] + plaintext)`); taking the parts avoids building
//! the concatenation.

use sha1::{Digest, Sha1};
use sha2::Sha256;

/// SHA-1 of the concatenation of `parts`.
pub fn sha1(parts: &[&[u8]]) -> [u8; 20] {
    let mut hasher = Sha1::new();
    for part in parts {
        hasher.update(part);
    }
    hasher.finalize().into()
}

/// SHA-256 of the concatenation of `parts`.
pub fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part);
    }
    hasher.finalize().into()
}
