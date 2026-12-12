# Get chat members

Lists the members of a group or channel, then only its administrators. In channels, only
administrators can see the members.

```rust
{{#include ../../../crates/pyrorust/tests/guide/examples/get_chat_members.rs:all}}
```

Telegram limits how many members of a big group anyone can list. The other filters of
[`ChatMembersFilter`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/types/enum.ChatMembersFilter.html)
list banned or restricted members, bots and recent members; `query` searches members by name.
