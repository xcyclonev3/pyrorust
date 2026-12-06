# pyrorust-tl-gen

Turns a parsed TL schema into Rust: a type per constructor, an enum per boxed type, a struct per function, and their binary serialization. Used by the build script of `pyrorust-tl`.

This crate is part of [pyrorust](https://github.com/xcyclonev3/pyrorust), an async Telegram MTProto client library for Rust. Most programs use the [`pyrorust`](https://github.com/xcyclonev3/pyrorust) crate rather than this one directly.

- Guide: <https://xcyclonev3.github.io/pyrorust/>
- API reference: <https://xcyclonev3.github.io/pyrorust/api/pyrorust_tl_gen/>

## License

LGPL-3.0-or-later. See [LICENSE](LICENSE), [COPYING](COPYING) and [NOTICE](NOTICE).
