# pyrorust

pyrorust is an async [Telegram](https://telegram.org) client library for Rust. It talks to
Telegram's own API, [MTProto](https://core.telegram.org/mtproto), so it works for both user
accounts and bots: everything the official apps can do, a program can do too.

```rust
{{#include ../../crates/pyrorust/tests/guide/quick_start.rs:all}}
```

## Features

- **Users and bots.** Log in with a phone number (two-step verification included), a QR code or
  a bot token.
- **The whole API.** High-level methods for messages, media, chats, members, stickers, stories,
  payments, gifts, business accounts and more, and every function of the current Telegram layer
  through [`Client::invoke`](client.md#the-raw-api).
- **Updates with handlers and filters.** Register async functions for new messages, button
  presses, inline queries and dozens of other updates; filters combine with `&`, `|` and `!`.
- **Conversations.** Ask a question and wait for the answer, as pyromod does.
- **Many accounts.** One process runs thousands of them, at about 250 KiB and four open files per
  idle account (tested with 10000). See [Running many accounts](scale.md).
- **Fast and safe.** Built on tokio, with no `unsafe` code; everything read from the network or
  from users is checked, and the parsers are fuzzed.
- **Compatible with pyrofork.** Session files, session strings, file ids and download paths are
  the same as in [pyrofork](https://github.com/xcyclonev3/pyrofork) and Pyrogram, and the
  methods have the same names. See [Migrating from pyrofork](migrating.md).

## Crates

Most programs need only the `pyrorust` crate. The others are its layers, in the same repository,
for programs that want a lower level:

| Crate | What it does |
|---|---|
| [`pyrorust`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/) | The client: methods, types, updates, handlers, filters |
| [`pyrorust-storage`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_storage/) | Session storage: SQLite, memory, session strings |
| [`pyrorust-session`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_session/) | MTProto sessions: requests, retries, reconnects |
| [`pyrorust-mtproto`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_mtproto/) | Auth keys, encryption, transports, proxies |
| [`pyrorust-errors`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_errors/) | Every RPC error Telegram documents |
| [`pyrorust-tl`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_tl/) | The Telegram API types and functions |
| [`pyrorust-tl-gen`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_tl_gen/), [`pyrorust-tl-parser`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_tl_parser/) | The TL schema parser and code generator |
| [`pyrorust-crypto`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_crypto/) | AES-IGE/CTR/CBC, RSA, DH and SRP for MTProto |

## License

pyrorust is free software under the
[GNU Lesser General Public License v3.0 or later](https://github.com/xcyclonev3/pyrorust/blob/main/LICENSE).
It is a derivative work of Pyrogram, pyrofork and TgCrypto; see
[NOTICE](https://github.com/xcyclonev3/pyrorust/blob/main/NOTICE).
