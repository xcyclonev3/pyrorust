//! A bot that saves every photo, video, document or other file sent to it
//! in private under `downloads/`, with the names pyrofork gives them, and
//! says where.
//!
//! ```sh
//! API_ID=12345 API_HASH=0123... BOT_TOKEN=123:ABC cargo run --example download_media
//! ```

use pyrorust::filters;
use pyrorust::methods::files::DownloadOptions;
use pyrorust::types::Message;
use pyrorust::{Client, ClientConfig, Handler, SendOptions};

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| {
        eprintln!("set {name} (see the example's documentation)");
        std::process::exit(2)
    })
}

async fn save(client: Client, message: Message) -> Result<(), pyrorust::HandlerError> {
    let path = client
        .download_media(&message, "downloads/", DownloadOptions::default())
        .await?;
    message
        .reply_text(
            &client,
            &format!("saved as {}", path.display()),
            true,
            SendOptions::default(),
        )
        .await?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), pyrorust::ClientError> {
    let api_id = env("API_ID").parse().unwrap_or_else(|_| {
        eprintln!("API_ID is a number");
        std::process::exit(2)
    });
    let mut config = ClientConfig::new("download_bot", api_id, env("API_HASH"));
    config.bot_token = Some(env("BOT_TOKEN"));
    let client = Client::new(config);
    client.add_handler(
        Handler::message(save, Some(filters::private() & filters::media())),
        0,
    );
    client.start().await?;
    pyrorust::idle().await;
    client.stop().await;
    Ok(())
}
