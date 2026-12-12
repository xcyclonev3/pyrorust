use pyrorust::{Client, ClientConfig, ClientError, ConsoleLogin, SendOptions};

// ANCHOR: all
#[tokio::main]
async fn main() -> Result<(), ClientError> {
    let client = Client::new(ClientConfig::new(
        "my_account",
        12345,
        "0123456789abcdef0123456789abcdef",
    ));
    client.start_with_login(&ConsoleLogin).await?;

    let me = client.get_me().await?;
    println!("logged in as {} ({})", me.full_name(), me.id);

    client
        .send_message("me", "Hi from pyrorust!", SendOptions::default())
        .await?;

    client.stop().await;
    Ok(())
}
// ANCHOR_END: all

async fn options(client: &Client) -> Result<(), ClientError> {
    // ANCHOR: options
    let options = SendOptions {
        disable_notification: true,
        protect_content: true,
        ..Default::default()
    };
    let sent = client
        .send_message("someone", "No sound, no forwards.", options)
        .await?;
    // ANCHOR_END: options

    // ANCHOR: bound
    // The message knows its chat: these act on it directly.
    sent.edit_text(client, "Edited.", SendOptions::default())
        .await?;
    sent.pin(client, true, false).await?;
    // ANCHOR_END: bound

    // ANCHOR: several
    let (me, chat) = tokio::try_join!(client.get_me(), client.get_chat("telegram"))?;
    println!("{} sees {}", me.id, chat.id);
    // ANCHOR_END: several
    Ok(())
}
