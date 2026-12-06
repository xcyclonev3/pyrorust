// ANCHOR: all
use pyrorust::sync::block_on;
use pyrorust::{Client, ClientConfig, ClientError, SendOptions};

fn main() -> Result<(), ClientError> {
    let client = Client::new(ClientConfig::new(
        "my_account",
        12345,
        "0123456789abcdef0123456789abcdef",
    ));
    block_on(client.start())??;
    block_on(client.send_message("me", "Hi from synchronous code", SendOptions::default()))??;
    block_on(client.stop())?;
    Ok(())
}
// ANCHOR_END: all
