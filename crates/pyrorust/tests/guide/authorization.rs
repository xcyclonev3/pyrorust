use pyrorust::{Client, ClientConfig, ClientError};

async fn bot() -> Result<(), ClientError> {
    // ANCHOR: bot
    let mut config = ClientConfig::new("my_bot", 12345, "0123456789abcdef0123456789abcdef");
    config.bot_token = Some("123456:ABC-DEF1234ghIkl-zyx57W2v1u123ew11".into());
    let client = Client::new(config);
    let me = client.start().await?;
    println!(
        "logged in as @{}",
        me.username.as_deref().unwrap_or_default()
    );
    // ANCHOR_END: bot
    Ok(())
}

// ANCHOR: console
use pyrorust::types::SentCode;
use pyrorust::{LoginFuture, LoginInput};

/// Asks the login's questions on the terminal.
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
        ask(format!("Enter your password (hint: {hint}): "))
    }
}
// ANCHOR_END: console

async fn user() -> Result<(), ClientError> {
    // ANCHOR: user
    let client = Client::new(ClientConfig::new(
        "my_account",
        12345,
        "0123456789abcdef0123456789abcdef",
    ));
    let me = client.start_with_login(&pyrorust::ConsoleLogin).await?;
    println!(
        "logged in as {}",
        me.first_name.as_deref().unwrap_or_default()
    );
    // ANCHOR_END: user
    Ok(())
}

async fn static_login(client: &Client) -> Result<(), ClientError> {
    // ANCHOR: static
    use pyrorust::StaticLogin;

    let answers = StaticLogin {
        phone_number: "+999661234567".into(),
        phone_code: "22222".into(),
        password: None,
    };
    client.start_with_login(&answers).await?;
    // ANCHOR_END: static
    Ok(())
}

async fn session_string(client: &Client) -> Result<(), ClientError> {
    // ANCHOR: export
    let session = client.export_session_string()?;
    // ANCHOR_END: export
    // ANCHOR: import
    let mut config = ClientConfig::new("my_account", 12345, "0123456789abcdef0123456789abcdef");
    config.session_string = Some(session);
    let client = Client::new(config);
    client.start().await?;
    // ANCHOR_END: import
    Ok(())
}
