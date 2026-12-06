# pyrorust

[![crates.io](https://img.shields.io/crates/v/pyrorust.svg)](https://crates.io/crates/pyrorust)
[![docs.rs](https://img.shields.io/docsrs/pyrorust)](https://docs.rs/pyrorust)
[![CI](https://github.com/xcyclonev3/pyrorust/actions/workflows/ci.yml/badge.svg)](https://github.com/xcyclonev3/pyrorust/actions/workflows/ci.yml)
[![License: LGPL-3.0-or-later](https://img.shields.io/badge/license-LGPL--3.0--or--later-blue.svg)](https://github.com/xcyclonev3/pyrorust/blob/main/LICENSE)

An async [Telegram](https://telegram.org) [MTProto](https://core.telegram.org/mtproto) client
library for Rust, for user accounts and bots, with the API of
[pyrofork](https://github.com/xcyclonev3/pyrofork).

```rust
use pyrorust::filters;
use pyrorust::types::Message;
use pyrorust::{Client, ClientConfig, Handler, HandlerError, SendOptions};

async fn hello(client: Client, message: Message) -> Result<(), HandlerError> {
    message
        .reply_text(&client, "Hello from **pyrorust**!", true, SendOptions::default())
        .await?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), pyrorust::ClientError> {
    let config = ClientConfig::new("my_account", 12345, "0123456789abcdef0123456789abcdef");
    let client = Client::new(config);
    client.add_handler(Handler::message(hello, Some(filters::private())), 0);
    client.run().await?;
    Ok(())
}
```

**pyrorust** is a modern, elegant and asynchronous [MTProto API](https://core.telegram.org/api)
framework. It lets you interact with Telegram's main API as a user or as a bot (bot API
alternative), from Rust.

## Documentation

- **[The guide](https://xcyclonev3.github.io/pyrorust/)**: installation, authorization, handlers,
  filters, files, sessions, errors, and migrating from pyrofork.
- **[The API reference](https://docs.rs/pyrorust)** on docs.rs.
- [Examples](https://github.com/xcyclonev3/pyrorust/tree/main/crates/pyrorust/examples): an echo
  bot, a user login, downloads.

## Features

- **Ready**: install with `cargo add pyrorust tokio --features tokio/full`, get your
  [API key](https://my.telegram.org/apps), and start.
- **Easy**: a clean API with the method names of pyrofork, such as `send_message` and
  `download_media`, and options with defaults.
- **Elegant**: low-level details are abstracted and re-presented in a more convenient way.
- **Fast**: built on [tokio](https://tokio.rs), in pure Rust, with parallel uploads and
  downloads.
- **Typed**: every type and method of the API is a Rust type, checked at compile time.
- **Async**: everything is async, and `pyrorust::sync` runs it from synchronous code.
- **Safe**: no `unsafe` code; everything read from the network is checked, and the parsers are
  fuzzed.
- **Powerful**: full access to Telegram's API to do what the official apps do, and more, through
  the raw API.
- **Compatible**: session files, session strings and file ids of pyrofork and Pyrogram work as
  they are.

## Installing

```toml
[dependencies]
pyrorust = "0.1"
tokio = { version = "1", features = ["full"] }
```

pyrorust needs Rust 1.89 or newer.

## Crates

| Crate | What it does |
|---|---|
| [`pyrorust`](https://docs.rs/pyrorust) | The client: methods, types, updates, handlers, filters |
| [`pyrorust-storage`](https://docs.rs/pyrorust-storage) | Session storage: SQLite, memory, session strings |
| [`pyrorust-session`](https://docs.rs/pyrorust-session) | MTProto sessions: requests, retries, reconnects |
| [`pyrorust-mtproto`](https://docs.rs/pyrorust-mtproto) | Auth keys, encryption, transports, proxies |
| [`pyrorust-errors`](https://docs.rs/pyrorust-errors) | Every RPC error Telegram documents |
| [`pyrorust-tl`](https://docs.rs/pyrorust-tl) | The Telegram API types and functions |
| [`pyrorust-tl-gen`](https://docs.rs/pyrorust-tl-gen), [`pyrorust-tl-parser`](https://docs.rs/pyrorust-tl-parser) | The TL schema parser and code generator |
| [`pyrorust-crypto`](https://docs.rs/pyrorust-crypto) | AES-IGE/CTR/CBC, RSA, DH and SRP for MTProto |

## Contributing

```sh
tools/check.sh
```

runs everything CI runs: formatting, clippy, the tests on stable and on the minimum Rust
version, and the documentation. The tests are offline: nothing in them talks to Telegram. Fuzz
targets are in [`fuzz/`](https://github.com/xcyclonev3/pyrorust/tree/main/fuzz), and the guide
is built with `mdbook build docs`.

## Versioning

pyrorust follows [Semantic Versioning](https://semver.org), and every crate of the workspace has
the same version.

- Before 1.0.0, a minor release (0.x.0) may break the API; a patch release (0.x.y) does not.
- The Telegram layer is part of the API: a new layer comes in a minor release before 1.0.0, and
  in a major release after it.
- Raising the minimum Rust version is not a breaking change, but it is listed in the changelog.
- Session files, session strings and file ids stay readable by pyrofork and by later versions.

Changes are listed in the
[changelog](https://github.com/xcyclonev3/pyrorust/blob/main/CHANGELOG.md).

## License

pyrorust is free software under the
[GNU Lesser General Public License v3.0 or later](https://github.com/xcyclonev3/pyrorust/blob/main/LICENSE).
It is a derivative work of Pyrogram, pyrofork and TgCrypto; see
[NOTICE](https://github.com/xcyclonev3/pyrorust/blob/main/NOTICE) and
[COPYING](https://github.com/xcyclonev3/pyrorust/blob/main/COPYING).
