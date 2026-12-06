# Running many accounts

One program can run thousands of accounts: each is a `Client`, and they all share the program's
tokio runtime. This chapter is about what that costs and the settings that keep it lean.

## What a client costs

Measured with `tests/scale.rs` (1000 and 10000 clients connected and idle, two update workers
each, on a laptop; the fake server runs in the same process, so its side of each connection is
counted too):

| | Per client |
|---|---|
| Memory | about 250 KiB (2.5 GiB for 10000 clients) |
| File descriptors | 4: the connection, the session file and its `-wal` and `-shm` files |
| Tasks | 9 with two workers (with the fake server's): one per worker, the others fixed |
| CPU when idle | 10000 clients together use about 12% of a core, mostly pings |

Starting 10000 clients, 100 at a time, took 12 seconds against the fake server, and stopping them
under 2 seconds. Telegram is slower, and limits how fast one IP may connect, so start them in
batches (below); started all at once, connections overflow the queue of the listening side and
back off, and it takes longer.

The memory grows with what an account does: mostly its message cache, about 2.6 KiB per
message of text (more with media and long texts), up to `max_message_cache_size` messages:
10000 by default, so about 26 MiB for a busy account. For thousands of accounts, lower it (see
Settings).

Updates are fast to handle: with handlers that do nothing, 10000 clients handled 138000 updates
a second together, and 1000 clients 170000. Rounds of updates leave the memory flat apart from
the message cache: what a burst needed is reused by the next one.

To measure on your own machine:

```sh
ulimit -n 61440   # 10000 clients need 50000 files with the fake server's side
PYRORUST_SCALE_CLIENTS=10000 PYRORUST_SCALE_WORKERS=2 PYRORUST_SCALE_STARTS=100 \
PYRORUST_SCALE_UPDATES=20 PYRORUST_SCALE_ROUNDS=3 PYRORUST_SCALE_CACHE=100 \
    cargo test --release -p pyrorust --test scale -- --ignored --nocapture
```

`PYRORUST_SCALE_UPDATES` new messages are pushed to every client in each of
`PYRORUST_SCALE_ROUNDS` rounds; all of a round is queued at once, so keep the product of
clients and updates within your memory.

## Settings

The defaults suit one bot; for many accounts, lower what each one keeps:

```rust
{{#include ../../crates/pyrorust/tests/guide/scale.rs:config}}
```

- **`workers`**: how many updates of the account are handled at the same time; the default,
  min(32, CPUs + 4), is a lot when there are thousands of accounts. An idle worker costs little,
  but each one is a task.
- **`max_message_cache_size`**: the messages kept to fill in replies and edits without a
  request; 10000 by default (about 26 MiB per busy account). A few hundred is enough for most
  accounts.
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
