// ANCHOR: all
use pyrorust::filters;
use pyrorust::types::Message;
use pyrorust::{Client, ClientConfig, Handler, HandlerError, SendOptions};

/// Replies to every text with the same text.
async fn echo(client: Client, message: Message) -> Result<(), HandlerError> {
    if let Some(text) = &message.text {
        message
            .reply_text(&client, text, true, SendOptions::default())
            .await?;
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), pyrorust::ClientError> {
    let mut config = ClientConfig::new("my_bot", 12345, "0123456789abcdef0123456789abcdef");
    config.bot_token = Some("123456:ABC-DEF1234ghIkl-zyx57W2v1u123ew11".into());
    let client = Client::new(config);

    client.add_handler(
        Handler::message(echo, Some(filters::private() & filters::text())),
        0,
    );

    client.start().await?;
    pyrorust::idle().await;
    client.stop().await;
    Ok(())
}
// ANCHOR_END: all
