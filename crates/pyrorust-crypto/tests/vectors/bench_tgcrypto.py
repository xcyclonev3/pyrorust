#!/usr/bin/env python3
"""tgcrypto-pyrofork throughput for the sizes of benches/aes_modes.rs (MiB/s)."""

import timeit

import tgcrypto

KEY, IV32 = b"\x42" * 32, b"\x24" * 32

for size in (1024, 64 * 1024, 1024 * 1024):
    data = b"\xa5" * size
    cases = {
        "ige_encrypt": lambda: tgcrypto.ige256_encrypt(data, KEY, IV32),
        "ige_decrypt": lambda: tgcrypto.ige256_decrypt(data, KEY, IV32),
        "ctr": lambda: tgcrypto.ctr256_encrypt(data, KEY, bytearray(16), bytearray(1)),
        "cbc_encrypt": lambda: tgcrypto.cbc256_encrypt(data, KEY, bytearray(16)),
        "cbc_decrypt": lambda: tgcrypto.cbc256_decrypt(data, KEY, bytearray(16)),
    }
    for name, f in cases.items():
        number = max(1, (32 << 20) // size)
        best = min(timeit.repeat(f, number=number, repeat=5)) / number
        print(f"{name:12} {size:>8} {size / best / (1 << 20):10.1f} MiB/s")
