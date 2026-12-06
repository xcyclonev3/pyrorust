# Installation

pyrorust needs Rust 1.100 or newer and runs on tokio. It is used from its Git repository: add it
and tokio to your `Cargo.toml`:

```toml
[dependencies]
pyrorust = { git = "https://github.com/xcyclonev3/pyrorust" }
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Two optional crates of the same repository are useful later:

```toml
# raw API types and functions, for Client::invoke
pyrorust-tl = { git = "https://github.com/xcyclonev3/pyrorust" }
# RpcErrorKind, to match Telegram's errors by kind
pyrorust-errors = { git = "https://github.com/xcyclonev3/pyrorust" }
```

`Cargo.lock` pins the commit, so builds don't change by themselves; `cargo update -p pyrorust`
moves to the latest commit of the main branch, and `rev = "<commit>"` pins one in `Cargo.toml`.
Read the [changelog](changelog.md) before updating.

SQLite is bundled, so there is nothing else to install.

## API id and hash

Every program that talks to Telegram identifies itself with an *api_id* and an *api_hash*:

1. Log in at <https://my.telegram.org> with your phone number.
2. Open **API development tools** and fill in the form (only the app title and short name are
   required).
3. Copy the `api_id` (a number) and the `api_hash` (a 32-character string).

Keep them out of version control, as you would a password: read them from the environment or a
configuration file.

A bot also needs its token, which [@BotFather](https://t.me/BotFather) gives when the bot is
created. Bots still need an api_id and an api_hash: they log in through MTProto as users do.
