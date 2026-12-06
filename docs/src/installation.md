# Installation

pyrorust needs Rust 1.89 or newer and runs on tokio. Add both to your `Cargo.toml`:

```toml
[dependencies]
pyrorust = "0.1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

Two optional crates are useful later:

```toml
pyrorust-tl = "0.1"      # raw API types and functions, for Client::invoke
pyrorust-errors = "0.1"  # RpcErrorKind, to match Telegram's errors by kind
```

Their versions must match the version of `pyrorust`.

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
