# The raw API

The high-level methods cover what most programs need. Everything else Telegram offers is a
function of its [API](https://core.telegram.org/methods), and every function of the current layer
can be called directly with `Client::invoke`, with the types of the
[`pyrorust-tl`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_tl/) crate. Add it to
`Cargo.toml` as in [Installation](installation.md).

## Calling a function

```rust
{{#include ../../crates/pyrorust/tests/guide/raw_api.rs:invoke}}
```

`functions::help::GetConfig` is `help.getConfig` of the API documentation: the namespace is a
module, the name is in camel case. Its answer is an enum of the possible constructors, here only
`Config`.

Raw calls get the same care as the methods: flood waits up to `sleep_threshold` are waited out,
the connection is retried, and the users and chats of the answer are remembered for later
`resolve_peer` calls.

## Peers

Raw functions take input peers, with an access hash. `resolve_peer` gives one for anything the
methods accept, an id, a username or `"me"`:

```rust
{{#include ../../crates/pyrorust/tests/guide/raw_api.rs:peer}}
```

## Raw updates

Updates come raw to `Handler::raw_update`, before they are parsed into the typed handlers; see
the [raw updates example](examples/raw-updates.md).

## Layers

Telegram's API changes in *layers*. pyrorust is built for one layer, the one of its
`pyrorust-tl` crate (`pyrorust_tl::LAYER`), and moves to newer layers with new commits; the
[changelog](changelog.md) says when. The
[API reference of `pyrorust-tl`](https://xcyclonev3.github.io/pyrorust/api/pyrorust_tl/) shows
every type and function of the layer.
