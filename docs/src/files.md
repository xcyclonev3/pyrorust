# Files

## Downloading

`download_media` takes a message, a piece of media (a `Photo`, a `Document`, ...) or a file id,
and where to save it:

```rust
{{#include ../../crates/pyrorust/tests/guide/files.rs:download}}
```

The path is chosen as pyrofork chooses it:

- a path ending in `/` is a directory: the file goes there under its own name;
- a name without a directory goes to `downloads/`;
- a file without a name of its own gets one made of its type, the date and an extension, such as
  `photo_2026-12-06_10-30-00_123.jpg`.

Relative paths are relative to the current directory. The file is written to `<path>.temp` first
and renamed once complete, so a failed or stopped download leaves nothing behind. Missing
directories are created.

## Streaming

`stream_media` gives the file in chunks as they arrive, without saving it, for example to send
it on elsewhere. Its two numbers are how many chunks of 1 MiB to give (`0`: all) and the chunk to
start from (a negative one counts from the end):

```rust
{{#include ../../crates/pyrorust/tests/guide/files.rs:stream}}
```

## File ids

Each file has a `file_id`, to send it again, and a `file_unique_id`, the same for everyone and
over time, to recognize it. Both are the Bot API's: ids from the Bot API, Pyrogram or pyrofork
work here, and the other way around. The
[`file_id`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/file_id/index.html) module decodes them:

```rust
{{#include ../../crates/pyrorust/tests/guide/files.rs:file_id}}
```

A file id stays valid for the account that received it; another account, or a bot and a user,
can't use it.
