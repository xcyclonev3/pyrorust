# Quick start

This bot answers every text sent to it in private with the same text.

```rust
{{#include ../../crates/pyrorust/tests/guide/quick_start.rs:all}}
```

Replace the api_id, the api_hash and the bot token with your own (see
[Installation](installation.md)), then `cargo run`. Send the bot a message: it answers. Ctrl+C
stops it.

What happens:

1. [`ClientConfig::new`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/struct.ClientConfig.html)
   takes a session name, the api_id and the api_hash. The session is saved in `my_bot.session`,
   so the next start doesn't log in again.
2. [`Client::add_handler`](updates.md) registers `echo` for new messages that pass the filter:
   private chats and texts.
3. `start` connects, logs the bot in and starts handling updates. `pyrorust::idle` waits for
   Ctrl+C, and `stop` saves the session and disconnects.

The repository has more examples in
[`crates/pyrorust/examples`](https://github.com/xcyclonev3/pyrorust/tree/main/crates/pyrorust/examples):
an echo bot with a `/start` command, a user login on the terminal, and a bot that downloads the
files sent to it.
