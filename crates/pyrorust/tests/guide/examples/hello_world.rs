// ANCHOR: all
use pyrorust::{Client, ClientConfig, ClientError, ConsoleLogin, SendOptions};

#[tokio::main]
async fn main() -> Result<(), ClientError> {
    let client = Client::new(ClientConfig::new(
        "my_account",
        12345,
        "0123456789abcdef0123456789abcdef",
    ));
    // The first run asks for the phone number and the code on the terminal; later runs reuse
    // my_account.session.
    client.start_with_login(&ConsoleLogin).await?;

    client
        .send_message("me", "Greetings from **pyrorust**!", SendOptions::default())
        .await?;

    client.stop().await;
    Ok(())
}
// ANCHOR_END: all
