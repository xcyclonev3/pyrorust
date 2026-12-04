//! Throughput of the AES-256 modes; compare with
//! `tests/vectors/bench_tgcrypto.py` (same sizes, tgcrypto-pyrofork).
//!
//! Run: `cargo bench -p pyrorust-crypto --bench aes_modes`

// criterion's macros generate undocumented public items.
#![allow(missing_docs, clippy::unwrap_used)]

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use pyrorust_crypto::{
    cbc256_decrypt, cbc256_encrypt, ctr256_encrypt, ige256_decrypt, ige256_encrypt,
};
use std::hint::black_box;

const SIZES: [usize; 3] = [1024, 64 * 1024, 1024 * 1024];

fn modes(c: &mut Criterion) {
    let key = [0x42u8; 32];
    let iv32 = [0x24u8; 32];
    let mut group = c.benchmark_group("aes256");
    for size in SIZES {
        let data = vec![0xA5u8; size];
        group.throughput(Throughput::Bytes(size as u64));
        group.bench_with_input(BenchmarkId::new("ige_encrypt", size), &data, |b, d| {
            b.iter(|| ige256_encrypt(black_box(d), &key, &iv32).unwrap())
        });
        group.bench_with_input(BenchmarkId::new("ige_decrypt", size), &data, |b, d| {
            b.iter(|| ige256_decrypt(black_box(d), &key, &iv32).unwrap())
        });
        group.bench_with_input(BenchmarkId::new("ctr", size), &data, |b, d| {
            b.iter(|| {
                let (mut iv, mut state) = ([0u8; 16], 0u8);
                ctr256_encrypt(black_box(d), &key, &mut iv, &mut state).unwrap()
            })
        });
        group.bench_with_input(BenchmarkId::new("cbc_encrypt", size), &data, |b, d| {
            b.iter(|| cbc256_encrypt(black_box(d), &key, &mut [0u8; 16]).unwrap())
        });
        group.bench_with_input(BenchmarkId::new("cbc_decrypt", size), &data, |b, d| {
            b.iter(|| cbc256_decrypt(black_box(d), &key, &mut [0u8; 16]).unwrap())
        });
    }
    group.finish();
}

criterion_group!(benches, modes);
criterion_main!(benches);
