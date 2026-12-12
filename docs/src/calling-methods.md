# Calling methods

Once a client is started, every method is an `async fn` on
[`Client`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/struct.Client.html) that returns
`Result<_, ClientError>`. A whole program:

```rust
{{#include ../../crates/pyrorust/tests/guide/calling.rs:all}}
```

The methods have pyrofork's names: `send_message`, `get_chat`, `get_chat_members`,
`download_media`, and hundreds of others. The
[API reference](https://xcyclonev3.github.io/pyrorust/api/pyrorust/struct.Client.html) lists them
all.

## Chats and users

A method that takes a chat or a user takes anything that converts into a
[`PeerRef`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/enum.PeerRef.html): an id
(`i64`), a username with or without `@`, a phone number of a contact, or `"me"` for the account
itself. See [The client](client.md#chats-and-users) for which ids work when.

## Options

Where pyrofork has keyword arguments, pyrorust has an options struct with a `Default`: set the
fields you need and leave the rest to `..Default::default()`.

```rust
{{#include ../../crates/pyrorust/tests/guide/calling.rs:options}}
```

## Methods of the types

A `Message`, a `Chat`, a `User` or a `CallbackQuery` has methods that act on itself, as
pyrofork's bound methods do. They take the client as their first argument:

```rust
{{#include ../../crates/pyrorust/tests/guide/calling.rs:bound}}
```

## Several calls at once

Methods take `&self`, and a `Client` is cheap to clone, so calls can run concurrently with
`tokio::join!`, `try_join!` or `tokio::spawn`:

```rust
{{#include ../../crates/pyrorust/tests/guide/calling.rs:several}}
```

Telegram limits how fast an account may make requests; see
[Errors and flood waits](errors.md#flood-waits) before sending many at once.
