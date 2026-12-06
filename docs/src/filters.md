# Filters

A filter picks the updates a handler wants. The
[`filters`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/filters/index.html) module has one for each
property of a message: `text`, `photo`, `private`, `group`, `channel`, `reply`,
`forwarded`, `me`, `bot`, `mentioned`, `media_group`, `new_chat_members`, and many more.

## Combining filters

`&` (and), `|` (or) and `!` (not) combine filters into new ones:

```rust
{{#include ../../crates/pyrorust/tests/guide/filters.rs:combine}}
```

`filters::user` and `filters::chat` take ids, usernames (with or without `@`, any case), or
`"me"` for the account itself.

## Text patterns

`filters::regex` matches the text or caption of a message with a regular expression of
Python's `re`, as pyrofork's: the same syntax (lookarounds, backreferences, `(?P<name>...)`,
`\Z`, `{,n}`) and the same meaning of `$`, `\s`, `\w`, `\b` and case-insensitive matching. A
pattern Python refuses is refused.

```rust
{{#include ../../crates/pyrorust/tests/guide/filters.rs:regex}}
```

pyrofork's `message.matches` is `find_matches` in the handler: the matches of a pattern of
`compile_regex`, as Python's `finditer` gives them.

```rust
{{#include ../../crates/pyrorust/tests/guide/filters.rs:matches}}
```

## Commands

`filters::command` matches messages that start with a command: `/start`, `/help@my_bot args`,
as pyrofork's. `/cmd@username` takes the account's usernames, so that a command meant for
another bot in a group is left alone.
[`CommandOptions`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/filters/struct.CommandOptions.html)
sets the prefixes (`/` by default; none, or `""`, for commands without a prefix) and case
sensitivity. pyrofork's `message.command` is `command_of` in the handler: the command, in
lowercase unless the filter is case-sensitive, and its arguments; quoted arguments stay whole:

```rust
{{#include ../../crates/pyrorust/tests/guide/filters.rs:command}}
```

## Custom filters

Any function of the update is a filter:

```rust
{{#include ../../crates/pyrorust/tests/guide/filters.rs:custom}}
```

## Changing sets

A [`PeerSet`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/filters/struct.PeerSet.html) is a set of
users or chats that can change while the client runs; `filters::user_in` and
`filters::chat_in` check against it as it is when each update comes:

```rust
{{#include ../../crates/pyrorust/tests/guide/filters.rs:sets}}
```

## Other updates

Filters for other kinds of updates are in submodules:
[`filters::callback`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/filters/callback/index.html)
(`regex` and `data` on the button data, `user`, `chat`),
`filters::inline_query`, `filters::pre_checkout` and `filters::story`. `Filter::new` makes
a filter for any of them, and `Filter::with_client` one that also reads the client, as the
functions of pyrofork's `filters.create` do.
