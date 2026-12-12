# Raw updates

Prints every update Telegram sends, as the raw API has it. This is the way to see an update no
typed handler covers yet, or to learn what Telegram sends when something happens.

```rust
{{#include ../../../crates/pyrorust/tests/guide/examples/raw_updates.rs:all}}
```

The handler gets a [`RawUpdate`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/dispatcher/struct.RawUpdate.html):
the update, and the users and chats that came with it, by id. Raw handlers run besides the typed
handlers of other groups; see [The raw API](../raw-api.md).
