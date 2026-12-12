// ANCHOR: all
use pyrorust::types::CallbackQuery;
use pyrorust::{AnswerCallbackOptions, Client, ClientConfig, Handler, HandlerError};

async fn answer(client: Client, query: CallbackQuery) -> Result<(), HandlerError> {
    let data = query.data_str().unwrap_or_default().to_string();
    let options = AnswerCallbackOptions {
        text: Some(format!("Button contains: '{data}'")),
        show_alert: true,
        ..Default::default()
    };
    query.answer(&client, options).await?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), pyrorust::ClientError> {
    let mut config = ClientConfig::new("my_bot", 12345, "0123456789abcdef0123456789abcdef");
    config.bot_token = Some("123456:ABC-DEF1234ghIkl-zyx57W2v1u123ew11".into());
    let client = Client::new(config);

    client.add_handler(Handler::callback_query(answer, None), 0);

    client.run().await?;
    Ok(())
}
// ANCHOR_END: all
