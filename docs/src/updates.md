# Updates and handlers

Everything that happens on Telegram reaches the client as an update: a new message, an edit, a
button press, a member who joins. Handlers decide what to do with them.

## Handlers

A handler is an async function that takes the client and the update, with an optional
[filter](filters.md) that picks the updates it wants. Add it with `add_handler` and a group
number:

```rust
{{#include ../../crates/pyrorust/tests/guide/updates.rs:handlers}}
```

Errors of the client's methods convert into `HandlerError` with `?`; any other error goes
through `HandlerError::other`.

## Groups and propagation

Handlers are kept in groups, and each update goes through the groups in ascending order:

- in a group, the **first** handler whose filter matches handles the update, and the update moves
  on to the next group;
- returning `Err(HandlerError::ContinuePropagation)` lets the next handler of the **same** group
  try too;
- returning `Err(HandlerError::StopPropagation)` skips every later group.

So two handlers that should both see a message go in different groups, or the first one continues
the propagation, as `log` does above. Group `-1` runs before the default group `0`, which is
handy for logging and access checks.

Handlers run concurrently: up to
[`ClientConfig::workers`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/struct.ClientConfig.html#structfield.workers)
updates are handled at the same time.

## Button presses

Inline buttons send a callback query when pressed; answer it to stop the button's spinner:

```rust
{{#include ../../crates/pyrorust/tests/guide/updates.rs:callback}}
```

## Other updates

There is one constructor per kind of update; some of them:

| Constructor | Update |
|---|---|
| `Handler::message` | New messages |
| `Handler::edited_message` | Edited messages |
| `Handler::deleted_messages` | Deleted messages (their ids, and the channel for channels) |
| `Handler::callback_query` | Button presses |
| `Handler::inline_query`, `Handler::chosen_inline_result` | Inline mode |
| `Handler::chat_member_updated` | Members joining, leaving, promoted or banned |
| `Handler::chat_join_request` | Requests to join |
| `Handler::user_status` | Users going online and offline |
| `Handler::poll` | Poll results |
| `Handler::message_reaction_updated` | Reactions |
| `Handler::pre_checkout_query`, `Handler::shipping_query` | Payments |
| `Handler::story` | Stories |
| `Handler::bot_business_message` | Business messages |
| `Handler::raw_update` | Every update, unparsed |

The [`Handler` documentation](https://xcyclonev3.github.io/pyrorust/api/pyrorust/enum.Handler.html) lists
them all. Closures work as handlers too:

```rust
{{#include ../../crates/pyrorust/tests/guide/updates.rs:others}}
```

A raw update handler gets the update as the [raw API](client.md#the-raw-api) has it, with the users
and chats that came with it: everything the typed handlers don't cover is there.

## Errors and disconnects

A handler that fails is logged with [`tracing`](https://docs.rs/tracing). Error handlers see the
failure first, and return `true` when they handled it. A disconnect handler runs when the
connection is lost or closed:

```rust
{{#include ../../crates/pyrorust/tests/guide/updates.rs:error}}
```

Both belong to no group: the group given to `add_handler` is ignored.

## Removing handlers

`add_handler` gives back the handler and its group, for `remove_handler`:

```rust
{{#include ../../crates/pyrorust/tests/guide/updates.rs:remove}}
```

## Missed updates

By default a client that starts ignores the updates that came while it was offline. Set
`skip_updates = false` in the configuration to have them handled when it starts, and
`no_updates = true` for a client that only sends requests and never handles updates.
