//! Logs a user account in on the terminal, as pyrofork does, and prints who
//! it is. The phone number, the code and the password are asked for; none
//! of them is stored, only the session (`my_account.session`).
//!
//! ```sh
//! API_ID=12345 API_HASH=0123... cargo run --example user_login
//! ```

use pyrorust::methods::auth::{LoginFuture, LoginInput};
use pyrorust::types::SentCode;
use pyrorust::{Client, ClientConfig, ClientError};

/// Answers the login's questions on the terminal.
struct Console;

fn ask(question: String) -> LoginFuture<'static, String> {
    Box::pin(async move {
        tokio::task::spawn_blocking(move || {
            use std::io::Write;
            print!("{question}");
            std::io::stdout().flush().ok();
            let mut line = String::new();
            std::io::stdin().read_line(&mut line).ok();
            line.trim().to_string()
        })
        .await
        .map_err(|e| ClientError::Io(e.to_string()))
    })
}

impl LoginInput for Console {
    fn phone_number(&self) -> LoginFuture<'_, String> {
        ask("Enter phone number: ".into())
    }

    fn code<'a>(&'a self, sent: &'a SentCode) -> LoginFuture<'a, String> {
        ask(format!("Enter the code sent by {:?}: ", sent.kind))
    }

    fn password<'a>(&'a self, hint: &'a str) -> LoginFuture<'a, String> {
        ask(format!("Enter the password (hint: {hint}): "))
    }

    fn rejected(&self, error: ClientError) -> Result<(), ClientError> {
        eprintln!("{error}");
        Ok(())
    }
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| {
        eprintln!("set {name} (see the example's documentation)");
        std::process::exit(2)
    })
}

#[tokio::main]
async fn main() -> Result<(), ClientError> {
    let api_id = env("API_ID").parse().unwrap_or_else(|_| {
        eprintln!("API_ID is a number");
        std::process::exit(2)
    });
    let client = Client::new(ClientConfig::new("my_account", api_id, env("API_HASH")));
    let me = client.start_with_login(&Console).await?;
    println!(
        "logged in as {} (id {})",
        me.first_name.as_deref().unwrap_or(""),
        me.id
    );
    client.stop().await;
    Ok(())
}
