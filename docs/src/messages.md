# Messages and media

## Sending text

`send_message` takes the chat, the text and
[`SendOptions`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/struct.SendOptions.html). Like every
options struct, it has a default: set the fields you need and fill the rest with
`..Default::default()`.

```rust
{{#include ../../crates/pyrorust/tests/guide/messages.rs:text}}
```

Texts are parsed as Markdown and HTML together by default: `**bold**`, `<i>italic</i>`, links,
mentions, code blocks and quotes. [Text formatting](text-formatting.md) lists the syntax and how
to choose the parser.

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
[`InputFile`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/methods/media/enum.InputFile.html):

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
