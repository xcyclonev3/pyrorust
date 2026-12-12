# pyrorust

[![CI](https://github.com/xcyclonev3/pyrorust/actions/workflows/ci.yml/badge.svg)](https://github.com/xcyclonev3/pyrorust/actions/workflows/ci.yml)
[![Docs](https://github.com/xcyclonev3/pyrorust/actions/workflows/docs.yml/badge.svg)](https://xcyclonev3.github.io/pyrorust/)
[![Rust 1.100+](https://img.shields.io/badge/rust-1.100%2B-orange.svg)](https://github.com/xcyclonev3/pyrorust/blob/main/Cargo.toml)
[![Telegram layer 234](https://img.shields.io/badge/Telegram%20layer-234-2CA5E0.svg)](https://core.telegram.org/api/layers)
[![unsafe forbidden](https://img.shields.io/badge/unsafe-forbidden-success.svg)](https://github.com/rust-secure-code/safety-dance/)
[![License: LGPL-3.0-or-later](https://img.shields.io/badge/license-LGPL--3.0--or--later-blue.svg)](https://github.com/xcyclonev3/pyrorust/blob/main/LICENSE)

An async Rust client for [Telegram](https://telegram.org)'s own API,
[MTProto](https://core.telegram.org/mtproto), for user accounts and bots. It has the API of
[pyrofork](https://github.com/xcyclonev3/pyrofork) (the same methods, types, filters and
handlers), reads pyrofork's session files and file ids, and runs thousands of accounts in one
process.

**[Guide](https://xcyclonev3.github.io/pyrorust/)** ·
**[API reference](https://xcyclonev3.github.io/pyrorust/api/pyrorust/)** ·
[Examples](https://github.com/xcyclonev3/pyrorust/tree/main/crates/pyrorust/examples) ·
[Migrating from pyrofork](https://xcyclonev3.github.io/pyrorust/migrating.html) ·
[Changelog](https://github.com/xcyclonev3/pyrorust/blob/main/CHANGELOG.md)

```rust
use pyrorust::filters::{self, CommandOptions};
use pyrorust::types::Message;
use pyrorust::{Client, ClientConfig, Handler, HandlerError, SendOptions};

async fn start(client: Client, message: Message) -> Result<(), HandlerError> {
    let hello = "Hi! Send me any text.";
    message
        .reply_text(&client, hello, false, SendOptions::default())
        .await?;
    Ok(())
}

async fn echo(client: Client, message: Message) -> Result<(), HandlerError> {
    if let Some(text) = &message.text {
        message
            .reply_text(&client, text, true, SendOptions::default())
            .await?;
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let api_id = std::env::var("API_ID")?.parse()?;
    let mut config = ClientConfig::new("my_bot", api_id, std::env::var("API_HASH")?);
    config.bot_token = Some(std::env::var("BOT_TOKEN")?);
    let client = Client::new(config);

    let start_command = filters::command(&["start"], CommandOptions::default());
    let texts = filters::private() & filters::text() & !start_command.clone();
    client.add_handler(Handler::message(start, Some(start_command)), 0);
    client.add_handler(Handler::message(echo, Some(texts)), 0);

    // Connect, log in, handle updates until Ctrl+C, then save the session.
    client.run().await?;
    Ok(())
}
```

## Contents

- [Features](#features)
- [Installing](#installing)
- [Getting started](#getting-started)
- [Examples](#examples)
- [Coming from pyrofork](#coming-from-pyrofork)
- [In production](#in-production)
- [Crates](#crates)
- [Stability](#stability)
- [Security](#security)
- [Contributing](#contributing)
- [License](#license)

## Features

- **Users and bots.** Log in with a phone number and code (two-step verification included), a QR
  code, a bot token or a session string.
- **pyrofork's API.** `send_message`, `download_media`, `get_chat_history` and the rest of
  pyrofork's methods, with the same names and types; keyword arguments become an options struct
  with defaults.
- **The whole Telegram API.** Every type and function of layer 234 is a Rust type, for what the
  high-level methods don't cover: `client.invoke(&functions::…)`.
- **Handlers and filters.** Async functions for new messages, edits, button presses, inline
  queries and the other updates. Filters combine with `&`, `|` and `!`; the `regex` and `command`
  filters take Python's regular expressions and match as pyrofork's do.
- **Conversations.** Ask a question and wait for the answer, as pyromod does.
- **Files.** Uploads and downloads in parts, four in flight, with progress and cancellation;
  downloads as a stream or to pyrofork's paths.
- **Errors you can match.** Each of the 720 errors Telegram documents is an `RpcErrorKind`. Flood
  waits below `sleep_threshold` are waited out; lost connections and server errors are retried.
- **Synchronous code too.** `pyrorust::sync::block_on` runs any method from code without async.
- **Proxies and transports.** SOCKS4, SOCKS5 and HTTP proxies, and the five TCP transports of
  MTProto, obfuscated ones included.

## Installing

pyrorust is used from this repository's main branch; it is not published on crates.io.

```toml
[dependencies]
pyrorust = { git = "https://github.com/xcyclonev3/pyrorust" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }

# Optional: the raw API types and functions, and the error kinds.
pyrorust-tl = { git = "https://github.com/xcyclonev3/pyrorust" }
pyrorust-errors = { git = "https://github.com/xcyclonev3/pyrorust" }
```

- pyrorust needs Rust 1.100 or newer.
- `Cargo.lock` pins the commit. `cargo update -p pyrorust` moves to the latest one, and
  `rev = "<commit>"` pins one in `Cargo.toml`. Read the
  [changelog](https://github.com/xcyclonev3/pyrorust/blob/main/CHANGELOG.md) before updating.
- SQLite is bundled: there is no system library to install.

Every program that talks to Telegram needs an api_id and an api_hash: log in at
<https://my.telegram.org>, open **API development tools** and create an app. A bot also needs the
token [@BotFather](https://t.me/BotFather) gives it. Keep all three out of version control.

## Getting started

The bot at the top answers `/start` and repeats every other text sent to it in private:

```sh
API_ID=12345 API_HASH=0123456789abcdef0123456789abcdef BOT_TOKEN=123456:ABC-DEF cargo run
```

The first start logs in and saves the session in `my_bot.session`; later starts reuse it. To log
in as a user instead, leave out the bot token and call
`client.start_with_login(&pyrorust::ConsoleLogin)`, which asks for the phone number, the code and
the password on the terminal (see
[`user_login.rs`](https://github.com/xcyclonev3/pyrorust/blob/main/crates/pyrorust/examples/user_login.rs)).

Once started, a client sends, calls the raw API, and reports Telegram's errors by kind:

```rust
use pyrorust::{Client, ClientError, SendOptions};
use pyrorust_errors::RpcErrorKind;
use pyrorust_tl::{enums, functions};

async fn tour(client: &Client) -> Result<(), ClientError> {
    // pyrofork's methods; their keyword arguments are an options struct.
    let options = SendOptions {
        disable_notification: true,
        ..Default::default()
    };
    client
        .send_message("me", "**Bold** and __italic__", options)
        .await?;

    // Any function of the Telegram API, typed.
    let enums::Config::Config(config) = client.invoke(&functions::help::GetConfig {}).await?;
    println!("connected to data center {}", config.this_dc);

    // Telegram's errors, matched by kind.
    let sent = client
        .send_message("someone", "Hi!", SendOptions::default())
        .await;
    if let Err(error) = sent {
        match pyrorust::rpc_error(&error) {
            Some(rpc) if rpc.is(RpcErrorKind::UsernameNotOccupied) => {
                println!("nobody has that username");
            }
            _ => return Err(error),
        }
    }
    Ok(())
}
```

The [guide](https://xcyclonev3.github.io/pyrorust/) goes on from here: authorization, handlers
and filters, messages and media, files, sessions, errors, conversations and synchronous code.

## Examples

| Example | What it does | Run it |
|---|---|---|
| [`echo_bot`](https://github.com/xcyclonev3/pyrorust/blob/main/crates/pyrorust/examples/echo_bot.rs) | Answers `/start` and repeats texts | `API_ID=… API_HASH=… BOT_TOKEN=… cargo run --example echo_bot` |
| [`user_login`](https://github.com/xcyclonev3/pyrorust/blob/main/crates/pyrorust/examples/user_login.rs) | Logs a user in on the terminal | `API_ID=… API_HASH=… cargo run --example user_login` |
| [`download_media`](https://github.com/xcyclonev3/pyrorust/blob/main/crates/pyrorust/examples/download_media.rs) | Saves the files sent to a bot | `API_ID=… API_HASH=… BOT_TOKEN=… cargo run --example download_media` |

Run them from a clone of this repository.

## Coming from pyrofork

Code moves over mostly line by line:

| pyrofork | pyrorust |
|---|---|
| `Client("name", api_id=…, api_hash=…, bot_token=…)` | `ClientConfig::new("name", api_id, api_hash)`, then set `bot_token` |
| `@app.on_message(filters.private, group=1)` | `client.add_handler(Handler::message(f, Some(filters::private())), 1)` |
| `await app.send_message(chat, text, disable_notification=True)` | `client.send_message(chat, text, SendOptions { disable_notification: true, ..Default::default() }).await?` |
| `except FloodWait as e:` | `pyrorust::rpc_error(&error)` and `RpcErrorKind::FloodWait` |
| `await app.invoke(raw.functions.help.GetConfig())` | `client.invoke(&functions::help::GetConfig {}).await?` |
| `raise ContinuePropagation` | `return Err(HandlerError::ContinuePropagation)` |

Session files, session strings, file ids and file unique ids written by pyrofork (or Pyrogram)
work as they are, in both directions. The
[migration guide](https://xcyclonev3.github.io/pyrorust/migrating.html) lists every difference.

## In production

**Many accounts.** Each account is a `Client`, and all of them share one tokio runtime. Measured
with [`tests/scale.rs`](https://github.com/xcyclonev3/pyrorust/blob/main/crates/pyrorust/tests/scale.rs)
on a laptop, against an in-process fake server:

| Per idle account | |
|---|---|
| Memory | about 250 KiB (2.5 GiB for 10000 accounts) |
| Open files | 4: the connection, the session file and its `-wal` and `-shm` files |
| CPU | 10000 accounts together use about 12% of one core |

10000 accounts together handled 138000 updates a second with handlers that do nothing. The
[scale guide](https://xcyclonev3.github.io/pyrorust/scale.html) covers the settings for this
(`workers`, `max_message_cache_size`, `no_updates`), starting accounts in batches, and file
limits.

**Failures stay contained.** A handler that panics is caught and reported to the error handlers;
its account keeps handling updates. Dropped connections reconnect within a second, at a random
moment, so thousands of clients don't reconnect at once; failed starts back off up to 16 seconds.

**Sessions.** Session files are SQLite in write-ahead-log mode and readable by their owner only
(mode 0600 on Unix). Sessions can also live in memory (`in_memory`) or in a session string
(`ClientConfig::session_string`, `Client::export_session_string`).

**Logging.** pyrorust logs with [`tracing`](https://docs.rs/tracing): connections,
reconnections, flood waits and failed handlers. Install a subscriber to see them, for example
`tracing_subscriber::fmt().with_env_filter("pyrorust=info").init()` with
[`tracing-subscriber`](https://docs.rs/tracing-subscriber).

**Platforms.** CI tests Linux and macOS, on stable Rust and on Rust 1.100.

## Crates

Most programs need only `pyrorust`. The others are its layers, usable on their own:

| Crate | What it does |
|---|---|
| [`pyrorust`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/) | The client: methods, types, updates, handlers, filters |
| [`pyrorust-storage`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_storage/) | Session storage: SQLite, memory, session strings |
| [`pyrorust-session`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_session/) | MTProto sessions: requests, acks, retries, reconnects |
| [`pyrorust-mtproto`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_mtproto/) | Auth keys, encryption, transports, proxies |
| [`pyrorust-errors`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_errors/) | The RPC errors Telegram documents |
| [`pyrorust-tl`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_tl/) | The Telegram API types and functions |
| [`pyrorust-tl-gen`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_tl_gen/), [`pyrorust-tl-parser`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_tl_parser/) | The TL schema parser and code generator |
| [`pyrorust-crypto`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_crypto/) | AES-IGE/CTR/CBC, RSA, Diffie-Hellman and SRP for MTProto |

## Stability

The main branch is what pyrorust ships. Every commit on it passes CI: formatting, clippy with
warnings as errors, the tests on Linux and macOS with stable Rust and Rust 1.100, the
documentation, a build with the minimum dependency versions, a license and advisory check, and a
minute of fuzzing per target. Advisories are checked again every week.

- Changes that need code changes (a new Telegram layer, a changed method, a raised minimum Rust
  version) are marked **Breaking** in the
  [changelog](https://github.com/xcyclonev3/pyrorust/blob/main/CHANGELOG.md), under their date.
- Session files, session strings and file ids stay readable by pyrofork and by later commits.
- Public enums that follow Telegram's growing sets are `#[non_exhaustive]`: match them with a `_`
  arm, and new variants won't break your build.

## Security

pyrorust forbids `unsafe` code in every crate. Everything read from the network or from users is
checked before use: MTProto's message keys, ids and Diffie-Hellman parameters, TL data (a reader
that never panics, with limits on lengths and nesting), and compressed data. The parsers have
[fuzz targets](https://github.com/xcyclonev3/pyrorust/tree/main/fuzz) that run in CI.

A session file or session string gives full access to its account: store it as you would a
password.

Report vulnerabilities privately, as [SECURITY.md](https://github.com/xcyclonev3/pyrorust/blob/main/SECURITY.md)
describes, not in a public issue.

## Contributing

```sh
tools/check.sh
```

runs what CI runs: formatting, clippy, the tests on stable and on the minimum Rust version, and
the documentation. The tests are offline: a fake server in the same process plays Telegram, so
nothing in them talks to Telegram or needs an account.

- Fuzzing: `cd fuzz && cargo +nightly fuzz run -O <target>` (targets in
  [`fuzz/fuzz_targets`](https://github.com/xcyclonev3/pyrorust/tree/main/fuzz/fuzz_targets)).
- Benchmarks: `cargo bench -p pyrorust` (update pipeline, transfers), and the benches of the
  crypto, TL, MTProto and session crates.
- The guide: `mdbook build docs`. Its code lives in
  [`crates/pyrorust/tests/guide`](https://github.com/xcyclonev3/pyrorust/tree/main/crates/pyrorust/tests/guide)
  and compiles with the tests, as does the code of this README.

## License

pyrorust is free software under the
[GNU Lesser General Public License v3.0 or later](https://github.com/xcyclonev3/pyrorust/blob/main/LICENSE).
It is a derivative work of [Pyrogram](https://github.com/pyrogram/pyrogram),
[pyrofork](https://github.com/xcyclonev3/pyrofork) and TgCrypto; see
[NOTICE](https://github.com/xcyclonev3/pyrorust/blob/main/NOTICE) and
[COPYING](https://github.com/xcyclonev3/pyrorust/blob/main/COPYING).
