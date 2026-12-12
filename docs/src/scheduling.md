# Scheduled tasks

A client is cheap to clone and every method takes `&self`, so a task can use it on a timer while
handlers run. Tokio's timers are enough; no scheduler crate is needed.

## Every so often

```rust
{{#include ../../crates/pyrorust/tests/guide/scheduling.rs:interval}}
```

Start the task after the client, and stop it before the client stops:

```rust
{{#include ../../crates/pyrorust/tests/guide/scheduling.rs:run}}
```

`interval` ticks at once, then every hour. For a fixed time of day, compute the time left until
then and `tokio::time::sleep` for it at each turn of the loop.

## Messages Telegram sends later

For a message that should go out at a given time, Telegram can do the waiting:
`schedule_date` keeps the message on the server, which sends it at that time even if the program
has stopped.

```rust
{{#include ../../crates/pyrorust/tests/guide/scheduling.rs:server}}
```

The chat shows scheduled messages to the sender until they are sent; `get_scheduled_messages`
lists them and `delete_scheduled_messages` cancels them.
