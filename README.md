# pyrorust

A pure Rust, async (tokio) Telegram MTProto client library: a port of
[pyrofork](https://github.com/xcyclonev3/pyrofork) (a fork of Pyrogram) and of
[tgcrypto-pyrofork](https://github.com/xcyclonev3/tgcrypto-pyrofork).

> **Status: pre-release.** Every part of pyrofork and tgcrypto-pyrofork is
> ported and checked against pyrofork's own tests and golden vectors (see
> [PORTING.md](PORTING.md)), but no version has been published yet, and the
> API may still change before 0.1.0.

## Example

```rust,no_run
use pyrorust::{Client, ClientConfig, SendOptions};

#[tokio::main]
async fn main() -> Result<(), pyrorust::ClientError> {
    let mut config = ClientConfig::new("my_bot", 12345, "0123456789abcdef0123456789abcdef");
    config.bot_token = Some("123:ABC".into());
    let client = Client::new(config);
    client.start().await?;
    client
        .send_message("me", "**Hello** from pyrorust", SendOptions::default())
        .await?;
    client.stop().await;
    Ok(())
}
```

More in [`crates/pyrorust/examples`](crates/pyrorust/examples).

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

Requires Rust 1.89 or newer (the MSRV is pinned in `Cargo.toml`).

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```

All tests are offline; nothing in this repository talks to Telegram servers.
`tools/check.sh` runs everything CI runs (formatting, clippy, tests on stable
and on the MSRV, documentation). Fuzz targets are in [`fuzz/`](fuzz/README.md).

## Versioning

pyrorust follows [Semantic Versioning](https://semver.org). Every crate of
the workspace has the same version.

- Before 1.0.0, a minor release (0.x.0) may break the API; a patch release
  (0.x.y) does not.
- From 1.0.0, breaking changes wait for the next major version.
- The Telegram layer is part of the API. A new layer changes the generated
  types of `pyrorust-tl`, so it comes in a minor release before 1.0.0 and in
  a major release after it.
- Raising the minimum supported Rust version (`rust-version` in
  `Cargo.toml`) is not a breaking change, but it is listed in the changelog.
- Session files, session strings and file ids stay readable by pyrofork and
  by later pyrorust versions.

Changes are listed in [CHANGELOG.md](CHANGELOG.md).

## License

pyrorust is a derivative work of Pyrogram, pyrofork and TgCrypto and is licensed
under the GNU Lesser General Public License v3.0 or later
(`LGPL-3.0-or-later`). See [LICENSE](LICENSE), [COPYING](COPYING) and
[NOTICE](NOTICE).
