# Running many accounts

One program can run thousands of accounts: each is a `Client`, and they all share the program's
tokio runtime. This chapter is about what that costs and the settings that keep it lean.

## What a client costs

Measured with `tests/scale.rs` (1000 clients connected and idle, on a laptop; the fake server
runs in the same process, so its side of each connection is counted too):

| | Per client |
|---|---|
| Memory | about 290 KiB |
| File descriptors | 4: the connection, the session file and its `-wal` and `-shm` files |
| Tasks | a few, plus one per update worker |
| CPU when idle | 1000 clients together use under 1% of a core |

Starting 1000 clients at once took 2 to 5 seconds against the fake server; Telegram is slower, and
limits how fast one IP may connect, so start them in batches (below).

The memory grows with what an account does: mostly its message cache (up to
`max_message_cache_size` messages, 10000 by default, a few KiB each) and the users and chats in
its session file.

To measure on your own machine:

```sh
ulimit -n 65536
PYRORUST_SCALE_CLIENTS=1000 PYRORUST_SCALE_WORKERS=2 \
    cargo test --release -p pyrorust --test scale -- --ignored --nocapture
```

## Settings

The defaults suit one bot; for many accounts, lower what each one keeps:

```rust
{{#include ../../crates/pyrorust/tests/guide/scale.rs:config}}
```

- **`workers`**: how many updates of the account are handled at the same time; the default,
  min(32, CPUs + 4), is a lot when there are thousands of accounts. An idle worker costs little,
  but each one is a task.
- **`max_message_cache_size`**: the messages kept to fill in replies and edits without a
  request; 10000 by default. A few hundred is enough for most accounts.
- **`no_updates = true`** for accounts that only send: they get no updates at all.
- **`skip_updates`** (true by default): an account doesn't handle what it missed while offline.
  Set it to false only where missed updates matter, as getting them takes requests.

## Starting and stopping

Start the accounts in batches, and let one account fail without stopping the others:

```rust
{{#include ../../crates/pyrorust/tests/guide/scale.rs:start}}
```

```rust
{{#include ../../crates/pyrorust/tests/guide/scale.rs:run}}
```

Stop every account before the program ends, so that their sessions are saved.

## The operating system

Each account keeps about four files open, and more while it downloads or uploads (one connection
per data center). Raise the limit of open files before starting thousands of accounts, for example
`ulimit -n 65536` in the shell or `LimitNOFILE=65536` in a systemd unit.

Session files use SQLite's write-ahead log: a commit doesn't wait for the disk, so thousands of
accounts saving every second don't hold the runtime. Keep the session files on a local disk; the
write-ahead log doesn't work on network file systems, where SQLite falls back to its slower journal.

## When things go wrong

- **A handler panics**: the panic is caught. Error handlers get it as a
  [`HandlerPanic`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/dispatcher/struct.HandlerPanic.html),
  and the account goes on handling updates.
- **The network drops**: each account reconnects on its own within a second, at a random moment,
  so that thousands of them don't all reconnect at the same instant. An account that can't
  reconnect tries again after 1 to 2 seconds, then 2 to 4, up to 8 to 16 seconds between tries,
  for as long as the client runs.
- **Handlers are slower than the updates**: the updates wait in the account's queue, which has no
  limit (as in pyrofork) and so grows in memory. A warning is logged when 1000 updates are queued,
  then 10000, and so on: raise `workers`, or make the handlers faster.
- **Flood waits**: each account waits out those shorter than its `sleep_threshold`; see
  [Errors and flood waits](errors.md).
- **The program crashes**: the session files are never corrupted; at most the last second of
  cached users and chats is lost.
