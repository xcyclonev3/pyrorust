//! Logs a user account in on the terminal, as pyrofork does, and prints who
//! it is. The phone number, the code and the password are asked for; none
//! of them is stored, only the session (`my_account.session`).
//!
//! ```sh
//! API_ID=12345 API_HASH=0123... cargo run --example user_login
//! ```

use pyrorust::{Client, ClientConfig, ClientError, ConsoleLogin};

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
    let me = client.start_with_login(&ConsoleLogin).await?;
    println!(
        "logged in as {} (id {})",
        me.first_name.as_deref().unwrap_or(""),
        me.id
    );
    client.stop().await;
    Ok(())
}
