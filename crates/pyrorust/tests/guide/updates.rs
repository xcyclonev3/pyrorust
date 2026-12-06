use pyrorust::filters;
use pyrorust::types::{CallbackQuery, Message};
use pyrorust::{AnswerCallbackOptions, Client, Handler, HandlerError, RawUpdate, SendOptions};

// ANCHOR: handlers
async fn log(_client: Client, message: Message) -> Result<(), HandlerError> {
    println!(
        "message {} in {:?}",
        message.id,
        message.chat.as_ref().map(|c| c.id)
    );
    // Let the next handler of this group see the message too.
    Err(HandlerError::ContinuePropagation)
}

async fn hello(client: Client, message: Message) -> Result<(), HandlerError> {
    message
        .reply_text(&client, "Hello!", false, SendOptions::default())
        .await?;
    Ok(())
}

fn register(client: &Client) {
    client.add_handler(Handler::message(log, None), 0);
    client.add_handler(Handler::message(hello, Some(filters::text())), 0);
}
// ANCHOR_END: handlers

// ANCHOR: callback
async fn pressed(client: Client, query: CallbackQuery) -> Result<(), HandlerError> {
    let choice = query.data_str().unwrap_or_default().to_string();
    let options = AnswerCallbackOptions {
        text: Some(format!("You chose {choice}")),
        ..Default::default()
    };
    query.answer(&client, options).await?;
    Ok(())
}

fn register_callbacks(client: &Client) -> Result<(), filters::RegexError> {
    let filter = filters::callback::regex("^(yes|no)$")?;
    client.add_handler(Handler::callback_query(pressed, Some(filter)), 0);
    Ok(())
}
// ANCHOR_END: callback

fn others(client: &Client) {
    // ANCHOR: others
    client.add_handler(
        Handler::deleted_messages(|_client, (ids, channel)| async move {
            println!("deleted {ids:?} in {channel:?}");
            Ok(())
        }),
        0,
    );
    client.add_handler(
        Handler::raw_update(|_client, update: RawUpdate| async move {
            println!("{:?}", update.update);
            Ok(())
        }),
        -1,
    );
    // ANCHOR_END: others

    // ANCHOR: error
    client.add_handler(
        Handler::error(|_client, _update, error| async move {
            eprintln!("a handler failed: {error}");
            true // handled: not logged again
        }),
        0,
    );
    client.add_handler(
        Handler::disconnect(|_client| async move {
            eprintln!("disconnected");
        }),
        0,
    );
    // ANCHOR_END: error

    // ANCHOR: remove
    let (handler, group) = client.add_handler(Handler::message(hello, None), 1);
    // ...
    client.remove_handler(&handler, group);
    // ANCHOR_END: remove
}
