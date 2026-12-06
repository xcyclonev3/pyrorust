# pyrorust-errors

Every RPC error Telegram documents, by code and id. `RpcError::new` turns an `rpc_error` into a typed error; numbers in the message (such as the seconds of `FLOOD_WAIT_17`) are kept as its value.

This crate is part of [pyrorust](https://github.com/xcyclonev3/pyrorust), an async Telegram MTProto client library for Rust. Most programs use the [`pyrorust`](https://github.com/xcyclonev3/pyrorust) crate rather than this one directly.

- Guide: <https://xcyclonev3.github.io/pyrorust/>
- API reference: <https://xcyclonev3.github.io/pyrorust/api/pyrorust_errors/>

## License

LGPL-3.0-or-later. See [LICENSE](LICENSE), [COPYING](COPYING) and [NOTICE](NOTICE).
