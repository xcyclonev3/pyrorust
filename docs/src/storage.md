# Sessions and storage

A session is what a client keeps between runs: the data center it talks to, its authorization
key, the account, and the users and chats it has seen. With a session, `start` doesn't log in
again.

## Session files

By default the session is kept in `<workdir>/<name>.session`, an SQLite file next to the
program (the current directory):

```rust
{{#include ../../crates/pyrorust/tests/guide/storage.rs:file}}
```

The file has the same layout as Pyrogram's and pyrofork's: a `.session` file made by either
works here, and the other way around. The same session must not be used by two programs at the
same time: Telegram would end it. `log_out` ends the session and deletes the file.

## In memory

An in-memory session lasts as long as the client: every run logs in again, unless it starts from a
session string.

```rust
{{#include ../../crates/pyrorust/tests/guide/storage.rs:memory}}
```

## Session strings

A session string holds the session in one line of text: see
[Authorization](authorization.md#session-strings). A client started from a session string keeps
its session in memory, and the strings are the same as pyrofork's.

## The storage crate

The storage is in its own crate, [`pyrorust-storage`](https://docs.rs/pyrorust-storage), for
programs that read or write `.session` files and session strings without a client.
