# pyrorust

pyrorust is an async [Telegram](https://telegram.org) client library for Rust. It speaks
Telegram's own protocol, [MTProto](https://core.telegram.org/mtproto), so one program can run a
bot, log in as a user account, or run thousands of either, with everything the official apps can
do.

```rust
{{#include ../../crates/pyrorust/tests/guide/quick_start.rs:all}}
```

<ul class="paths">
  <li><a href="installation.html"><strong>Getting started</strong><span>Add the crate, get an api_id from Telegram, and run the bot above in five minutes.</span></a></li>
  <li><a href="examples/index.html"><strong>Examples</strong><span>Small complete programs: keyboards, inline mode, welcome messages, chat history.</span></a></li>
  <li><a href="client.html"><strong>Guides</strong><span>Handlers, filters, files, sessions, flood waits, proxies and running many accounts.</span></a></li>
  <li><a href="faq/index.html"><strong>FAQ</strong><span>Answers to the errors and surprises people meet first.</span></a></li>
  <li><a href="api.html"><strong>API reference</strong><span>Every method, type and option, generated from the source.</span></a></li>
</ul>

## Why pyrorust

- **Users and bots.** Log in with a phone number (two-step verification included), a QR code or
  a bot token.
- **The whole API.** High-level methods for messages, media, chats, members, stickers, stories,
  payments, gifts, business accounts and more, and every function of the current Telegram layer
  through [`Client::invoke`](raw-api.md).
- **Updates with handlers and filters.** Register async functions for new messages, button
  presses, inline queries and dozens of other updates; filters combine with `&`, `|` and `!`.
- **Conversations.** Ask a question and wait for the answer, as pyromod does.
- **Many accounts.** One process runs thousands of them, at about 250 KiB and four open files per
  idle account (measured with 10000). See [Running many accounts](scale.md).
- **Safe by construction.** Built on tokio, with no `unsafe` code; everything read from the
  network or from users is checked, and the parsers are fuzzed.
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
