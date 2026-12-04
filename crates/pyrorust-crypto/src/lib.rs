//! AES-256 IGE/CTR/CBC, hashes, RSA, prime and SRP helpers for MTProto (port of tgcrypto and pyrogram/crypto).
//!
//! The AES modes mirror tgcrypto-pyrofork function by function
//! (`ige256_encrypt`, `ige256_decrypt`, ...). Key and IV sizes are part of
//! the types, so the size checks tgcrypto does at runtime are compile-time
//! guarantees here; checks that depend on the data return [`CryptoError`].

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod blocks;
mod cbc;
mod ctr;
mod dh;
mod error;
mod hash;
mod ige;
mod prime;
mod rsa;
mod srp;

pub use cbc::{cbc256_decrypt, cbc256_encrypt};
pub use ctr::{ctr256_decrypt, ctr256_encrypt};
pub use dh::{check_dh_prime, check_dh_public_value, check_g, dh_mod_pow};
pub use error::CryptoError;
pub use hash::{sha1, sha256};
pub use ige::{ige256_decrypt, ige256_encrypt};
pub use prime::{decompose, split_pq, CURRENT_DH_PRIME};
pub use rsa::{rsa_encrypt, server_public_key, RsaPublicKey, SERVER_PUBLIC_KEYS};
pub use srp::{password_hash, srp_answer, SrpAnswer, SrpParams};

/// AES block size in bytes.
pub const BLOCK_SIZE: usize = 16;
