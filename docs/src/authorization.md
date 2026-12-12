# Authorization

A client logs in once; the session it gets is saved (see [Sessions and storage](storage.md)), and
later starts reuse it without logging in again.

## Bots

Set the bot token in the configuration, then call `start`:

```rust
{{#include ../../crates/pyrorust/tests/guide/authorization.rs:bot}}
```

## User accounts

A user account logs in with its phone number, the code Telegram sends, and the two-step
verification password when the account has one. `start_with_login` asks for each, and only for
what it needs: nothing at all once the session is logged in. `ConsoleLogin` asks on the terminal,
as pyrofork does:

```rust
{{#include ../../crates/pyrorust/tests/guide/authorization.rs:user}}
```

A wrong code or password is printed and asked again.

### Asking elsewhere

The questions go through a
[`LoginInput`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/methods/auth/trait.LoginInput.html): an
object with one async method per question. Implement it to ask somewhere else, such as a web form
or a bot conversation. This one asks on the terminal, as `ConsoleLogin` does:

```rust
{{#include ../../crates/pyrorust/tests/guide/authorization.rs:console}}
```

A wrong code or password is reported to `LoginInput::rejected` and asked again; return an error
from `rejected` to stop instead.

When the answers are known in advance, for example on Telegram's
[test servers](https://core.telegram.org/api/auth#test-accounts), `StaticLogin` gives them:

```rust
{{#include ../../crates/pyrorust/tests/guide/authorization.rs:static}}
```

The steps are also available one by one, for programs that drive the login themselves:
`send_code`, `resend_code`, `sign_in`, `check_password`, `send_recovery_code` and
`recover_password`; `sign_in_qrcode` logs in by QR code, and `log_out` ends the session.

## Session strings

A session string holds the whole session (data center, auth key and account) in one line of
text. It moves a login to another machine, or into an environment variable:

```rust
{{#include ../../crates/pyrorust/tests/guide/authorization.rs:export}}
```

```rust
{{#include ../../crates/pyrorust/tests/guide/authorization.rs:import}}
```

A client started from a session string keeps its session in memory.

> [!WARNING]
> Keep session strings and `.session` files secret. They give full access to the account, without
> the password.

Session strings are the same as Pyrogram's and pyrofork's: a string exported by either works
here, and the other way around.
