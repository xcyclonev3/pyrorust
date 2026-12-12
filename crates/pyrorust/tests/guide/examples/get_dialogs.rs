// ANCHOR: all
use pyrorust::{Client, ClientConfig, ClientError, ConsoleLogin};

#[tokio::main]
async fn main() -> Result<(), ClientError> {
    let client = Client::new(ClientConfig::new(
        "my_account",
        12345,
        "0123456789abcdef0123456789abcdef",
    ));
    client.start_with_login(&ConsoleLogin).await?;

    // 0: every dialog. Telegram gives them 100 at a time; the method asks for each page.
    for dialog in client.get_dialogs(0).await? {
        let chat = &dialog.chat;
        let name = chat
            .title
            .as_deref()
            .or(chat.first_name.as_deref())
            .unwrap_or_default();
        println!(
            "{name} ({}): {} unread",
            chat.id, dialog.unread_messages_count
        );
    }

    client.stop().await;
    Ok(())
}
// ANCHOR_END: all
