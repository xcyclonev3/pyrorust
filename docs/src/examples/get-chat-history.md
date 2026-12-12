# Get chat history

Reads the latest messages of a chat, newest first. Only user accounts can read histories: bots see
the messages they receive and nothing older.

```rust
{{#include ../../../crates/pyrorust/tests/guide/examples/get_chat_history.rs:all}}
```

`limit: 0` reads the whole history, 100 messages per request. `offset_id` and `offset_date` in
[`GetChatHistoryOptions`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/methods/history/struct.GetChatHistoryOptions.html)
start from an older point; `search_messages` finds messages by text or by kind of media.
