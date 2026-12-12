# Conversations

Sometimes a handler needs the user's next message: a name, a choice, a confirmation. Instead of a
state machine across handlers, the client can wait for it where it is, as
[pyromod](https://github.com/usernein/pyromod) does for Pyrogram.

## Asking

`ask` sends a question and waits for the answer; `listen` only waits. Both take a filter the
answer must pass, and options with a timeout and what to listen to (chats, users, messages):

```rust
{{#include ../../crates/pyrorust/tests/guide/pyromod.rs:ask}}
```

The handler that asks keeps running while it waits. The answer comes through the message
handlers: the first one that sees it gives it to the listener instead of handling it, whatever its
filter. So a client that listens for messages needs at least one message handler, and the same
goes for button presses and callback query handlers: `ask::<CallbackQuery>` waits for a press
instead of a message.

## Shortcuts

`Message::ask`, `Chat::ask` and `User::ask` ask in the message's chat, in the chat, or in the
chat with the user:

```rust
{{#include ../../crates/pyrorust/tests/guide/pyromod.rs:conversation}}
```

## Timeouts and stops

After its timeout a listener ends with `ClientError::ListenerTimeout`, and `stop_listening`
ends waiting listeners with `ClientError::ListenerStopped`.
[`PyromodConfig`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/methods/pyromod/struct.PyromodConfig.html), set with
`Client::set_pyromod_config`, changes this: handlers to call on timeouts and stops, or
`throw_exceptions = false` for `Ok(None)` instead of an error.
