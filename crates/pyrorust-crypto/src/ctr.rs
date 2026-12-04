//! AES-256 in counter (CTR) mode with a resumable keystream position.
//!
//! Port of tgcrypto-pyrofork `tgcrypto/ctr256.c`. The keystream is
//! `AES(iv), AES(iv + 1), ...` with the IV read as a 128-bit big-endian
//! counter that wraps around. `state` is the offset (0..=15) already used in
//! the current keystream block. Both are updated in place, so a stream can be
//! processed in chunks of any size (used by the obfuscated transports).

use aes::cipher::{Array, BlockCipherEncrypt, KeyInit};
use aes::{Aes256Enc, Block};

use crate::error::CryptoError;
use crate::BLOCK_SIZE;

/// Number of keystream blocks generated per batch, so AES-NI/VAES can pipeline them.
const BATCH_BLOCKS: usize = 64;

/// Encrypts `data` with AES-256-CTR, advancing `iv` and `state`.
///
/// `data` must be non-empty and `state` must be in `0..=15`; on error
/// neither `iv` nor `state` is modified.
pub fn ctr256_encrypt(
    data: &[u8],
    key: &[u8; 32],
    iv: &mut [u8; 16],
    state: &mut u8,
) -> Result<Vec<u8>, CryptoError> {
    ctr256(data, key, iv, state)
}

/// Decrypts `data` with AES-256-CTR (the same operation as
/// [`ctr256_encrypt`]), advancing `iv` and `state`.
pub fn ctr256_decrypt(
    data: &[u8],
    key: &[u8; 32],
    iv: &mut [u8; 16],
    state: &mut u8,
) -> Result<Vec<u8>, CryptoError> {
    ctr256(data, key, iv, state)
}

fn ctr256(
    data: &[u8],
    key: &[u8; 32],
    iv: &mut [u8; 16],
    state: &mut u8,
) -> Result<Vec<u8>, CryptoError> {
    if data.is_empty() {
        return Err(CryptoError::EmptyData);
    }
    if usize::from(*state) >= BLOCK_SIZE {
        return Err(CryptoError::InvalidCtrState { state: *state });
    }

    let cipher = Aes256Enc::new(&Array::from(*key));
    let keystream_block = |counter: u128| {
        let mut block = Block::from(counter.to_be_bytes());
        cipher.encrypt_block(&mut block);
        block
    };

    let mut out = data.to_vec();
    let mut counter = u128::from_be_bytes(*iv);
    let mut offset = usize::from(*state);
    let mut rest: &mut [u8] = &mut out;

    // Finish the keystream block a previous call started.
    if offset != 0 {
        let ks = keystream_block(counter);
        let n = (BLOCK_SIZE - offset).min(rest.len());
        let (head, tail) = rest.split_at_mut(n);
        xor_in_place(head, &ks[offset..offset + n]);
        rest = tail;
        offset += n;
        if offset == BLOCK_SIZE {
            offset = 0;
            counter = counter.wrapping_add(1);
        }
    }

    // Whole blocks, in batches.
    let mut batch = vec![Block::default(); BATCH_BLOCKS];
    while rest.len() >= BLOCK_SIZE {
        let blocks = (rest.len() / BLOCK_SIZE).min(BATCH_BLOCKS);
        for (k, block) in batch.iter_mut().take(blocks).enumerate() {
            *block = Block::from(counter.wrapping_add(k as u128).to_be_bytes());
        }
        cipher.encrypt_blocks(&mut batch[..blocks]);
        let (head, tail) = rest.split_at_mut(blocks * BLOCK_SIZE);
        for (chunk, ks) in head.as_chunks_mut::<BLOCK_SIZE>().0.iter_mut().zip(&batch) {
            xor_in_place(chunk, ks);
        }
        rest = tail;
        counter = counter.wrapping_add(blocks as u128);
    }

    // Start a new keystream block for the remaining bytes.
    if !rest.is_empty() {
        let ks = keystream_block(counter);
        offset = rest.len();
        xor_in_place(rest, &ks[..offset]);
    }

    *iv = counter.to_be_bytes();
    // offset < BLOCK_SIZE here, so the cast cannot truncate.
    *state = offset as u8;
    Ok(out)
}

fn xor_in_place(data: &mut [u8], keystream: &[u8]) {
    for (d, k) in data.iter_mut().zip(keystream) {
        *d ^= k;
    }
}
