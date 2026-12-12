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

Next, [Calling methods](calling-methods.md) shows how methods, options and results work, and the
[Examples](examples/index.md) have more complete programs: keyboards, inline mode, chat
histories and more.
