# Bot keyboards

Sends a reply keyboard and an inline keyboard. Only bots can send keyboards; the user must have
started the bot (pressed **Start**) before it can write to them.

```rust
{{#include ../../../crates/pyrorust/tests/guide/examples/bot_keyboards.rs:all}}
```

- `kb` makes a **reply keyboard**: rows of buttons shown in place of the user's keyboard. A press
  sends the button's text as a normal message, for a message handler to see.
  [`ReplyKeyboardMarkup`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/types/struct.ReplyKeyboardMarkup.html)
  sets whether it shrinks to fit, hides after one press, or stays.
- `ikb` makes an **inline keyboard**, attached to the message. Each button is a text, a value
  and its
  [`ButtonType`](https://xcyclonev3.github.io/pyrorust/api/pyrorust/helpers/enum.ButtonType.html):
  callback data (see [Callback queries](callback-queries.md)), a URL, an inline query to start, and
  more.

To take a reply keyboard away, send a message with `ReplyMarkup::ReplyKeyboardRemove`.
