//! AES-256 in Infinite Garble Extension (IGE) mode, as used by MTProto.
//!
//! Port of tgcrypto-pyrofork `tgcrypto/ige256.c`. The 32-byte IV is the
//! concatenation of the two IGE chaining values: for encryption the first half
//! is XORed into the cipher input and the second half into its output; for
//! decryption the roles are swapped.

use aes::cipher::{Array, BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use aes::{Aes256Dec, Aes256Enc};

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

/// Splits the 32-byte IGE IV into its two 16-byte halves.
fn split_iv(iv: &[u8; 32]) -> ([u8; BLOCK_SIZE], [u8; BLOCK_SIZE]) {
    let mut first = [0u8; BLOCK_SIZE];
    let mut second = [0u8; BLOCK_SIZE];
    first.copy_from_slice(&iv[..BLOCK_SIZE]);
    second.copy_from_slice(&iv[BLOCK_SIZE..]);
    (first, second)
}

/// Encrypts `data` with AES-256-IGE.
///
/// `data` must be non-empty and a multiple of 16 bytes long.
pub fn ige256_encrypt(data: &[u8], key: &[u8; 32], iv: &[u8; 32]) -> Result<Vec<u8>, CryptoError> {
    check_blocks(data)?;
    let cipher = Aes256Enc::new(&Array::from(*key));
    let mut out = Vec::with_capacity(data.len());
    // iv1: previous ciphertext block, iv2: previous plaintext block.
    let (mut iv1, mut iv2) = split_iv(iv);

    for chunk in data.chunks_exact(BLOCK_SIZE) {
        let mut block = Array::from(xor_block(chunk, &iv1));
        cipher.encrypt_block(&mut block);
        iv1 = xor_block(&block, &iv2);
        out.extend_from_slice(&iv1);
        iv2.copy_from_slice(chunk);
    }
    Ok(out)
}

/// Decrypts `data` with AES-256-IGE.
///
/// `data` must be non-empty and a multiple of 16 bytes long.
pub fn ige256_decrypt(data: &[u8], key: &[u8; 32], iv: &[u8; 32]) -> Result<Vec<u8>, CryptoError> {
    check_blocks(data)?;
    let cipher = Aes256Dec::new(&Array::from(*key));
    let mut out = Vec::with_capacity(data.len());
    // iv1: previous plaintext block, iv2: previous ciphertext block.
    let (mut iv2, mut iv1) = split_iv(iv);

    for chunk in data.chunks_exact(BLOCK_SIZE) {
        let mut block = Array::from(xor_block(chunk, &iv1));
        cipher.decrypt_block(&mut block);
        iv1 = xor_block(&block, &iv2);
        out.extend_from_slice(&iv1);
        iv2.copy_from_slice(chunk);
    }
    Ok(out)
}
