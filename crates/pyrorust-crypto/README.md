# pyrorust-crypto

The cryptography MTProto needs: AES-256 in IGE, CTR and CBC modes, SHA-1 and SHA-256, Telegram's server RSA keys, pq factorisation, Diffie-Hellman parameter checks and the SRP check of two-step verification passwords.

The AES modes give the same results as tgcrypto, function by function.

This crate is part of [pyrorust](https://github.com/xcyclonev3/pyrorust), an async Telegram MTProto client library for Rust. Most programs use the [`pyrorust`](https://github.com/xcyclonev3/pyrorust) crate rather than this one directly.

- Guide: <https://xcyclonev3.github.io/pyrorust/>
- API reference: <https://xcyclonev3.github.io/pyrorust/api/pyrorust_crypto/>

## License

LGPL-3.0-or-later. See [LICENSE](LICENSE), [COPYING](COPYING) and [NOTICE](NOTICE).
