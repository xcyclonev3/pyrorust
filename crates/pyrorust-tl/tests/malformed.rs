//! No panics on malformed input: every golden vector of pyrofork, damaged in
//! the ways a broken or hostile peer would damage it (truncated, bits
//! flipped, lengths and counts forged, constructors swapped, words inserted
//! or dropped), is read without a panic, an abort or a runaway allocation.
//! What is read must be written so that reading it again gives the same
//! bytes. The fuzz target `tl_any` (fuzz/) explores further from the same
//! property.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use pyrorust_tl::{roundtrip_any, DeserializeError};

/// A small deterministic generator (xorshift64*): the same damage on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// Words a forger would try in a length, a count or a constructor.
const WORDS: [u32; 9] = [
    0,
    1,
    0x7fff_ffff,
    0xffff_ffff,
    0x8000_0000,
    0x1cb5_c415, // vector
    0x9972_75b5, // boolTrue
    0x3072_cfa1, // gzip_packed
    0x00ff_fffe, // a long string header
];

fn damaged(rng: &mut Rng, bytes: &[u8]) -> Vec<u8> {
    let mut b = bytes.to_vec();
    match rng.below(7) {
        0 => b.truncate(rng.below(b.len())),
        1 if !b.is_empty() => {
            let i = rng.below(b.len());
            b[i] ^= 1 << rng.below(8);
        }
        2 if b.len() >= 8 => {
            let i = 4 + rng.below((b.len() - 4) / 4) * 4;
            let word = if rng.below(4) == 0 {
                rng.next() as u32
            } else {
                WORDS[rng.below(WORDS.len())]
            };
            b[i..i + 4].copy_from_slice(&word.to_le_bytes());
        }
        3 if b.len() >= 8 => {
            let i = 4 + rng.below((b.len() - 4) / 4) * 4;
            b.drain(i..i + 4);
        }
        4 => {
            let i = rng.below(b.len() / 4 + 1) * 4;
            let word = WORDS[rng.below(WORDS.len())];
            b.splice(i..i, word.to_le_bytes());
        }
        5 if !b.is_empty() => {
            let i = rng.below(b.len());
            b[i] = [0xfe, 0xff, 0xfd][rng.below(3)];
        }
        _ => b.extend((0..rng.below(16)).map(|_| rng.next() as u8)),
    }
    b
}

/// The property: no panic, and what was read is written stably.
fn check(data: &[u8]) -> Result<(), String> {
    match roundtrip_any(data) {
        Err(_) => Ok(()),
        Ok((written, read)) => {
            if read > data.len() {
                return Err(format!("read {read} of {} bytes", data.len()));
            }
            match roundtrip_any(&written) {
                Ok((again, n)) if again == written && n == written.len() => Ok(()),
                Ok((again, n)) => Err(format!(
                    "unstable: {} bytes written, read again {n} and written {}",
                    written.len(),
                    again.len()
                )),
                Err(e) => Err(format!("written bytes unreadable: {e}")),
            }
        }
    }
}

#[test]
fn damaged_golden_vectors_are_refused_or_read_stably() {
    let vectors = common::golden_vectors();
    let mut rng = Rng(0x5eed_1234_abcd_ef01);
    let mut failures = Vec::new();
    let mut read = 0usize;
    for g in &vectors {
        for _ in 0..12 {
            let data = damaged(&mut rng, &g.bytes);
            if roundtrip_any(&data).is_ok() {
                read += 1;
            }
            if let Err(e) = check(&data) {
                failures.push(format!(
                    "{} {}: {e}\n  {}",
                    g.name,
                    g.mode,
                    hex::encode(&data)
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{}",
        failures[..failures.len().min(20)].join("\n")
    );
    // Damage that keeps the data valid is common (a flipped bit in an int);
    // most damage is refused.
    assert!(read > 0 && read < vectors.len() * 12, "{read} read");
}

#[test]
fn random_bytes_after_every_constructor_id_are_refused_or_read_stably() {
    let vectors = common::golden_vectors();
    let mut rng = Rng(0x0dd_ba11);
    for g in &vectors {
        let mut data = g.bytes[..4].to_vec();
        data.extend((0..rng.below(64)).map(|_| rng.next() as u8));
        check(&data).unwrap_or_else(|e| panic!("{}: {e}\n  {}", g.name, hex::encode(&data)));
    }
}

#[test]
fn forged_counts_and_lengths_do_not_allocate_what_the_data_cannot_hold() {
    // A vector of two billion longs in 12 bytes: refused at once.
    let mut data = 0x1cb5_c415u32.to_le_bytes().to_vec();
    data.extend(0x7fff_ffffu32.to_le_bytes());
    data.extend(1i64.to_le_bytes());
    assert!(matches!(
        <Vec<i64> as pyrorust_tl::Deserializable>::from_bytes(&data),
        Err(DeserializeError::UnexpectedEof)
    ));
    // A string of 16 MiB announced in 4 bytes.
    let data = [0xfe, 0xff, 0xff, 0xff];
    assert!(<Vec<u8> as pyrorust_tl::Deserializable>::from_bytes(&data).is_err());
}
