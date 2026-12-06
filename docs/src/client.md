# The client

A [`Client`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/struct.Client.html) is one logged-in
account. It is cheap to clone, and clones share everything: handlers get a clone with each
update.

## Configuration

[`ClientConfig::new`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/struct.ClientConfig.html) takes
the session name, the api_id and the api_hash; the other fields have defaults and can be set
before `Client::new`:

| Field | Default | Use |
|---|---|---|
| `bot_token` | none | Log in as this bot |
| `session_string` | none | Start from a [session string](authorization.md#session-strings) |
| `in_memory` | `false` | Don't write a session file |
| `workdir` | current directory | Where `<name>.session` is kept |
| `parse_mode` | Markdown and HTML | How texts are [formatted](messages.md#formatting) |
| `sleep_threshold` | 10 | Flood waits up to this many seconds are [waited out](errors.md#flood-waits) |
| `no_updates` | `false` | Don't receive updates at all |
| `skip_updates` | `true` | Don't handle the updates missed while offline |
| `workers` | min(32, CPUs + 4) | Updates handled at the same time |
| `proxy` | none | Connect through a SOCKS4, SOCKS5 or HTTP proxy |
| `ipv6`, `test_mode` | `false` | Connect over IPv6; use Telegram's test servers |

## Starting and stopping

```rust
{{#include ../../crates/pyrorust/tests/guide/client.rs:lifecycle}}
```

`start` returns the logged-in user. `run` does all three steps:

```rust
{{#include ../../crates/pyrorust/tests/guide/client.rs:run}}
```

A started client keeps running until `stop`, even when the program drops it: its connections
and handlers hold their own clones. Always end it with `stop` (or use `run`), so that the
session is saved and the connections are closed.

To run several clients at once, for example a bot and a user account, start them together with
`compose`; it stops them all on the stop signal:

```rust
{{#include ../../crates/pyrorust/tests/guide/client.rs:compose}}
```

## Chats and users

Methods take the chat or user as anything that converts into a
[`PeerRef`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/enum.PeerRef.html):

- an id (`i64`), in the Bot API's form: users are positive, groups negative, and channels and
  supergroups `-100…`;
- a username, with or without `@`;
- the phone number of a contact the client has seen (`+…`);
- `"me"` or `"self"` for the account itself (Saved Messages).

A client remembers the users and chats it has seen, in its session. An id it has never seen
usually fails with `PeerNotFound` until it comes in an update or an answer; a username is resolved
with a request the first time.

## The raw API

Every function of the Telegram API is available through `invoke`, with the types of the
[`pyrorust-tl`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_tl/) crate (add it to your `Cargo.toml`, with the same
version as `pyrorust`):

```rust
{{#include ../../crates/pyrorust/tests/guide/client.rs:raw}}
```

The [API documentation](https://core.telegram.org/methods) describes each function. Flood waits
are handled as for the other methods, and the users and chats of the answer are remembered.
