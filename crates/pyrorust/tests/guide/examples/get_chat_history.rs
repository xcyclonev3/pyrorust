// ANCHOR: all
use pyrorust::{Client, ClientConfig, ClientError, ConsoleLogin, GetChatHistoryOptions};

#[tokio::main]
async fn main() -> Result<(), ClientError> {
    let client = Client::new(ClientConfig::new(
        "my_account",
        12345,
        "0123456789abcdef0123456789abcdef",
    ));
    client.start_with_login(&ConsoleLogin).await?;

    // The 50 latest messages of Saved Messages, newest first.
    let options = GetChatHistoryOptions {
        limit: 50,
        ..Default::default()
    };
    for message in client.get_chat_history("me", options).await? {
        let text = message.text.as_deref().unwrap_or("(no text)");
        println!("{}: {text}", message.id);
    }

    client.stop().await;
    Ok(())
}
// ANCHOR_END: all
