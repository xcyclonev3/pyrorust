# Get dialogs

Lists the chats of a user account, as the chat list of the apps shows them: the most recent
first, with the number of unread messages. Bots have no dialogs.

```rust
{{#include ../../../crates/pyrorust/tests/guide/examples/get_dialogs.rs:all}}
```

A [`Dialog`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/types/struct.Dialog.html) also
has its last message, unread mentions, whether it is pinned, and the draft.
`get_dialogs_count` counts them without getting them.
