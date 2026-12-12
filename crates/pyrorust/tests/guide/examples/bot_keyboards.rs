// ANCHOR: all
use pyrorust::helpers::{ikb, kb, ButtonType};
use pyrorust::types::{ReplyKeyboardMarkup, ReplyMarkup};
use pyrorust::{Client, ClientConfig, ClientError, SendOptions};

/// The user to send the keyboards to.
const CHAT: &str = "my_username";

#[tokio::main]
async fn main() -> Result<(), ClientError> {
    let mut config = ClientConfig::new("my_bot", 12345, "0123456789abcdef0123456789abcdef");
    config.bot_token = Some("123456:ABC-DEF1234ghIkl-zyx57W2v1u123ew11".into());
    let client = Client::new(config);
    client.start().await?;

    // A reply keyboard takes the place of the user's own keyboard; each press sends its text.
    let reply_keyboard = kb(
        [
            vec!["A", "B", "C", "D"],
            vec!["E", "F", "G"],
            vec!["H", "I"],
            vec!["J"],
        ],
        ReplyKeyboardMarkup {
            resize_keyboard: true,
            ..Default::default()
        },
    );
    let options = SendOptions {
        reply_markup: Some(reply_keyboard),
        ..Default::default()
    };
    client
        .send_message(CHAT, "This is a reply keyboard", options)
        .await?;

    // Inline buttons sit under the message: a press sends a callback query, or opens a link.
    let inline_keyboard = ikb([
        vec![("Data", "callback_data", ButtonType::CallbackData)],
        vec![
            (
                "Docs",
                "https://xcyclonev3.github.io/pyrorust/",
                ButtonType::Url,
            ),
            (
                "Search",
                "pyrorust",
                ButtonType::SwitchInlineQueryCurrentChat,
            ),
        ],
    ]);
    let options = SendOptions {
        reply_markup: Some(ReplyMarkup::InlineKeyboard(inline_keyboard)),
        ..Default::default()
    };
    client
        .send_message(CHAT, "This is an inline keyboard", options)
        .await?;

    client.stop().await;
    Ok(())
}
// ANCHOR_END: all
