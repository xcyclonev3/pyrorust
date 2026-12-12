# Use inline bots

Asks an inline bot for results, as typing `@gif hello` in a chat does, and sends the first one.
Only user accounts can do this.

```rust
{{#include ../../../crates/pyrorust/tests/guide/examples/use_inline_bots.rs:all}}
```

`get_inline_bot_results` answers with the raw API's `messages.BotResults`, from the
[`pyrorust-tl`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_tl/) crate; add it to
`Cargo.toml` as in [Installation](../installation.md). Its `query_id` and a result's `id` are
what `send_inline_bot_result` needs.
