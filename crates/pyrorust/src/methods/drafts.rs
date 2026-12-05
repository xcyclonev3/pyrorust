//! Drafts (pyrofork `methods/messages/set_chat_draft_message.py`,
//! `send_text_message_draft.py` and `stop_pending_message.py`). Drafts of rich messages are in
//! `rich_messages`.

use pyrorust_tl::{functions, types};

use crate::parser::ParseMode;
use crate::reply::ReplyParams;
use crate::types::{InputRichMessage, MessageEntity};
use crate::{Client, ClientError, PeerRef, SendOptions};

/// Options of [`Client::set_chat_draft_message`] (pyrofork's keyword
/// arguments).
#[derive(Debug, Clone, Default)]
pub struct SetChatDraftOptions {
    /// The text of the draft (none or empty: no text).
    pub text: Option<String>,
    /// Parse mode of the text (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the text instead of parsing.
    pub entities: Option<Vec<MessageEntity>>,
    /// A rich message instead of a text.
    pub rich_message: Option<InputRichMessage>,
    /// The forum topic of the draft.
    pub message_thread_id: Option<i32>,
    /// The message the draft replies to.
    pub reply_to_message_id: Option<i32>,
    /// No link preview.
    pub disable_web_page_preview: bool,
    /// The link preview above the text.
    pub invert_media: bool,
    /// A message effect.
    pub message_effect_id: Option<i64>,
}

/// Options of [`Client::send_text_message_draft`] (pyrofork's keyword
/// arguments).
#[derive(Debug, Clone, Default)]
pub struct SendTextMessageDraftOptions {
    /// Parse mode of the text (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the text instead of parsing.
    pub entities: Option<Vec<MessageEntity>>,
    /// The forum topic in which the message will be sent.
    pub message_thread_id: Option<i32>,
    /// Show the user a button to stop further drafts.
    pub can_stop: bool,
    /// Keep the current draft when the user stops further generation.
    pub keep_on_stop: bool,
}

impl Client {
    /// Sets the draft of a chat, or clears it without text and rich message
    /// (pyrofork `set_chat_draft_message`). A text with a rich message is
    /// `InvalidArgument`.
    pub async fn set_chat_draft_message(
        &self,
        chat: impl Into<PeerRef>,
        o: SetChatDraftOptions,
    ) -> Result<bool, ClientError> {
        let text = o.text.as_deref().unwrap_or("");
        if !text.is_empty() && o.rich_message.is_some() {
            return Err(ClientError::InvalidArgument(
                "Pass either text or rich_message",
            ));
        }
        let (message, entities) = self.parse_text(
            text,
            &SendOptions {
                parse_mode: o.parse_mode,
                entities: o.entities.clone().filter(|e| !e.is_empty()),
                ..SendOptions::default()
            },
        )?;
        let chat = chat.into();
        let peer = self.resolve_peer(chat.clone()).await?;
        let reply_to = self
            .reply_to(
                &peer,
                ReplyParams {
                    reply_to_message_id: o.reply_to_message_id,
                    message_thread_id: o.message_thread_id,
                    ..ReplyParams::default()
                },
            )
            .await?;
        let rich_message = match &o.rich_message {
            Some(r) => Some(r.write(self, Some(chat), None).await?),
            None => None,
        };
        self.invoke(&functions::messages::SaveDraft {
            no_webpage: o.disable_web_page_preview,
            invert_media: o.invert_media,
            reply_to,
            peer,
            message,
            entities,
            media: None,
            effect: o.message_effect_id,
            suggested_post: None,
            rich_message,
        })
        .await
    }

    /// Sends a draft of a text being generated, shown to the user as a
    /// pending message (pyrofork `send_text_message_draft`). Drafts with the
    /// same `draft_id` update the pending message.
    pub async fn send_text_message_draft(
        &self,
        chat: impl Into<PeerRef>,
        draft_id: i64,
        text: Option<&str>,
        o: SendTextMessageDraftOptions,
    ) -> Result<bool, ClientError> {
        let (text, entities) = self.parse_text(
            text.unwrap_or(""),
            &SendOptions {
                parse_mode: o.parse_mode,
                entities: o.entities.filter(|e| !e.is_empty()),
                ..SendOptions::default()
            },
        )?;
        self.invoke(&functions::messages::SetTyping {
            peer: self.resolve_peer(chat).await?,
            top_msg_id: o.message_thread_id,
            action: types::SendMessageTextDraftAction {
                can_stop: o.can_stop,
                keep_on_stop: o.keep_on_stop,
                random_id: draft_id,
                text: types::TextWithEntities {
                    text,
                    entities: entities.unwrap_or_default(),
                }
                .into(),
            }
            .into(),
        })
        .await
    }

    /// Stops the pending message of a draft (pyrofork
    /// `stop_pending_message`).
    pub async fn stop_pending_message(
        &self,
        chat: impl Into<PeerRef>,
        draft_id: i64,
        message_thread_id: Option<i32>,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::messages::SetTyping {
            peer: self.resolve_peer(chat).await?,
            top_msg_id: message_thread_id,
            action: types::SendMessageStopDraftAction {
                random_id: draft_id,
            }
            .into(),
        })
        .await
    }
}
