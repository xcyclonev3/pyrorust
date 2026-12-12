// ANCHOR: all
use pyrorust::filters;
use pyrorust::types::Message;
use pyrorust::{Client, ClientConfig, Handler, HandlerError, SendOptions};

/// The chat to greet in: its id or its username.
const CHAT: &str = "my_group";

async fn welcome(client: Client, message: Message) -> Result<(), HandlerError> {
    let Some(members) = &message.new_chat_members else {
        return Ok(());
    };
    let names: Vec<String> = members
        .iter()
        .map(|user| format!("[{}](tg://user?id={})", user.full_name(), user.id))
        .collect();
    let text = format!("Welcome to the group, {}!", names.join(", "));
    message
        .reply_text(&client, &text, true, SendOptions::default())
        .await?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), pyrorust::ClientError> {
    let mut config = ClientConfig::new("my_bot", 12345, "0123456789abcdef0123456789abcdef");
    config.bot_token = Some("123456:ABC-DEF1234ghIkl-zyx57W2v1u123ew11".into());
    let client = Client::new(config);

    let filter = filters::chat([CHAT]) & filters::new_chat_members();
    client.add_handler(Handler::message(welcome, Some(filter)), 0);

    client.run().await?;
    Ok(())
}
// ANCHOR_END: all
