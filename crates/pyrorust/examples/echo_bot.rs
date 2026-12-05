//! A bot that answers /start and repeats every other text sent to it in
//! private.
//!
//! ```sh
//! API_ID=12345 API_HASH=0123... BOT_TOKEN=123:ABC cargo run --example echo_bot
//! ```
//!
//! The session is kept in `echo_bot.session`; Ctrl+C stops the bot.

use pyrorust::filters::{self, CommandOptions};
use pyrorust::types::Message;
use pyrorust::{Client, ClientConfig, Handler, SendOptions};

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| {
        eprintln!("set {name} (see the example's documentation)");
        std::process::exit(2)
    })
}

async fn start(client: Client, message: Message) -> Result<(), pyrorust::HandlerError> {
    message
        .reply_text(
            &client,
            "Hi! Send me a text.",
            false,
            SendOptions::default(),
        )
        .await?;
    Ok(())
}

async fn echo(client: Client, message: Message) -> Result<(), pyrorust::HandlerError> {
    if let Some(text) = &message.text {
        message
            .reply_text(&client, text, true, SendOptions::default())
            .await?;
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), pyrorust::ClientError> {
    let api_id = env("API_ID").parse().unwrap_or_else(|_| {
        eprintln!("API_ID is a number");
        std::process::exit(2)
    });
    let mut config = ClientConfig::new("echo_bot", api_id, env("API_HASH"));
    config.bot_token = Some(env("BOT_TOKEN"));
    let client = Client::new(config);

    let start_command = filters::command(&["start"], CommandOptions::default());
    client.add_handler(Handler::message(start, Some(start_command.clone())), 0);
    client.add_handler(
        Handler::message(
            echo,
            Some(filters::private() & filters::text() & !start_command),
        ),
        0,
    );

    let me = client.start().await?;
    println!("running as @{}", me.username.as_deref().unwrap_or("?"));
    pyrorust::idle().await;
    client.stop().await;
    Ok(())
}
