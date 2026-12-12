# Text formatting

Texts of messages and captions can be bold, italic, underlined, struck, hidden as spoilers,
monospaced, quoted, and can hold links, mentions and custom emoji. Telegram stores this as
*entities*: ranges of the text with a style. pyrorust makes them from Markdown and HTML, as
pyrofork does.

## Styles

By default Markdown and HTML both work, in the same text:

```rust
{{#include ../../crates/pyrorust/tests/guide/formatting.rs:default}}
```

| Markdown | HTML | Result |
|---|---|---|
| `**bold**` | `<b>bold</b>`, `<strong>` | **bold** |
| `__italic__` | `<i>italic</i>`, `<em>` | *italic* |
| `--underline--` | `<u>underline</u>` | underline |
| `~~strike~~` | `<s>strike</s>`, `<del>`, `<strike>` | ~~strike~~ |
| `\|\|spoiler\|\|` | `<spoiler>spoiler</spoiler>` | hidden until tapped |
| `` `code` `` | `<code>code</code>` | `code` |
| `[text](https://…)` | `<a href="https://…">text</a>` | a link |
| `[name](tg://user?id=…)` | `<a href="tg://user?id=…">name</a>` | a mention |
| `![👍](tg://emoji?id=…)` | `<emoji id="…">👍</emoji>` | a custom emoji |

## Code blocks and quotes

Three backticks start and end a code block, with an optional language; `>` at the start of a
line quotes it, and `**>` makes an expandable quote, collapsed until the reader taps it. In HTML
they are `<pre language="rust">`, `<blockquote>` and `<blockquote expandable>`.

```rust
{{#include ../../crates/pyrorust/tests/guide/formatting.rs:blocks}}
```

## Mentions

A link to `tg://user?id=…` mentions the user, who gets a notification, even without a username:

```rust
{{#include ../../crates/pyrorust/tests/guide/formatting.rs:mention}}
```

The mention works only for users the account can see: users it has talked to, or members of a
shared chat.

## Choosing the parser

The `parse_mode` option of a message picks the parser for that message:
[`ParseMode`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/parser/enum.ParseMode.html)
`Markdown` only, `Html` only, or `Disabled` to send the text exactly as typed. HTML only is the
safe choice for text that comes from users, where a `**` or `__` should stay as typed:

```rust
{{#include ../../crates/pyrorust/tests/guide/formatting.rs:html}}
```

`Client::set_parse_mode` changes the default of every later message, and
`ClientConfig::parse_mode` sets it before the start:

```rust
{{#include ../../crates/pyrorust/tests/guide/formatting.rs:client}}
```

The `entities` option gives the entities directly instead, with no parsing; `message.entities`
holds those of a received message.

## Reading formatted messages

`Message::text` holds the plain text. To get Markdown or HTML back, as pyrofork's
`message.text.markdown` and `.html` do, use
[`parser::unparse`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/parser/fn.unparse.html)
with the text and its entities.
