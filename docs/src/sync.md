# Synchronous code

The API is async, on [Tokio](https://tokio.rs). Synchronous programs, and scripts that want no
`async`, run its futures with [`pyrorust::sync`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/sync/index.html):

```rust
{{#include ../../crates/pyrorust/tests/guide/sync.rs:all}}
```

`block_on` runs the future on a runtime shared by the whole program, which keeps the clients
going (their connections and handlers) between calls. Its own `Result` fails only when that
runtime can't be built; the second `?` is the method's.

`sync::idle` and `sync::compose` are the synchronous `idle` and `compose`.
