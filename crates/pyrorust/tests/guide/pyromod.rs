use std::time::Duration;

use pyrorust::filters;
use pyrorust::types::Message;
use pyrorust::{AskOptions, Client, HandlerError, ListenOptions, SendOptions};

// ANCHOR: ask
async fn register(client: Client, message: Message) -> Result<(), HandlerError> {
    let Some(chat) = message.chat.as_ref().map(|c| c.id) else {
        return Ok(());
    };
    let options = ListenOptions {
        timeout: Some(Duration::from_secs(60)),
        ..Default::default()
    };
    let answer = client
        .ask::<Message>(
            chat,
            "What's your name?",
            Some(filters::text()),
            options,
            SendOptions::default(),
        )
        .await?;
    if let Some(name) = answer.and_then(|a| a.response.text) {
        client
            .send_message(
                chat,
                &format!("Nice to meet you, {name}!"),
                SendOptions::default(),
            )
            .await?;
    }
    Ok(())
}
// ANCHOR_END: ask

// ANCHOR: conversation
async fn survey(client: Client, message: Message) -> Result<(), HandlerError> {
    let answer = message
        .ask(&client, "How old are you?", AskOptions::default())
        .await?;
    println!("answer: {:?}", answer.text);
    Ok(())
}
// ANCHOR_END: conversation
