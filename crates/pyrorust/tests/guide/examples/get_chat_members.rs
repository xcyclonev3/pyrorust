// ANCHOR: all
use pyrorust::types::ChatMembersFilter;
use pyrorust::{Client, ClientConfig, ClientError, ConsoleLogin, GetChatMembersOptions};

/// The group or channel: its id or its username.
const CHAT: &str = "my_group";

#[tokio::main]
async fn main() -> Result<(), ClientError> {
    let client = Client::new(ClientConfig::new(
        "my_account",
        12345,
        "0123456789abcdef0123456789abcdef",
    ));
    client.start_with_login(&ConsoleLogin).await?;

    // Every member (Telegram shows at most about 10000 of a big group).
    for member in client
        .get_chat_members(CHAT, GetChatMembersOptions::default())
        .await?
    {
        if let Some(user) = &member.user {
            println!("{} ({:?})", user.full_name(), member.status);
        }
    }

    // Only the administrators.
    let options = GetChatMembersOptions {
        filter: ChatMembersFilter::Administrators,
        ..Default::default()
    };
    let admins = client.get_chat_members(CHAT, options).await?;
    println!("{} administrators", admins.len());

    client.stop().await;
    Ok(())
}
// ANCHOR_END: all
