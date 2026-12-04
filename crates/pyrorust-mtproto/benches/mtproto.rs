//! MTProto pack/unpack throughput (pyrofork benchmarks/bench_mtproto.py sizes).
//!
//! Run: `cargo bench -p pyrorust-mtproto --bench mtproto`

// criterion's macros generate undocumented public items.
#![allow(missing_docs, clippy::unwrap_used)]

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use pyrorust_mtproto::encryption::{pack, server::pack_server_packet, unpack, AuthKey};
use std::hint::black_box;

fn bench(c: &mut Criterion) {
    let mut key = [0u8; 256];
    for (i, b) in key.iter_mut().enumerate() {
        *b = i as u8;
    }
    let auth_key = AuthKey::from_bytes(key);
    let session_id = 0x0101_0101_0101_0101;
    let mut group = c.benchmark_group("mtproto");
    for size in [64usize, 512, 4096, 65536, 524288, 1048576] {
        let body = vec![0x5au8; size];
        group.throughput(Throughput::Bytes(size as u64));
        group.bench_with_input(BenchmarkId::new("pack", size), &body, |b, body| {
            b.iter(|| {
                pack(
                    0x5f00_0000_0000_0004,
                    1,
                    black_box(body),
                    1,
                    session_id,
                    &auth_key,
                )
                .unwrap()
            })
        });
        let packet = pack_server_packet(0x5f00_0000_0000_0001, 1, &body, 1, session_id, &auth_key);
        group.bench_with_input(BenchmarkId::new("unpack", size), &packet, |b, packet| {
            b.iter(|| unpack(black_box(packet), session_id, &auth_key).unwrap())
        });
    }
    group.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
