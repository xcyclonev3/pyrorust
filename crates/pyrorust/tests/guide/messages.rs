use pyrorust::helpers::{ikb, ButtonType};
use pyrorust::parser::ParseMode;
use pyrorust::types::{Message, ReplyMarkup};
use pyrorust::{
    Client, ClientError, DocumentAttributes, GetChatHistoryOptions, InputFile, SendMediaOptions,
    SendOptions,
};

async fn text(client: &Client) -> Result<(), ClientError> {
    // ANCHOR: text
    // Markdown and HTML both work by default.
    client
        .send_message(
            "me",
            "**bold**, __italic__ and <code>code</code>",
            SendOptions::default(),
        )
        .await?;

    // Only HTML, silently:
    let options = SendOptions {
        parse_mode: Some(ParseMode::Html),
        disable_notification: true,
        ..Default::default()
    };
    client
        .send_message("me", "<b>bold</b> **not bold**", options)
        .await?;
    // ANCHOR_END: text
    Ok(())
}

async fn keyboard(client: &Client, chat_id: i64) -> Result<(), ClientError> {
    // ANCHOR: keyboard
    let keyboard = ikb([
        vec![
            ("Yes", "yes", ButtonType::CallbackData),
            ("No", "no", ButtonType::CallbackData),
        ],
        vec![(
            "Open the docs",
            "https://xcyclonev3.github.io/pyrorust/api/pyrorust/",
            ButtonType::Url,
        )],
    ]);
    let options = SendOptions {
        reply_markup: Some(ReplyMarkup::InlineKeyboard(keyboard)),
        ..Default::default()
    };
    client
        .send_message(chat_id, "Do you agree?", options)
        .await?;
    // ANCHOR_END: keyboard
    Ok(())
}

async fn edit(client: &Client, message: &Message) -> Result<(), ClientError> {
    // ANCHOR: edit
    let sent = message
        .reply_text(client, "Working...", true, SendOptions::default())
        .await?;
    sent.edit_text(client, "Done.", SendOptions::default())
        .await?;

    if let Some(chat) = &message.chat {
        client
            .delete_messages(chat.id, vec![message.id], true)
            .await?;
    }
    // ANCHOR_END: edit
    Ok(())
}

async fn media(client: &Client) -> Result<(), ClientError> {
    // ANCHOR: media
    // A file on disk is uploaded:
    let options = SendMediaOptions {
        caption: Some("A **photo**".into()),
        ..Default::default()
    };
    let sent = client
        .send_photo("me", InputFile::Path("photo.jpg".into()), options)
        .await?;

    // A URL is downloaded by Telegram; a file id sends a file already there:
    client
        .send_document(
            "me",
            InputFile::Url("https://example.com/report.pdf".into()),
            DocumentAttributes::default(),
            SendMediaOptions::default(),
        )
        .await?;
    if let Some(photo) = &sent.photo {
        client
            .send_photo(
                "me",
                InputFile::FileId(photo.file_id.clone()),
                SendMediaOptions::default(),
            )
            .await?;
    }
    // ANCHOR_END: media
    Ok(())
}

async fn history(client: &Client) -> Result<(), ClientError> {
    // ANCHOR: history
    let options = GetChatHistoryOptions {
        limit: 20,
        ..Default::default()
    };
    for message in client.get_chat_history("me", options).await? {
        println!(
            "{}: {}",
            message.id,
            message.text.as_deref().unwrap_or("<no text>")
        );
    }
    // ANCHOR_END: history
    Ok(())
}
