# pyrorust-tl-parser

A parser for Telegram's TL schema files: one definition per constructor or function, with malformed lines reported as errors and constructor ids checked against the CRC32 of their definition.

This crate is part of [pyrorust](https://github.com/xcyclonev3/pyrorust), an async Telegram MTProto client library for Rust. Most programs use the [`pyrorust`](https://github.com/xcyclonev3/pyrorust) crate rather than this one directly.

- Guide: <https://xcyclonev3.github.io/pyrorust/>
- API reference: <https://xcyclonev3.github.io/pyrorust/api/pyrorust_tl_parser/>

## License

LGPL-3.0-or-later. See [LICENSE](LICENSE), [COPYING](COPYING) and [NOTICE](NOTICE).
