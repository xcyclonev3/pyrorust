use pyrorust::filters::{self, CommandOptions, Filter, PeerSet};
use pyrorust::types::Message;
use pyrorust::{Client, Handler, HandlerError, SendOptions};

async fn noop(_client: Client, _message: Message) -> Result<(), HandlerError> {
    Ok(())
}

fn examples(client: &Client) -> Result<(), filters::RegexError> {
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

    // ANCHOR: matches
    let number = filters::compile_regex(r"\d+")?;
    let numbers: Vec<String> = filters::find_matches(&number, "order 12 and 345")
        .iter()
        .filter_map(|c| c.get(0).map(|m| m.as_str().to_string()))
        .collect();
    assert_eq!(numbers, ["12", "345"]);
    // ANCHOR_END: matches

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
    let options = CommandOptions::default();
    let Some(command) = filters::command_of(&client, &message, &["ban"], &options) else {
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
