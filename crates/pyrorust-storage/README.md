# pyrorust-storage

Where a client keeps its session: the `Storage` trait, SQLite storage on disk or in memory, and session strings.

The SQLite schema and the session strings are those of Pyrogram and pyrofork, so `.session` files and session strings move between them and pyrorust unchanged.

This crate is part of [pyrorust](https://github.com/xcyclonev3/pyrorust), an async Telegram MTProto client library for Rust. Most programs use the [`pyrorust`](https://github.com/xcyclonev3/pyrorust) crate rather than this one directly.

- Guide: <https://xcyclonev3.github.io/pyrorust/>
- API reference: <https://xcyclonev3.github.io/pyrorust/api/pyrorust_storage/>

## License

LGPL-3.0-or-later. See [LICENSE](LICENSE), [COPYING](COPYING) and [NOTICE](NOTICE).
