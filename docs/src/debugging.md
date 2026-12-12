# Debugging

## Logs

pyrorust logs with [`tracing`](https://docs.rs/tracing): connections and reconnections, flood
waits, failed handlers, queued updates. Nothing is printed until the program installs a
subscriber, for example [`tracing-subscriber`](https://docs.rs/tracing-subscriber) with its
`env-filter` feature:

```toml
[dependencies]
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
```

```rust,ignore
tracing_subscriber::fmt()
    .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
    .init();
```

Then `RUST_LOG` picks what to see:

```sh
RUST_LOG=pyrorust=info cargo run                          # starts, stops, flood waits
RUST_LOG=pyrorust=debug,pyrorust_session=debug cargo run   # more detail, connections included
```

## Looking at values

Every type implements `Debug`, and `{:#?}` prints it with one field per line. To see what an
update or a method gives, print it:

```rust,ignore
async fn show(_client: Client, message: Message) -> Result<(), HandlerError> {
    println!("{message:#?}");
    Ok(())
}
```

The api_hash, the bot token, the session string and the proxy password are redacted in the
`Debug` output of a configuration, so it can be printed or logged.

## Errors

A failed method gives a [`ClientError`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/enum.ClientError.html)
whose `Display` names the Telegram error, the request that failed and what the error means, such
as `Telegram says: [400 PEER_ID_INVALID] (caused by "messages.SendMessage")` followed by
Telegram's description. The
[FAQ](faq/index.md) explains the common ones; [Errors and flood waits](errors.md) shows how to
match them in code.

A handler that returns an error doesn't stop the client: the error is logged, and the error
handlers see it first (see [Updates and handlers](updates.md#errors-and-disconnects)). A
handler that panics is caught the same way.

## Raw updates

When a handler never runs, a [raw update handler](examples/raw-updates.md) in group `-1` shows
whether the update reaches the client at all, and what it looks like.
