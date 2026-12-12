# Migrating from pyrofork

pyrorust follows pyrofork's API: the same methods, types and fields, with Rust names for the same
things. Code moves over mostly line by line; this page lists what differs.

## A bot, both ways

```python
from pyrogram import Client, filters

app = Client("my_bot", api_id=12345, api_hash="0123...", bot_token="123456:ABC...")

@app.on_message(filters.private & filters.text)
async def echo(client, message):
    await message.reply_text(message.text)

app.run()
```

```rust,ignore
use pyrorust::{filters, Client, ClientConfig, Handler, HandlerError, SendOptions};
use pyrorust::types::Message;

async fn echo(client: Client, message: Message) -> Result<(), HandlerError> {
    let text = message.text.clone().unwrap_or_default();
    message.reply_text(&client, &text, false, SendOptions::default()).await?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), pyrorust::ClientError> {
    let mut config = ClientConfig::new("my_bot", 12345, "0123...");
    config.bot_token = Some("123456:ABC...".into());
    let client = Client::new(config);
    client.add_handler(Handler::message(echo, Some(filters::private() & filters::text())), 0);
    client.run().await?;
    Ok(())
}
```

## What changes

| pyrofork | pyrorust |
|---|---|
| `Client("name", api_id=…, bot_token=…)` | `ClientConfig::new("name", api_id, api_hash)`, then set fields |
| `app.start()` asking on the terminal | `client.start_with_login(&ConsoleLogin)` |
| `@app.on_message(filter, group=1)` | `client.add_handler(Handler::message(f, Some(filter)), 1)` |
| keyword arguments | an options struct: `SendOptions { field, ..Default::default() }` |
| `filters.text` | `filters::text()` |
| `filters.create(func)` | `Filter::new(func)`, or `Filter::with_client(func)` for a function that reads the client |
| `message.matches` | `filters::find_matches(&filters::compile_regex(pattern)?, text)` |
| `message.command` | `filters::command_of(&client, &message, &commands, &options)` |
| `message.caption_entities` | `message.entities`: the entities of the text, or of the caption |
| `Client(max_concurrent_transmissions=…)` | `ClientConfig::max_concurrent_transmissions` (1, as in pyrofork) |
| `raise ContinuePropagation` | `return Err(HandlerError::ContinuePropagation)` |
| `except FloodWait as e:` | `pyrorust::rpc_error(&error)` and `RpcErrorKind::FloodWait` |
| `ErrorHandler(callback, exceptions)` | `Handler::error`: look at the error's type (`downcast_ref`) and return `false` for the others |
| `app.remove_error_handler(…)` | `client.remove_handler(&handler, 0)` with the handler `add_handler` gave back |
| `app.stop_transmission()` in a progress callback | return `false` from the progress callback |
| `await app.run_sync(func)` | `tokio::task::spawn_blocking(func).await` |
| `app.invoke(raw.functions…)` | `client.invoke(&functions::…)` with `pyrorust-tl` |
| `async for message in app.get_chat_history(…)` | `get_chat_history` returns a `Vec` |
| `Client.start()` from sync code | `pyrorust::sync::block_on(client.start())` |
| a missing value is `None` | it is an `Option` |

The names are pyrofork's in snake case: `send_message`, `get_chat_member`, `message.reply_text`,
`message.from_user`, `chat.id`. Methods that take a chat take an id, a username or `"me"`, as in
pyrofork.

## What stays the same

- **Session files and strings.** A `.session` file or session string of pyrofork (or Pyrogram)
  works with pyrorust, and the other way around: there's no need to log in again.
- **File ids.** `file_id` and `file_unique_id` are the same, and can be sent between both.
- **Download paths.** `download_media` picks the same file names and the same `downloads/`
  directory, except that relative paths are relative to the current directory, where pyrofork
  uses the directory of the main script.
- **Formatting.** The Markdown and HTML of texts are parsed the same way.
- **Filters and handler groups** behave the same, including propagation, apart from the
  differences below.
- **Pyromod.** `listen`, `ask` and `stop_listening` are built in.

## What behaves differently

- **Expandable quotes.** Turned back into HTML (`unparse`), a quote is written
  `<blockquote expandable>` only when it is collapsed. pyrofork writes every quote that way.
- **Failing filters.** A filter that panics counts as a failed handler: error handlers get a
  `HandlerPanic`, and the update goes on to the next group. In pyrofork a filter that raises is
  logged, and the next handler of the same group is tried.
- **Error handlers** return whether they handled the error. They can't stop the propagation, which
  a pyrofork error handler does by raising `StopPropagation`.
- **Regular expressions** are Python's, on [fancy-regex](https://docs.rs/fancy-regex): the
  syntax and meaning of `re` (`$`, `\s`, `\w`, `\b`, case-insensitive `İ`, lookarounds,
  backreferences), with three differences: `\N{...}` is refused, the Unicode tables are newer
  (Unicode 16, where Python 3.12 has 15), and in `find_matches` an empty match right after an empty
  match goes to the next character, where Python first tries a longer match at the same place
  (patterns such as `a*?|b`).
- **Updating a user's color.** `update_color` with a user other than `"me"` is refused before
  anything is sent; pyrofork sends a request that Telegram refuses.

## What isn't there

- `MongoStorage`: sessions are kept in SQLite files, in memory, or in session strings.
- The synchronous API: everything is async; use [`pyrorust::sync`](sync.md) from synchronous
  code.
- Plugins (`plugins=dict(root=…)`): add handlers in code instead; a module can export a function
  that adds its own.
