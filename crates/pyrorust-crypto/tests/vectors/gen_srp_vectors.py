#!/usr/bin/env python3
"""Golden vectors for the 2FA password check (SRP), made by pyrofork's
pyrogram.utils.compute_password_hash / compute_password_check.

Run from the pyrorust repo with pyrofork installed:
    .venv/bin/python crates/pyrorust-crypto/tests/vectors/gen_srp_vectors.py \\
        > crates/pyrorust-crypto/tests/vectors/pyrofork_srp.txt

One case per line: salt1 salt2 g srp_B password(hex utf-8) a | x A M1 (hex).
p is pyrofork's CURRENT_DH_PRIME for every case.
"""

import os
import random

from pyrogram import raw, utils
from pyrogram.crypto.prime import CURRENT_DH_PRIME

rng = random.Random(20261204)
P = CURRENT_DH_PRIME.to_bytes(256, "big")


def rand_bytes(n):
    return bytes(rng.getrandbits(8) for _ in range(n))


PASSWORDS = ["", "hunter2", "correct horse battery staple", "pässwörd ✓", "x" * 300]

for i in range(12):
    salt1 = rand_bytes(rng.choice([8, 16, 32, 40]))
    salt2 = rand_bytes(16)
    g = rng.choice([2, 3, 4, 5, 6, 7])
    srp_b = (rng.randrange(2, CURRENT_DH_PRIME - 1)).to_bytes(256, "big")
    password = PASSWORDS[i % len(PASSWORDS)]
    a = rand_bytes(256)
    algo = raw.types.PasswordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow(
        salt1=salt1, salt2=salt2, g=g, p=P
    )
    r = raw.types.account.Password(
        new_algo=raw.types.PasswordKdfAlgoUnknown(),
        new_secure_algo=raw.types.SecurePasswordKdfAlgoUnknown(),
        secure_random=b"",
        current_algo=algo,
        srp_B=srp_b,
        srp_id=1234,
        has_password=True,
    )
    real_urandom = utils.os.urandom
    utils.os.urandom = lambda n, a=a: a
    try:
        check = utils.compute_password_check(r, password)
    finally:
        utils.os.urandom = real_urandom
    x = utils.compute_password_hash(algo, password)
    print(" ".join(v.hex() if isinstance(v, bytes) else str(v) for v in [
        salt1, salt2, g, srp_b, password.encode(), a, "|", x, check.A, check.M1
    ]))
