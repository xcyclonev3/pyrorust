# Callback queries

Answers presses on inline buttons with callback data, such as the ones of
[Bot keyboards](bot-keyboards.md). A press shows a spinner on the button until the bot answers.

```rust
{{#include ../../../crates/pyrorust/tests/guide/examples/callback_queries.rs:all}}
```

`show_alert` shows the text in a dialog the user must close; without it the text appears briefly
at the top of the chat. To pick presses by their data, give the handler a filter such as
`filters::callback::regex("^page_\\d+$")`; see [Filters](../filters.md#other-updates).
