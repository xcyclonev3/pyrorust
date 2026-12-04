//! The 2FA password check (SRP), port of pyrofork's
//! `compute_password_hash` / `compute_password_check` (pyrogram/utils.py),
//! after <https://core.telegram.org/api/srp>.
//!
//! Only the `passwordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow`
//! algorithm exists. Unlike pyrofork, the server's parameters are checked
//! first: `p` must be Telegram's 2048-bit prime, `1 < g < p - 1` and
//! `0 < B < p`.

use num_bigint::BigUint;
use sha2::Sha512;

use crate::dh::{check_dh_prime, check_g};
use crate::error::CryptoError;
use crate::hash::sha256;

/// PBKDF2 iterations of the algorithm.
const PBKDF2_ROUNDS: u32 = 100_000;

/// The server's SRP parameters (`account.password` with its `current_algo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SrpParams<'a> {
    /// `salt1` of the algorithm.
    pub salt1: &'a [u8],
    /// `salt2` of the algorithm.
    pub salt2: &'a [u8],
    /// Generator `g`.
    pub g: i32,
    /// Prime `p`, big-endian.
    pub p: &'a [u8],
    /// The server's `srp_B`, big-endian.
    pub srp_b: &'a [u8],
}

/// What the client sends (`inputCheckPasswordSRP` without `srp_id`).
#[derive(Clone, PartialEq, Eq)]
pub struct SrpAnswer {
    /// `A = g^a mod p`, 256 bytes.
    pub a: [u8; 256],
    /// The proof `M1`.
    pub m1: [u8; 32],
}

impl std::fmt::Debug for SrpAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Derived from the password: never printed.
        f.write_str("SrpAnswer { .. }")
    }
}

/// `x`: the password hash (pyrofork `compute_password_hash`):
/// `SH(PH1(password, salt1, salt2), salt2)` with
/// `PH2 = SH(pbkdf2(sha512, PH1, salt1, 100000), salt2)`.
pub fn password_hash(salt1: &[u8], salt2: &[u8], password: &[u8]) -> [u8; 32] {
    let hash1 = sha256(&[salt1, password, salt1]);
    let hash2 = sha256(&[salt2, &hash1, salt2]);
    let mut hash3 = [0u8; 64];
    pbkdf2::pbkdf2_hmac::<Sha512>(&hash2, salt1, PBKDF2_ROUNDS, &mut hash3);
    sha256(&[salt2, &hash3, salt2])
}

fn to_256(value: &BigUint) -> [u8; 256] {
    let bytes = value.to_bytes_be();
    let mut out = [0u8; 256];
    // Values are reduced mod p < 2^2048: at most 256 bytes.
    let start = 256usize.saturating_sub(bytes.len());
    out[start..].copy_from_slice(&bytes[bytes.len().saturating_sub(256)..]);
    out
}

/// Computes `A` and `M1` (pyrofork `compute_password_check`).
///
/// `random` gives the secret `a` (256 random bytes); it is asked again in
/// the (negligible) case `u = H(A | B) = 0`, as pyrofork does.
pub fn srp_answer(
    params: &SrpParams<'_>,
    password: &[u8],
    mut random: impl FnMut() -> Result<[u8; 256], CryptoError>,
) -> Result<SrpAnswer, CryptoError> {
    check_dh_prime(params.p)?;
    check_g(params.g, params.p)?;
    let p = BigUint::from_bytes_be(params.p);
    let b = BigUint::from_bytes_be(params.srp_b);
    if b == BigUint::ZERO || b >= p {
        return Err(CryptoError::DhCheckFailed {
            check: "0 < srp_B < p",
        });
    }
    let b_bytes = to_256(&b);
    // check_g bounds g to (1, p - 1), and it fits an i32.
    let g = BigUint::from(params.g.unsigned_abs());
    let g_bytes = to_256(&g);
    let p_bytes = to_256(&p);

    let x = BigUint::from_bytes_be(&password_hash(params.salt1, params.salt2, password));
    let g_x = g.modpow(&x, &p);
    let k = BigUint::from_bytes_be(&sha256(&[&p_bytes, &g_bytes]));
    let kg_x = (k * g_x) % &p;

    let (a, a_bytes, u) = loop {
        let a = BigUint::from_bytes_be(&random()?);
        let a_bytes = to_256(&g.modpow(&a, &p));
        let u = BigUint::from_bytes_be(&sha256(&[&a_bytes, &b_bytes]));
        if u > BigUint::ZERO {
            break (a, a_bytes, u);
        }
    };

    // (B - k g^x) mod p, kept non-negative.
    let g_b = (&b + &p - kg_x) % &p;
    let s = g_b.modpow(&(a + u * x), &p);
    let k_bytes = sha256(&[&to_256(&s)]);

    let hp = sha256(&[&p_bytes]);
    let hg = sha256(&[&g_bytes]);
    let mut xored = [0u8; 32];
    for (out, (l, r)) in xored.iter_mut().zip(hp.iter().zip(hg.iter())) {
        *out = l ^ r;
    }
    let m1 = sha256(&[
        &xored,
        &sha256(&[params.salt1]),
        &sha256(&[params.salt2]),
        &a_bytes,
        &b_bytes,
        &k_bytes,
    ]);
    Ok(SrpAnswer { a: a_bytes, m1 })
}
