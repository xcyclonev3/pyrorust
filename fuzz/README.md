# pyrorust fuzz targets

[cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) targets for everything
pyrorust reads from the network or from its user. They need a nightly
toolchain; the crate is not part of the repository's workspace.

| Target | Input | Property |
|---|---|---|
| `tl_any` | any TL object, message containers, rpc results, gzip | refused, or read and written stably |
| `transport` | bytes in pieces through the 5 transports | packets within `MAX_PACKET_SIZE` or errors; framed packets read back |
| `mtproto_packet` | encrypted packets, bodies and paddings | forged packets refused; bodies read back |
| `message` | a raw `Message` | parsed and written as HTML and Markdown |
| `text_parser` | HTML and Markdown text | parsed, written back and parsed again |
| `file_id` | file ids and file unique ids | refused, or read and written stably |
| `session_string` | session strings | refused, or read and exported stably |

```sh
rustup toolchain install nightly
cargo install cargo-fuzz
cd fuzz
cargo +nightly fuzz run -O tl_any -- -max_total_time=300
```

A crash leaves its input in `artifacts/<target>/`; replay it with
`cargo +nightly fuzz run -O <target> artifacts/<target>/<file>`. The stable
test suites `crates/pyrorust-tl/tests/malformed.rs` and
`crates/pyrorust/tests/malformed.rs` run the same properties on damaged
golden vectors in every `cargo test`.
