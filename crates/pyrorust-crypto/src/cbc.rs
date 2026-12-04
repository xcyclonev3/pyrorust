//! AES-256 in cipher block chaining (CBC) mode with a resumable chain.
//!
//! Port of tgcrypto-pyrofork `tgcrypto/cbc256.c`. After each call the IV is
//! left at the last ciphertext block, so a long input can be processed in
//! chunks. pyrofork itself does not call CBC; it is ported for parity with
//! tgcrypto's public API.

use aes::cipher::consts::U16;
use aes::cipher::{
    Array, BlockCipherDecrypt, BlockCipherEncBackend, BlockCipherEncClosure, BlockCipherEncrypt,
    BlockSizeUser, KeyInit,
};
use aes::{Aes256Dec, Aes256Enc, Block};

use crate::blocks::{check_blocks, xor_block};
use crate::error::CryptoError;
use crate::BLOCK_SIZE;

/// Blocks decrypted per batch (CBC decryption is parallel).
const BATCH_BLOCKS: usize = 64;

/// Serial CBC encryption, run inside the aes backend (one CPU feature dispatch per call).
struct CbcEnc<'a> {
    data: &'a [u8],
    out: &'a mut [u8],
    iv: &'a mut [u8; BLOCK_SIZE],
}

impl BlockSizeUser for CbcEnc<'_> {
    type BlockSize = U16;
}

impl BlockCipherEncClosure for CbcEnc<'_> {
    #[inline(always)]
    fn call<B: BlockCipherEncBackend<BlockSize = U16>>(self, backend: &B) {
        let mut prev = *self.iv;
        for (chunk, out) in self
            .data
            .as_chunks::<BLOCK_SIZE>()
            .0
            .iter()
            .zip(self.out.as_chunks_mut::<BLOCK_SIZE>().0.iter_mut())
        {
            let mut block = Block::from(xor_block(chunk, &prev));
            backend.encrypt_block_inplace(&mut block);
            prev = block.into();
            out.copy_from_slice(&prev);
        }
        *self.iv = prev;
    }
}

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
    let mut out = vec![0u8; data.len()];
    Aes256Enc::new(&Array::from(*key)).encrypt_with_backend(CbcEnc {
        data,
        out: &mut out,
        iv,
    });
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
    let mut out = vec![0u8; data.len()];
    let mut batch = [Block::default(); BATCH_BLOCKS];
    let mut prev = *iv;
    let batch_bytes = BATCH_BLOCKS * BLOCK_SIZE;

    for (input, output) in data.chunks(batch_bytes).zip(out.chunks_mut(batch_bytes)) {
        let blocks = input.len() / BLOCK_SIZE;
        for (block, chunk) in batch
            .iter_mut()
            .zip(input.as_chunks::<BLOCK_SIZE>().0.iter())
        {
            block.copy_from_slice(chunk);
        }
        cipher.decrypt_blocks(&mut batch[..blocks]);
        for ((block, chunk), out) in batch
            .iter()
            .zip(input.as_chunks::<BLOCK_SIZE>().0.iter())
            .zip(output.as_chunks_mut::<BLOCK_SIZE>().0.iter_mut())
        {
            out.copy_from_slice(&xor_block(block, &prev));
            prev.copy_from_slice(chunk);
        }
    }
    *iv = prev;
    Ok(out)
}
