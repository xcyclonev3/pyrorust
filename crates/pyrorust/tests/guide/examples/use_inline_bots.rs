// ANCHOR: all
use pyrorust::{Client, ClientConfig, ClientError, ConsoleLogin, SendInlineBotResultOptions};
use pyrorust_tl::enums;

#[tokio::main]
async fn main() -> Result<(), ClientError> {
    let client = Client::new(ClientConfig::new(
        "my_account",
        12345,
        "0123456789abcdef0123456789abcdef",
    ));
    client.start_with_login(&ConsoleLogin).await?;

    // Ask @gif for results, as typing "@gif hello" in a chat does.
    let enums::messages::BotResults::BotResults(answer) = client
        .get_inline_bot_results("gif", "hello", "", None, None)
        .await?;

    // Send the first one to Saved Messages.
    if let Some(first) = answer.results.first() {
        let id = match first {
            enums::BotInlineResult::BotInlineResult(r) => r.id.clone(),
            enums::BotInlineResult::BotInlineMediaResult(r) => r.id.clone(),
        };
        client
            .send_inline_bot_result(
                "me",
                answer.query_id,
                &id,
                SendInlineBotResultOptions::default(),
            )
            .await?;
    }

    client.stop().await;
    Ok(())
}
// ANCHOR_END: all
