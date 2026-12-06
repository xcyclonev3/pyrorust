//! The code of `README.md`. Every `rust` block of the README is one of the anchors below, so it
//! compiles with the crate; `the_readme_shows_this_code` fails when the two drift apart.

mod bot {
    // ANCHOR: bot
    use pyrorust::filters::{self, CommandOptions};
    use pyrorust::types::Message;
    use pyrorust::{Client, ClientConfig, Handler, HandlerError, SendOptions};

    async fn start(client: Client, message: Message) -> Result<(), HandlerError> {
        let hello = "Hi! Send me any text.";
        message
            .reply_text(&client, hello, false, SendOptions::default())
            .await?;
        Ok(())
    }

    async fn echo(client: Client, message: Message) -> Result<(), HandlerError> {
        if let Some(text) = &message.text {
            message
                .reply_text(&client, text, true, SendOptions::default())
                .await?;
        }
        Ok(())
    }

    #[tokio::main]
    async fn main() -> Result<(), Box<dyn std::error::Error>> {
        let api_id = std::env::var("API_ID")?.parse()?;
        let mut config = ClientConfig::new("my_bot", api_id, std::env::var("API_HASH")?);
        config.bot_token = Some(std::env::var("BOT_TOKEN")?);
        let client = Client::new(config);

        let start_command = filters::command(&["start"], CommandOptions::default());
        let texts = filters::private() & filters::text() & !start_command.clone();
        client.add_handler(Handler::message(start, Some(start_command)), 0);
        client.add_handler(Handler::message(echo, Some(texts)), 0);

        // Connect, log in, handle updates until Ctrl+C, then save the session.
        client.run().await?;
        Ok(())
    }
    // ANCHOR_END: bot
}

mod calls {
    // ANCHOR: calls
    use pyrorust::{Client, ClientError, SendOptions};
    use pyrorust_errors::RpcErrorKind;
    use pyrorust_tl::{enums, functions};

    async fn tour(client: &Client) -> Result<(), ClientError> {
        // pyrofork's methods; their keyword arguments are an options struct.
        let options = SendOptions {
            disable_notification: true,
            ..Default::default()
        };
        client
            .send_message("me", "**Bold** and __italic__", options)
            .await?;

        // Any function of the Telegram API, typed.
        let enums::Config::Config(config) = client.invoke(&functions::help::GetConfig {}).await?;
        println!("connected to data center {}", config.this_dc);

        // Telegram's errors, matched by kind.
        let sent = client
            .send_message("someone", "Hi!", SendOptions::default())
            .await;
        if let Err(error) = sent {
            match pyrorust::rpc_error(&error) {
                Some(rpc) if rpc.is(RpcErrorKind::UsernameNotOccupied) => {
                    println!("nobody has that username");
                }
                _ => return Err(error),
            }
        }
        Ok(())
    }
    // ANCHOR_END: calls
}

/// The lines between `// ANCHOR: name` and `// ANCHOR_END: name`, without their common indent.
fn anchors(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut current: Option<Vec<&str>> = None;
    for line in source.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("// ANCHOR: ") {
            current = Some(Vec::new());
        } else if trimmed.starts_with("// ANCHOR_END: ") {
            if let Some(lines) = current.take() {
                found.push(dedent(&lines));
            }
        } else if let Some(lines) = current.as_mut() {
            lines.push(line);
        }
    }
    found
}

fn dedent(lines: &[&str]) -> String {
    let indent = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    let mut text = String::new();
    for line in lines {
        text.push_str(line.get(indent..).unwrap_or("").trim_end());
        text.push('\n');
    }
    text
}

/// The ```` ```rust ```` blocks of a Markdown text.
fn rust_blocks(markdown: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut current: Option<String> = None;
    for line in markdown.lines() {
        match current.as_mut() {
            None if line.trim_start().starts_with("```rust") => current = Some(String::new()),
            None => {}
            Some(_) if line.trim_start().starts_with("```") => found.extend(current.take()),
            Some(block) => {
                block.push_str(line);
                block.push('\n');
            }
        }
    }
    found
}

#[test]
fn the_readme_shows_this_code() {
    let readme = include_str!("../../../../README.md");
    let snippets = anchors(include_str!("readme.rs"));
    let blocks = rust_blocks(readme);
    assert_eq!(
        blocks.len(),
        2,
        "every rust block of README.md is an anchor here"
    );
    for block in &blocks {
        assert!(
            snippets.contains(block),
            "this block of README.md differs from tests/guide/readme.rs:\n{block}"
        );
    }
}

#[test]
fn the_readme_names_the_rust_version_and_the_layer() {
    let readme = include_str!("../../../../README.md");
    let manifest = include_str!("../../../../Cargo.toml");
    let msrv = manifest
        .lines()
        .find_map(|line| line.strip_prefix("rust-version = \""))
        .and_then(|rest| rest.strip_suffix('"'));
    assert_eq!(msrv, Some("1.100"), "update README.md with the new version");
    assert!(readme.contains("Rust 1.100 or newer"));
    assert!(readme.contains("rust-1.100%2B"));
    assert_eq!(
        pyrorust_tl::LAYER,
        234,
        "update README.md with the new layer"
    );
    assert!(readme.contains("layer 234"));
    assert!(readme.contains("layer-234"));
}
