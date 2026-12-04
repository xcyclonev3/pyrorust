//! AES-256 in Infinite Garble Extension (IGE) mode, as used by MTProto.
//!
//! Port of tgcrypto-pyrofork `tgcrypto/ige256.c`. The 32-byte IV is the
//! concatenation of the two IGE chaining values: for encryption the first half
//! is XORed into the cipher input and the second half into its output; for
//! decryption the roles are swapped.
//!
//! IGE is serial, so the loops run inside the aes crate's backend closure:
//! the CPU feature dispatch happens once per call instead of once per block.

use aes::cipher::consts::U16;
use aes::cipher::{
    Array, BlockCipherDecBackend, BlockCipherDecClosure, BlockCipherDecrypt, BlockCipherEncBackend,
    BlockCipherEncClosure, BlockCipherEncrypt, BlockSizeUser, KeyInit,
};
use aes::{Aes256Dec, Aes256Enc, Block};

use crate::blocks::{check_blocks, xor_block};
use crate::error::CryptoError;
use crate::BLOCK_SIZE;

/// Splits the 32-byte IGE IV into its two 16-byte halves.
fn split_iv(iv: &[u8; 32]) -> ([u8; BLOCK_SIZE], [u8; BLOCK_SIZE]) {
    let mut first = [0u8; BLOCK_SIZE];
    let mut second = [0u8; BLOCK_SIZE];
    first.copy_from_slice(&iv[..BLOCK_SIZE]);
    second.copy_from_slice(&iv[BLOCK_SIZE..]);
    (first, second)
}

/// One IGE pass. `input_iv` is XORed into the block before the cipher,
/// `output_iv` after it; then `input_iv` becomes the output block and
/// `output_iv` the input block (for both directions).
struct Ige<'a> {
    data: &'a [u8],
    out: &'a mut [u8],
    input_iv: [u8; BLOCK_SIZE],
    output_iv: [u8; BLOCK_SIZE],
}

impl Ige<'_> {
    fn run(self, cipher: impl Fn(&mut Block)) {
        let (mut input_iv, mut output_iv) = (self.input_iv, self.output_iv);
        for (chunk, out) in self
            .data
            .as_chunks::<BLOCK_SIZE>()
            .0
            .iter()
            .zip(self.out.as_chunks_mut::<BLOCK_SIZE>().0.iter_mut())
        {
            let mut block = Block::from(xor_block(chunk, &input_iv));
            cipher(&mut block);
            input_iv = xor_block(&block, &output_iv);
            out.copy_from_slice(&input_iv);
            output_iv.copy_from_slice(chunk);
        }
    }
}

impl BlockSizeUser for Ige<'_> {
    type BlockSize = U16;
}

impl BlockCipherEncClosure for Ige<'_> {
    #[inline(always)]
    fn call<B: BlockCipherEncBackend<BlockSize = U16>>(self, backend: &B) {
        self.run(|block| backend.encrypt_block_inplace(block));
    }
}

impl BlockCipherDecClosure for Ige<'_> {
    #[inline(always)]
    fn call<B: BlockCipherDecBackend<BlockSize = U16>>(self, backend: &B) {
        self.run(|block| backend.decrypt_block_inplace(block));
    }
}

/// Encrypts `data` with AES-256-IGE.
///
/// `data` must be non-empty and a multiple of 16 bytes long.
pub fn ige256_encrypt(data: &[u8], key: &[u8; 32], iv: &[u8; 32]) -> Result<Vec<u8>, CryptoError> {
    check_blocks(data)?;
    let mut out = vec![0u8; data.len()];
    // First half: previous ciphertext block; second half: previous plaintext block.
    let (input_iv, output_iv) = split_iv(iv);
    Aes256Enc::new(&Array::from(*key)).encrypt_with_backend(Ige {
        data,
        out: &mut out,
        input_iv,
        output_iv,
    });
    Ok(out)
}

/// Decrypts `data` with AES-256-IGE.
///
/// `data` must be non-empty and a multiple of 16 bytes long.
pub fn ige256_decrypt(data: &[u8], key: &[u8; 32], iv: &[u8; 32]) -> Result<Vec<u8>, CryptoError> {
    check_blocks(data)?;
    let mut out = vec![0u8; data.len()];
    // First half: previous ciphertext block; second half: previous plaintext block.
    let (output_iv, input_iv) = split_iv(iv);
    Aes256Dec::new(&Array::from(*key)).decrypt_with_backend(Ige {
        data,
        out: &mut out,
        input_iv,
        output_iv,
    });
    Ok(out)
}
