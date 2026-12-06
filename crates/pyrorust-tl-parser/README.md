# pyrorust-tl-parser

A parser for Telegram's TL schema files: one definition per constructor or function, with malformed lines reported as errors and constructor ids checked against the CRC32 of their definition.

This crate is part of [pyrorust](https://github.com/xcyclonev3/pyrorust), an async Telegram MTProto client library for Rust. Most programs use the [`pyrorust`](https://crates.io/crates/pyrorust) crate rather than this one directly.

- Guide: <https://xcyclonev3.github.io/pyrorust/>
- API reference: <https://docs.rs/pyrorust-tl-parser>

## License

LGPL-3.0-or-later. See [LICENSE](LICENSE), [COPYING](COPYING) and [NOTICE](NOTICE).
