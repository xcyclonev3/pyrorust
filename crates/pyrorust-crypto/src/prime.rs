//! pq factorisation for the auth key exchange and Telegram's DH prime.
//!
//! Port of pyrogram/crypto/prime.py. Unlike the Python version, a prime (or
//! otherwise unfactorable) `pq` sent by a hostile server is rejected instead
//! of looping forever, and every loop is bounded.

use crate::error::CryptoError;

/// Telegram's 2048-bit DH prime (`prime.CURRENT_DH_PRIME` in pyrofork), big-endian.
pub const CURRENT_DH_PRIME: [u8; 256] = [
    0xc7, 0x1c, 0xae, 0xb9, 0xc6, 0xb1, 0xc9, 0x04, 0x8e, 0x6c, 0x52, 0x2f, 0x70, 0xf1, 0x3f, 0x73,
    0x98, 0x0d, 0x40, 0x23, 0x8e, 0x3e, 0x21, 0xc1, 0x49, 0x34, 0xd0, 0x37, 0x56, 0x3d, 0x93, 0x0f,
    0x48, 0x19, 0x8a, 0x0a, 0xa7, 0xc1, 0x40, 0x58, 0x22, 0x94, 0x93, 0xd2, 0x25, 0x30, 0xf4, 0xdb,
    0xfa, 0x33, 0x6f, 0x6e, 0x0a, 0xc9, 0x25, 0x13, 0x95, 0x43, 0xae, 0xd4, 0x4c, 0xce, 0x7c, 0x37,
    0x20, 0xfd, 0x51, 0xf6, 0x94, 0x58, 0x70, 0x5a, 0xc6, 0x8c, 0xd4, 0xfe, 0x6b, 0x6b, 0x13, 0xab,
    0xdc, 0x97, 0x46, 0x51, 0x29, 0x69, 0x32, 0x84, 0x54, 0xf1, 0x8f, 0xaf, 0x8c, 0x59, 0x5f, 0x64,
    0x24, 0x77, 0xfe, 0x96, 0xbb, 0x2a, 0x94, 0x1d, 0x5b, 0xcd, 0x1d, 0x4a, 0xc8, 0xcc, 0x49, 0x88,
    0x07, 0x08, 0xfa, 0x9b, 0x37, 0x8e, 0x3c, 0x4f, 0x3a, 0x90, 0x60, 0xbe, 0xe6, 0x7c, 0xf9, 0xa4,
    0xa4, 0xa6, 0x95, 0x81, 0x10, 0x51, 0x90, 0x7e, 0x16, 0x27, 0x53, 0xb5, 0x6b, 0x0f, 0x6b, 0x41,
    0x0d, 0xba, 0x74, 0xd8, 0xa8, 0x4b, 0x2a, 0x14, 0xb3, 0x14, 0x4e, 0x0e, 0xf1, 0x28, 0x47, 0x54,
    0xfd, 0x17, 0xed, 0x95, 0x0d, 0x59, 0x65, 0xb4, 0xb9, 0xdd, 0x46, 0x58, 0x2d, 0xb1, 0x17, 0x8d,
    0x16, 0x9c, 0x6b, 0xc4, 0x65, 0xb0, 0xd6, 0xff, 0x9c, 0xa3, 0x92, 0x8f, 0xef, 0x5b, 0x9a, 0xe4,
    0xe4, 0x18, 0xfc, 0x15, 0xe8, 0x3e, 0xbe, 0xa0, 0xf8, 0x7f, 0xa9, 0xff, 0x5e, 0xed, 0x70, 0x05,
    0x0d, 0xed, 0x28, 0x49, 0xf4, 0x7b, 0xf9, 0x59, 0xd9, 0x56, 0x85, 0x0c, 0xe9, 0x29, 0x85, 0x1f,
    0x0d, 0x81, 0x15, 0xf6, 0x35, 0xb1, 0x05, 0xee, 0x2e, 0x4e, 0x15, 0xd0, 0x4b, 0x24, 0x54, 0xbf,
    0x6f, 0x4f, 0xad, 0xf0, 0x34, 0xb1, 0x04, 0x03, 0x11, 0x9c, 0xd8, 0xe3, 0xb9, 0x2f, 0xcc, 0x5b,
];

/// Maximum number of Pollard-Brent attempts (each with fresh constants).
const MAX_ATTEMPTS: u64 = 32;
/// Upper bound on Brent's cycle length `r` before an attempt is abandoned.
const MAX_CYCLE: u64 = 1 << 28;

/// Returns a non-trivial factor of `pq` (`1 < g < pq`).
///
/// Even numbers return 2. Fails with [`CryptoError::InvalidPq`] when `pq`
/// is 0, 1 or prime, or (practically never) when no factor was found within
/// the attempt budget.
pub fn decompose(pq: u64) -> Result<u64, CryptoError> {
    let invalid = CryptoError::InvalidPq { pq };
    if pq < 4 {
        return Err(invalid);
    }
    if pq.is_multiple_of(2) {
        return Ok(2);
    }
    if is_prime(pq) {
        return Err(invalid);
    }
    let mut rng = SplitMix64(pq);
    for _ in 0..MAX_ATTEMPTS {
        let y = 1 + rng.next() % (pq - 1);
        let c = 1 + rng.next() % (pq - 1);
        let m = 1 + rng.next() % (pq - 1);
        if let Some(g) = brent(pq, y, c, m) {
            return Ok(g);
        }
    }
    Err(invalid)
}

/// Factors the `pq` of `resPQ` into `(p, q)` with `p < q`, both 32-bit,
/// as pyrofork's auth flow does (`sorted((g, pq // g))`, `to_bytes(4)`).
pub fn split_pq(pq: u64) -> Result<(u32, u32), CryptoError> {
    let g = decompose(pq)?;
    let (p, q) = (g.min(pq / g), g.max(pq / g));
    match (u32::try_from(p), u32::try_from(q)) {
        (Ok(p), Ok(q)) => Ok((p, q)),
        _ => Err(CryptoError::InvalidPq { pq }),
    }
}

/// One run of Pollard's rho with Brent's cycle detection; `None` if this
/// choice of constants failed.
fn brent(n: u64, mut y: u64, c: u64, m: u64) -> Option<u64> {
    // y -> y^2 + c (mod n); the sum is done in u128 so it cannot overflow.
    let step = |v: u64| ((u128::from(mul_mod(v, v, n)) + u128::from(c)) % u128::from(n)) as u64;
    let (mut g, mut r, mut q) = (1u64, 1u64, 1u64);
    let (mut x, mut ys) = (0u64, 0u64);

    while g == 1 {
        if r > MAX_CYCLE {
            return None;
        }
        x = y;
        for _ in 0..r {
            y = step(y);
        }
        let mut k = 0;
        while k < r && g == 1 {
            ys = y;
            for _ in 0..m.min(r - k) {
                y = step(y);
                q = mul_mod(q, x.abs_diff(y), n);
            }
            g = gcd(q, n);
            // No overflow: k is 0 on the first add, and a second add only
            // happens when m < r <= 2 * MAX_CYCLE.
            k += m;
        }
        r *= 2;
    }

    if g == n {
        // Backtrack one step at a time; bounded by the work already done.
        g = 1;
        for _ in 0..r.saturating_mul(2) {
            ys = step(ys);
            g = gcd(x.abs_diff(ys), n);
            if g > 1 {
                break;
            }
        }
    }
    (g > 1 && g < n).then_some(g)
}

fn mul_mod(a: u64, b: u64, n: u64) -> u64 {
    // The remainder is < n <= u64::MAX, so the cast cannot truncate.
    (u128::from(a) * u128::from(b) % u128::from(n)) as u64
}

fn pow_mod(mut base: u64, mut exp: u64, n: u64) -> u64 {
    let mut result = 1 % n;
    base %= n;
    while exp > 0 {
        if exp & 1 == 1 {
            result = mul_mod(result, base, n);
        }
        base = mul_mod(base, base, n);
        exp >>= 1;
    }
    result
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Deterministic Miller-Rabin, exact for every `u64`.
fn is_prime(n: u64) -> bool {
    const BASES: [u64; 12] = [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37];
    if n < 2 {
        return false;
    }
    for p in BASES {
        if n.is_multiple_of(p) {
            return n == p;
        }
    }
    let s = (n - 1).trailing_zeros();
    let d = (n - 1) >> s;
    'witness: for a in BASES {
        let mut x = pow_mod(a, d, n);
        if x == 1 || x == n - 1 {
            continue;
        }
        for _ in 1..s {
            x = mul_mod(x, x, n);
            if x == n - 1 {
                continue 'witness;
            }
        }
        return false;
    }
    true
}

/// Small deterministic PRNG for the rho constants (no security role; pyrofork
/// uses `random.randint` here).
struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// pyrofork draws `m` from `[1, pq - 1]`, so it can be close to
    /// `u64::MAX`; advancing Brent's inner counter by it must not overflow.
    #[test]
    fn brent_survives_a_huge_step_size() {
        let n = 0x17ED_4894_1A08_F981; // 0x494C553B * 0x53911073
        let g = brent(n, 2, 1, u64::MAX - 1).expect("a factor");
        assert!(g == 0x494C_553B || g == 0x5391_1073, "got {g:#x}");
    }
}
