//! Diffie-Hellman parameter checks for the auth key exchange.
//!
//! Port of the "Security checks" block of pyrogram/session/auth.py, after
//! <https://core.telegram.org/mtproto/security_guidelines#g-a-and-g-b-validation>.
//! Values are big-endian byte strings, as they arrive in TL `bytes` fields.

use num_bigint::BigUint;

use crate::error::CryptoError;
use crate::prime::CURRENT_DH_PRIME;

fn fail(check: &'static str) -> Result<(), CryptoError> {
    Err(CryptoError::DhCheckFailed { check })
}

/// Checks that the server's `dh_prime` is Telegram's known 2048-bit prime.
pub fn check_dh_prime(dh_prime: &[u8]) -> Result<(), CryptoError> {
    if BigUint::from_bytes_be(dh_prime) == BigUint::from_bytes_be(&CURRENT_DH_PRIME) {
        Ok(())
    } else {
        fail("dh_prime == CURRENT_DH_PRIME")
    }
}

/// Checks `1 < g < dh_prime - 1`.
pub fn check_g(g: i32, dh_prime: &[u8]) -> Result<(), CryptoError> {
    let p = BigUint::from_bytes_be(dh_prime);
    match u32::try_from(g) {
        Ok(g) if g > 1 && BigUint::from(g) + 1u8 < p => Ok(()),
        _ => fail("1 < g < dh_prime - 1"),
    }
}

/// Checks a DH public value (`g_a` from the server or our own `g_b`):
/// `1 < x < dh_prime - 1` and `2^(2048-64) < x < dh_prime - 2^(2048-64)`.
pub fn check_dh_public_value(value: &[u8], dh_prime: &[u8]) -> Result<(), CryptoError> {
    let p = BigUint::from_bytes_be(dh_prime);
    let x = BigUint::from_bytes_be(value);
    if !(x > BigUint::from(1u8) && &x + 1u8 < p) {
        return fail("1 < g_x < dh_prime - 1");
    }
    let margin = BigUint::from(1u8) << (2048u32 - 64);
    if !(x > margin && &x + &margin < p) {
        return fail("2^1984 < g_x < dh_prime - 2^1984");
    }
    Ok(())
}

/// `base^exponent mod modulus` as 256 big-endian bytes (for `g_b` and the
/// auth key). Fails for a zero modulus or one wider than 2048 bits.
///
/// Not constant-time (num-bigint), like pyrofork's `pow`; see PORTING.md.
pub fn dh_mod_pow(base: &[u8], exponent: &[u8], modulus: &[u8]) -> Result<[u8; 256], CryptoError> {
    let m = BigUint::from_bytes_be(modulus);
    if m == BigUint::ZERO || m.bits() > 2048 {
        return Err(CryptoError::DhCheckFailed {
            check: "0 < modulus < 2^2048",
        });
    }
    let result = BigUint::from_bytes_be(base).modpow(&BigUint::from_bytes_be(exponent), &m);
    let bytes = result.to_bytes_be();
    // result < modulus < 2^2048: at most 256 bytes.
    let mut out = [0u8; 256];
    out[256 - bytes.len()..].copy_from_slice(&bytes);
    Ok(out)
}
