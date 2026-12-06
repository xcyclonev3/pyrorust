# Messages and media

## Sending text

`send_message` takes the chat, the text and
[`SendOptions`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/struct.SendOptions.html). Like every
options struct, it has a default: set the fields you need and fill the rest with
`..Default::default()`.

```rust
{{#include ../../crates/pyrorust/tests/guide/messages.rs:text}}
```

### Formatting

By default texts are parsed as Markdown and HTML together, as Telegram's apps do it:

| Markdown | HTML | Result |
|---|---|---|
| `**bold**` | `<b>bold</b>` | **bold** |
| `__italic__` | `<i>italic</i>` | *italic* |
| `--underline--` | `<u>underline</u>` | underline |
| `~~strike~~` | `<s>strike</s>` | ~~strike~~ |
| `\|\|spoiler\|\|` | `<spoiler>spoiler</spoiler>` | a spoiler |
| ```code``` | `<code>code</code>` | `code` |
| `[text](https://…)` | `<a href="https://…">text</a>` | a link |
| `![👍](tg://emoji?id=…)` | `<emoji id="…">👍</emoji>` | a custom emoji |

Code blocks use triple backticks (with an optional language), quotes `>` at the start of a line
or `<blockquote>`. The `parse_mode` option, or `Client::set_parse_mode` for every message,
picks `Markdown` only, `Html` only or `Disabled`; the `entities` option gives the formatting
directly instead.

## Replies, keyboards and edits

`Message` has shortcuts for the common answers: `reply_text`, `reply_photo`, `edit_text`,
`delete`, `forward`, `copy`, `pin`, `react`, `click`, and more.

Keyboards are made with the helpers `ikb` (inline buttons, under the message) and `kb` (reply
buttons, in place of the user's keyboard):

```rust
{{#include ../../crates/pyrorust/tests/guide/messages.rs:keyboard}}
```

```rust
{{#include ../../crates/pyrorust/tests/guide/messages.rs:edit}}
```

## Media

`send_photo`, `send_video`, `send_audio`, `send_document`, `send_voice`, `send_animation`,
`send_sticker`, `send_video_note` and `send_media_group` take an
[`InputFile`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/enum.InputFile.html):

- `InputFile::Path`: a file on disk, uploaded (in parallel parts for big files, up to 2 GB, or
  4 GB for premium accounts);
- `InputFile::Bytes`: bytes in memory, with a file name;
- `InputFile::Url`: a URL Telegram downloads itself;
- `InputFile::FileId`: a file already on Telegram, sent again without uploading.

```rust
{{#include ../../crates/pyrorust/tests/guide/messages.rs:media}}
```

`SendMediaOptions` has the caption, the options of `SendOptions`, and an upload progress
callback in `progress`.

## Reading chats

`get_messages` gets messages by id; `get_chat_history` the latest messages of a chat;
`search_messages` and `search_global` search them:

```rust
{{#include ../../crates/pyrorust/tests/guide/messages.rs:history}}
```

Bots can't read chat histories: Telegram only lets them see the messages they receive.
