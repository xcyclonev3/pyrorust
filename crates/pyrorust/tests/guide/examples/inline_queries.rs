// ANCHOR: all
use pyrorust::helpers::{ikb, ButtonType};
use pyrorust::types::{
    InlineQuery, InlineQueryResult, InlineQueryResultArticle, InputMessageContent,
    InputTextMessageContent,
};
use pyrorust::{AnswerInlineQueryOptions, Client, ClientConfig, Handler, HandlerError};

/// One article: a title in the list, and the message it sends when chosen.
fn article(title: &str, description: &str, text: &str) -> InlineQueryResult {
    InlineQueryResult::Article(InlineQueryResultArticle {
        title: title.into(),
        description: Some(description.into()),
        input_message_content: Some(InputMessageContent::Text(InputTextMessageContent {
            message_text: text.into(),
            ..Default::default()
        })),
        reply_markup: Some(ikb([vec![(
            "Open the guide",
            "https://xcyclonev3.github.io/pyrorust/",
            ButtonType::Url,
        )]])),
        ..Default::default()
    })
}

async fn answer(client: Client, query: InlineQuery) -> Result<(), HandlerError> {
    let results = vec![
        article(
            "Installation",
            "How to add pyrorust to a project",
            "Add pyrorust from its Git repository: https://xcyclonev3.github.io/pyrorust/installation.html",
        ),
        article(
            "Quick start",
            "An echo bot in thirty lines",
            "Start here: https://xcyclonev3.github.io/pyrorust/quick-start.html",
        ),
    ];
    let options = AnswerInlineQueryOptions {
        cache_time: 1,
        ..Default::default()
    };
    query.answer(&client, results, options).await?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), pyrorust::ClientError> {
    let mut config = ClientConfig::new("my_bot", 12345, "0123456789abcdef0123456789abcdef");
    config.bot_token = Some("123456:ABC-DEF1234ghIkl-zyx57W2v1u123ew11".into());
    let client = Client::new(config);

    client.add_handler(Handler::inline_query(answer, None), 0);

    client.run().await?;
    Ok(())
}
// ANCHOR_END: all
