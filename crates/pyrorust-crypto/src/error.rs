//! Error type shared by every primitive of this crate.

/// Errors returned by the functions of this crate.
///
/// The messages never contain key material.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum CryptoError {
    /// The input data is empty (tgcrypto: "Data must not be empty").
    #[error("data must not be empty")]
    EmptyData,
    /// The input length is not a multiple of the AES block size (16 bytes).
    #[error("data size must be a multiple of 16 bytes, got {len}")]
    NotBlockAligned {
        /// Length of the rejected input.
        len: usize,
    },
    /// The CTR keystream offset is outside `0..=15`
    /// (tgcrypto: "State value must be in the range [0, 15]").
    #[error("CTR state must be in the range [0, 15], got {state}")]
    InvalidCtrState {
        /// The rejected state value.
        state: u8,
    },
    /// The `pq` received from the server cannot be split into two 32-bit
    /// primes (0, 1, prime, or a factor wider than 32 bits).
    #[error("pq {pq:#x} cannot be factored into two 32-bit numbers")]
    InvalidPq {
        /// The rejected value (public, sent in clear by the server).
        pq: u64,
    },
    /// No known server RSA key has this fingerprint.
    #[error("no known server RSA key with fingerprint {fingerprint}")]
    UnknownFingerprint {
        /// The fingerprint that was looked up.
        fingerprint: i64,
    },
    /// The data to encrypt is not smaller than the RSA modulus.
    #[error("RSA input must be smaller than the modulus")]
    RsaInputTooLarge,
    /// A Diffie-Hellman security check failed; `check` names the condition
    /// that did not hold (pyrofork: `SecurityCheckMismatch`).
    #[error("DH security check failed: {check}")]
    DhCheckFailed {
        /// The violated condition.
        check: &'static str,
    },
}
