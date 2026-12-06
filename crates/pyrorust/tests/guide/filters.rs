use pyrorust::filters::{self, CommandOptions, Filter, PeerSet};
use pyrorust::types::Message;
use pyrorust::{Client, Handler, HandlerError, SendOptions};

async fn noop(_client: Client, _message: Message) -> Result<(), HandlerError> {
    Ok(())
}

fn examples(client: &Client) -> Result<(), regex::Error> {
    // ANCHOR: combine
    // Texts in private chats that aren't commands.
    let start = filters::command(&["start"], CommandOptions::default());
    let filter = filters::private() & filters::text() & !start;
    client.add_handler(Handler::message(noop, Some(filter)), 0);

    // Photos or videos from two users.
    let filter = (filters::photo() | filters::video()) & filters::user(["durov", "me"]);
    client.add_handler(Handler::message(noop, Some(filter)), 0);
    // ANCHOR_END: combine

    // ANCHOR: regex
    let greeting = filters::regex(r"(?i)^(hi|hello)\b")?;
    // ANCHOR_END: regex
    let _ = greeting;

    // ANCHOR: custom
    let long_text = Filter::new(|m: &Message| m.text.as_ref().is_some_and(|t| t.len() > 1000));
    // ANCHOR_END: custom
    let _ = long_text;

    // ANCHOR: sets
    let admins = PeerSet::new([12345_i64, 67890]);
    client.add_handler(Handler::message(noop, Some(filters::user_in(&admins))), 0);
    // Later, while the client runs:
    admins.add(13579_i64);
    admins.remove(67890_i64);
    // ANCHOR_END: sets
    Ok(())
}

// ANCHOR: command
async fn ban(client: Client, message: Message) -> Result<(), HandlerError> {
    let text = message.text.as_deref().unwrap_or_default();
    let Some(command) = filters::parse_command(text, &["ban"], &CommandOptions::default()) else {
        return Ok(());
    };
    // "/ban 12345 spam" gives the arguments ["12345", "spam"].
    let reply = format!("banning {:?}", command.args);
    message
        .reply_text(&client, &reply, true, SendOptions::default())
        .await?;
    Ok(())
}
// ANCHOR_END: command
