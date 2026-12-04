//! Bot methods (port of pyrogram/methods/bots): answering callback queries.

use pyrorust_tl::functions;

use crate::{Client, ClientError};

/// Options of [`Client::answer_callback_query`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnswerCallbackOptions {
    /// A notification text (0-200 characters).
    pub text: Option<String>,
    /// An alert instead of a notification at the top of the chat.
    pub show_alert: bool,
    /// A URL to open (game URLs, or t.me/your_bot?start=...).
    pub url: Option<String>,
    /// Seconds clients may cache the answer (pyrofork default 0).
    pub cache_time: i32,
}

impl Client {
    /// Answers a callback query (pyrofork `answer_callback_query`); the
    /// button stops showing progress.
    pub async fn answer_callback_query(
        &self,
        query_id: i64,
        options: AnswerCallbackOptions,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::messages::SetBotCallbackAnswer {
            alert: options.show_alert,
            query_id,
            message: options.text,
            url: options.url,
            cache_time: options.cache_time,
        })
        .await
    }
}
