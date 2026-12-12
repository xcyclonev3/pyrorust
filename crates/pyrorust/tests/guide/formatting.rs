use pyrorust::parser::ParseMode;
use pyrorust::{Client, ClientError, SendOptions};

async fn modes(client: &Client) -> Result<(), ClientError> {
    // ANCHOR: default
    // The default: Markdown and HTML together.
    client
        .send_message(
            "me",
            "**bold**, <i>italic</i>, `code` and [a link](https://telegram.org)",
            SendOptions::default(),
        )
        .await?;
    // ANCHOR_END: default

    // ANCHOR: html
    let html_only = SendOptions {
        parse_mode: Some(ParseMode::Html),
        ..Default::default()
    };
    client
        .send_message(
            "me",
            "<b>bold</b>, while **this** stays as typed",
            html_only,
        )
        .await?;
    // ANCHOR_END: html

    // ANCHOR: blocks
    let text = "\
```rust
fn main() {}
```
>A quote, and an expandable one:
**>Long text the reader opens with a tap.";
    client
        .send_message("me", text, SendOptions::default())
        .await?;
    // ANCHOR_END: blocks

    // ANCHOR: mention
    let user_id = 777000;
    client
        .send_message(
            "me",
            &format!("Hello, [friend](tg://user?id={user_id})!"),
            SendOptions::default(),
        )
        .await?;
    // ANCHOR_END: mention

    // ANCHOR: client
    client.set_parse_mode(ParseMode::Disabled);
    client
        .send_message("me", "**sent as typed**", SendOptions::default())
        .await?;
    // ANCHOR_END: client
    Ok(())
}
