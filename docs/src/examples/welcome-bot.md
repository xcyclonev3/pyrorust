# Welcome bot

Greets the users who join a group, with a mention of each. Add the bot to the group first; the
bot sees service messages such as joins even with its privacy mode on.

```rust
{{#include ../../../crates/pyrorust/tests/guide/examples/welcome_bot.rs:all}}
```

`filters::chat` takes ids and usernames, so the bot only greets in the chats listed; drop it to
greet everywhere. The names are [Markdown links](../text-formatting.md) to `tg://user?id=…`,
which Telegram shows as mentions.
