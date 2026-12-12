# Inline queries

Answers inline queries: what a user types after the bot's username in any chat, as in
`@your_bot docs`. Turn inline mode on first, with `/setinline` in
[@BotFather](https://t.me/BotFather).

```rust
{{#include ../../../crates/pyrorust/tests/guide/examples/inline_queries.rs:all}}
```

The user sees the results as a list above the keyboard; choosing one sends its message to the
chat, \"via @your_bot\". `query.query` holds the text typed, to pick the results by. Results can
be articles, photos, GIFs, videos, documents, locations and more: see
[`InlineQueryResult`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/types/enum.InlineQueryResult.html).
`cache_time` is how many seconds Telegram may give the same results to the same query without
asking the bot again.
