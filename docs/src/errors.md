# Errors and flood waits

Every method returns `Result<_, ClientError>`. A
[`ClientError`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/enum.ClientError.html) says what went
wrong: a peer the client doesn't know (`PeerNotFound`), a bad argument (`InvalidArgument`), a
lost connection, or, most often, an error Telegram answered with.

## Telegram's errors

Telegram's errors have a code (400, 403, 420, ...) and an id such as `USERNAME_NOT_OCCUPIED` or
`FLOOD_WAIT_X`. `pyrorust::rpc_error` gets one out of a `ClientError`, and its `kind`
names every known error of the
[`pyrorust-errors`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_errors/) crate (add it to your `Cargo.toml`, with
the same version as `pyrorust`):

```rust
{{#include ../../crates/pyrorust/tests/guide/errors.rs:rpc}}
```

`value` is the number in the id, such as the seconds of `FLOOD_WAIT_X`. The ids and their
descriptions are Telegram's, as in [the API documentation](https://core.telegram.org/api/errors).

## Flood waits

Telegram limits how fast an account can make requests, and answers too many with
`FLOOD_WAIT_X`: wait X seconds. The client waits out flood waits of up to
`sleep_threshold` seconds (10 by default) and sends the request again, so short limits go
unnoticed; longer ones reach the program as errors.

```rust
{{#include ../../crates/pyrorust/tests/guide/errors.rs:threshold}}
```

A negative threshold waits out every flood wait.

## Logging

The client logs with [`tracing`](https://docs.rs/tracing): connections, reconnections, failed
handlers and flood waits. Install a subscriber to see them, for example with
[`tracing-subscriber`](https://docs.rs/tracing-subscriber):

```rust,ignore
tracing_subscriber::fmt().with_env_filter("pyrorust=info").init();
```
