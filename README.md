# pyrorust

A pure Rust, async (tokio) Telegram MTProto client library: a port of
[pyrofork](https://github.com/xcyclonev3/pyrofork) (a fork of Pyrogram) and of
[tgcrypto-pyrofork](https://github.com/xcyclonev3/tgcrypto-pyrofork).

> **Status: pre-alpha, nothing usable yet.** The workspace skeleton exists;
> no Telegram functionality has been ported. Progress, per-module status and the
> next step are tracked in [PORTING.md](PORTING.md). Do not depend on any crate
> of this repository until a release is tagged.

## Goals

- Feature parity with pyrofork (same method names, e.g. `send_message`), with
  optional parameters expressed as builder structs.
- Session strings and `file_id`s compatible with pyrofork, so users can migrate.
- No `unsafe` code, no panics on malformed input from the network or the user.
- Every ported unit ships with tests; wire formats are checked byte-for-byte
  against golden vectors produced by pyrofork itself.

## Crates

| Crate | Purpose |
|---|---|
| `pyrorust-crypto` | AES-256 IGE/CTR/CBC, SHA-1/256, RSA, pq factorisation, DH checks |
| `pyrorust-tl-parser` | Parser for `.tl` schema files |
| `pyrorust-tl-gen` | Code generator: Rust types + (de)serialisation from TL |
| `pyrorust-tl` | Generated Telegram API types and functions |
| `pyrorust-errors` | RPC errors generated from pyrofork's error tables |
| `pyrorust-mtproto` | Auth key generation, MTProto 2.0 encryption, transports |
| `pyrorust-session` | Connection lifecycle, invoke, retries, reconnects, DC migration |
| `pyrorust-storage` | Storage trait, SQLite and memory backends, session strings |
| `pyrorust` | High-level `Client`: methods, types, updates, handlers, filters |

## Building

Requires Rust 1.85 or newer (the MSRV is pinned in `Cargo.toml`).

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```

All tests are offline; nothing in this repository talks to Telegram servers.

## License

pyrorust is a derivative work of Pyrogram, pyrofork and TgCrypto and is licensed
under the GNU Lesser General Public License v3.0 or later
(`LGPL-3.0-or-later`). See [LICENSE](LICENSE), [COPYING](COPYING) and
[NOTICE](NOTICE).
