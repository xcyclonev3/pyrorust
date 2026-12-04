//! AES-256 in cipher block chaining (CBC) mode with a resumable chain.
//!
//! Port of tgcrypto-pyrofork `tgcrypto/cbc256.c`. After each call the IV is
//! left at the last ciphertext block, so a long input can be processed in
//! chunks. pyrofork itself does not call CBC; it is ported for parity with
//! tgcrypto's public API.

use aes::cipher::{Array, BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use aes::{Aes256Dec, Aes256Enc, Block};

use crate::blocks::{check_blocks, xor_block};
use crate::error::CryptoError;
use crate::BLOCK_SIZE;

/// Encrypts `data` with AES-256-CBC and sets `iv` to the last ciphertext block.
///
/// `data` must be non-empty and a multiple of 16 bytes long; on error `iv`
/// is not modified.
pub fn cbc256_encrypt(
    data: &[u8],
    key: &[u8; 32],
    iv: &mut [u8; 16],
) -> Result<Vec<u8>, CryptoError> {
    check_blocks(data)?;
    let cipher = Aes256Enc::new(&Array::from(*key));
    let mut out = Vec::with_capacity(data.len());
    let mut prev = *iv;
    for chunk in data.chunks_exact(BLOCK_SIZE) {
        let mut block = Block::from(xor_block(chunk, &prev));
        cipher.encrypt_block(&mut block);
        prev = block.into();
        out.extend_from_slice(&prev);
    }
    *iv = prev;
    Ok(out)
}

/// Decrypts `data` with AES-256-CBC and sets `iv` to the last ciphertext block.
///
/// `data` must be non-empty and a multiple of 16 bytes long; on error `iv`
/// is not modified.
pub fn cbc256_decrypt(
    data: &[u8],
    key: &[u8; 32],
    iv: &mut [u8; 16],
) -> Result<Vec<u8>, CryptoError> {
    check_blocks(data)?;
    let cipher = Aes256Dec::new(&Array::from(*key));
    // Block decryptions are independent in CBC, so decrypt them all at once
    // (lets the aes crate pipeline AES-NI/VAES), then undo the chaining.
    let mut blocks: Vec<Block> = data
        .chunks_exact(BLOCK_SIZE)
        .map(|chunk| {
            let mut block = Block::default();
            block.copy_from_slice(chunk);
            block
        })
        .collect();
    cipher.decrypt_blocks(&mut blocks);

    let mut out = Vec::with_capacity(data.len());
    let mut prev: &[u8] = iv;
    for (block, cipher_block) in blocks.iter().zip(data.chunks_exact(BLOCK_SIZE)) {
        out.extend_from_slice(&xor_block(block, prev));
        prev = cipher_block;
    }
    let mut last = [0u8; BLOCK_SIZE];
    last.copy_from_slice(prev);
    *iv = last;
    Ok(out)
}
