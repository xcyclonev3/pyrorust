# Download media

A bot that saves every photo, video, document or other file sent to it in private under
`downloads/`, with the names pyrofork would give them, and answers with the path. This one is in the
repository's examples and reads its settings from the environment:

```sh
API_ID=12345 API_HASH=0123... BOT_TOKEN=123:ABC cargo run --example download_media
```

```rust
{{#include ../../../crates/pyrorust/examples/download_media.rs}}
```

See [Files](../files.md) for how paths are chosen, streaming without saving, and file ids.
