# Hello world

Logs in as a user and sends a message to Saved Messages, the chat of the account with itself.

```rust
{{#include ../../../crates/pyrorust/tests/guide/examples/hello_world.rs:all}}
```

`ConsoleLogin` asks the login's questions on the terminal. The next run finds the session in
`my_account.session` and asks nothing. See [Authorization](../authorization.md) for bots, QR
codes and session strings.
