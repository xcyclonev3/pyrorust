//! Helpers shared by the block-oriented modes (IGE, CBC).

use crate::error::CryptoError;
use crate::BLOCK_SIZE;

/// Checks the input rules shared by IGE and CBC.
pub(crate) fn check_blocks(data: &[u8]) -> Result<(), CryptoError> {
    if data.is_empty() {
        return Err(CryptoError::EmptyData);
    }
    if !data.len().is_multiple_of(BLOCK_SIZE) {
        return Err(CryptoError::NotBlockAligned { len: data.len() });
    }
    Ok(())
}

/// XORs two blocks.
pub(crate) fn xor_block(a: &[u8], b: &[u8]) -> [u8; BLOCK_SIZE] {
    let mut out = [0u8; BLOCK_SIZE];
    for ((o, x), y) in out.iter_mut().zip(a).zip(b) {
        *o = x ^ y;
    }
    out
}
