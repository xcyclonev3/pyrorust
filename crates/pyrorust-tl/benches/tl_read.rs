//! Reading pyrofork's benchmark samples (benchmarks/tl_samples.py, dumped by
//! gen_tl_samples.py): an update, 100 and 1000 channel messages.
//!
//! Run: `cargo bench -p pyrorust-tl --bench tl_read`

// criterion's macros generate undocumented public items.
#![allow(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use criterion::{criterion_group, criterion_main, Criterion, Throughput};
use pyrorust_tl::{enums, Deserializable};
use std::hint::black_box;

const SAMPLES: &str = include_str!("tl_samples.txt");

fn read(c: &mut Criterion) {
    let mut group = c.benchmark_group("tl_read");
    for line in SAMPLES.lines() {
        let (name, hex) = line.split_once(' ').expect("name hex");
        let data = hex::decode(hex).expect("hex");
        group.throughput(Throughput::Bytes(data.len() as u64));
        if name == "update" {
            group.bench_function(name, |b| {
                b.iter(|| enums::Updates::from_bytes(black_box(&data)).unwrap())
            });
        } else {
            group.bench_function(name, |b| {
                b.iter(|| enums::messages::Messages::from_bytes(black_box(&data)).unwrap())
            });
        }
    }
    group.finish();
}

criterion_group!(benches, read);
criterion_main!(benches);
