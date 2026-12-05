//! Ephemeral messages: messages of a chat only one of its members sees
//! (pyrofork `methods/messages/send_ephemeral_message.py`,
//! `edit_ephemeral_message.py`, `edit_ephemeral_message_caption.py`,
//! `delete_ephemeral_message.py`, `report_ephemeral_message.py`,
//! `request_ephemeral_callback_answer.py`, and the bound methods of
//! `EphemeralMessage`).

use std::collections::HashMap;
use std::time::Duration;

use pyrorust_tl::{enums, functions, types};

use crate::client::{random_id, raw_chat_id, user_id};
use crate::parser::ParseMode;
use crate::reply::ReplyParams;
use crate::types::rich_messages::input_user;
use crate::types::{
    CallbackQuery, EphemeralMessage, InlineKeyboardMarkup, InputMedia, InputRichMessage,
    MessageEntity, ReplyMarkup, ReportResult,
};
use crate::{Client, ClientError, PeerRef};

/// pyrofork's default timeout of `request_ephemeral_callback_answer`.
pub const EPHEMERAL_CALLBACK_ANSWER_TIMEOUT: Duration = Duration::from_secs(10);

/// What [`Client::send_ephemeral_message`] takes besides the chat and the
/// receiver (the arguments of pyrofork's `send_ephemeral_message`): exactly
/// one of `text`, `media` and `rich_message`.
#[derive(Debug, Clone, Default)]
pub struct SendEphemeralMessageOptions {
    /// Text of the message.
    pub text: Option<String>,
    /// Media of the message, with its caption.
    pub media: Option<InputMedia>,
    /// Rich message to send.
    pub rich_message: Option<InputRichMessage>,
    /// How the text is parsed (the client's default if `None`).
    pub parse_mode: Option<ParseMode>,
    /// The entities of the text, instead of parsing it.
    pub entities: Option<Vec<MessageEntity>>,
    /// The keyboard.
    pub reply_markup: Option<ReplyMarkup>,
    /// The message of the chat to reply to.
    pub reply_to_message_id: Option<i32>,
    /// The ephemeral message to reply to (before `reply_to_message_id`).
    pub reply_to_ephemeral_message_id: Option<i32>,
    /// The forum topic.
    pub message_thread_id: Option<i32>,
    /// The callback query this message answers.
    pub callback_query_id: Option<i64>,
    /// Show it in place of the message of the callback query.
    pub replace_callback_query_message: bool,
    /// Protect it from forwarding and saving.
    pub protect_content: bool,
    /// Show the caption above the media.
    pub invert_media: bool,
}

/// What [`Client::edit_ephemeral_message`] takes besides the message (the
/// arguments of pyrofork's `edit_ephemeral_message`): at most one of `text`,
/// `media` and `rich_message`.
#[derive(Debug, Clone, Default)]
pub struct EditEphemeralMessageOptions {
    /// New text.
    pub text: Option<String>,
    /// New media, with its caption.
    pub media: Option<InputMedia>,
    /// New rich message.
    pub rich_message: Option<InputRichMessage>,
    /// How the text is parsed (the client's default if `None`).
    pub parse_mode: Option<ParseMode>,
    /// The entities of the text, instead of parsing it.
    pub entities: Option<Vec<MessageEntity>>,
    /// The new keyboard.
    pub reply_markup: Option<InlineKeyboardMarkup>,
    /// Show the caption above the media.
    pub invert_media: bool,
}

/// What [`Client::edit_ephemeral_message_caption`] takes besides the
/// message and the caption.
#[derive(Debug, Clone, Default)]
pub struct EditEphemeralMessageCaptionOptions {
    /// How the caption is parsed (the client's default if `None`).
    pub parse_mode: Option<ParseMode>,
    /// The entities of the caption, instead of parsing it.
    pub caption_entities: Option<Vec<MessageEntity>>,
    /// The new keyboard.
    pub reply_markup: Option<InlineKeyboardMarkup>,
    /// Show the caption above the media.
    pub invert_media: bool,
}

/// pyrofork `utils.parse_ephemeral_message_updates`: the ephemeral message
/// of the first new (or, `edited`, edited) ephemeral message update.
fn ephemeral_from_updates(updates: &enums::Updates, edited: bool) -> Option<EphemeralMessage> {
    let (list, users, chats) = match updates {
        enums::Updates::Updates(u) => (&u.updates, &u.users, &u.chats),
        enums::Updates::UpdatesCombined(u) => (&u.updates, &u.users, &u.chats),
        _ => return None,
    };
    let users: HashMap<i64, enums::User> = users.iter().map(|u| (user_id(u), u.clone())).collect();
    let chats: HashMap<i64, enums::Chat> = chats
        .iter()
        .filter_map(|c| Some((raw_chat_id(c)?, c.clone())))
        .collect();
    let message = list.iter().find_map(|update| match (update, edited) {
        (enums::Update::UpdateNewEphemeralMessage(u), false) => Some(&u.message),
        (enums::Update::UpdateEditEphemeralMessage(u), true) => Some(&u.message),
        _ => None,
    })?;
    EphemeralMessage::from_raw(message, &users, &chats)
}

impl Client {
    /// The input user of `receiver`.
    async fn receiver(&self, receiver: PeerRef) -> Result<enums::InputUser, ClientError> {
        input_user(self.resolve_peer(receiver).await?)
    }

    /// The raw form of an inline keyboard.
    async fn inline_keyboard(
        &self,
        markup: Option<&InlineKeyboardMarkup>,
    ) -> Result<Option<enums::ReplyMarkup>, ClientError> {
        let markup = markup.cloned().map(ReplyMarkup::InlineKeyboard);
        self.reply_markup_to_raw(markup.as_ref()).await
    }

    /// Sends a message of `chat` only `receiver` sees (pyrofork
    /// `send_ephemeral_message`); `None` when the answer has no new
    /// ephemeral message.
    pub async fn send_ephemeral_message(
        &self,
        chat: impl Into<PeerRef>,
        receiver: impl Into<PeerRef>,
        options: SendEphemeralMessageOptions,
    ) -> Result<Option<EphemeralMessage>, ClientError> {
        let chat = chat.into();
        let content = self
            .input_message_content(
                &chat,
                options.text.as_deref(),
                options.parse_mode,
                options.entities.as_deref(),
                options.media.as_ref(),
                options.rich_message.as_ref(),
            )
            .await?;
        if content.is_empty() {
            return Err(ClientError::InvalidArgument(
                "Pass one of text, media and rich_message",
            ));
        }
        let peer = self.resolve_peer(chat).await?;
        let reply_to = match options.reply_to_ephemeral_message_id.filter(|id| *id != 0) {
            Some(id) => Some(types::InputReplyToEphemeralMessage { id }.into()),
            None => {
                self.reply_to(
                    &peer,
                    ReplyParams {
                        reply_to_message_id: options.reply_to_message_id,
                        message_thread_id: options.message_thread_id,
                        ..ReplyParams::default()
                    },
                )
                .await?
            }
        };
        let receiver_id = self.receiver(receiver.into()).await?;
        let reply_markup = self
            .reply_markup_to_raw(options.reply_markup.as_ref())
            .await?;
        let updates = self
            .invoke(&functions::ephemeral::SendMessage {
                invert_media: options.invert_media,
                welcome: false,
                anchor: options.replace_callback_query_message,
                noforwards: options.protect_content,
                peer: Some(peer),
                receiver_id,
                query_id: options.callback_query_id,
                message: content.message.unwrap_or_default(),
                entities: content.entities,
                media: content.media,
                reply_markup,
                rich_message: content.rich_message,
                random_id: random_id(),
                reply_to,
            })
            .await?;
        Ok(ephemeral_from_updates(&updates, false))
    }

    /// Edits an ephemeral message (pyrofork `edit_ephemeral_message`);
    /// `None` when the answer has no edited ephemeral message.
    pub async fn edit_ephemeral_message(
        &self,
        chat: impl Into<PeerRef>,
        receiver: impl Into<PeerRef>,
        ephemeral_message_id: i32,
        options: EditEphemeralMessageOptions,
    ) -> Result<Option<EphemeralMessage>, ClientError> {
        let chat = chat.into();
        let content = self
            .input_message_content(
                &chat,
                options.text.as_deref(),
                options.parse_mode,
                options.entities.as_deref(),
                options.media.as_ref(),
                options.rich_message.as_ref(),
            )
            .await?;
        let peer = self.resolve_peer(chat).await?;
        let receiver_id = self.receiver(receiver.into()).await?;
        let reply_markup = self.inline_keyboard(options.reply_markup.as_ref()).await?;
        let updates = self
            .invoke(&functions::ephemeral::EditMessage {
                invert_media: options.invert_media,
                welcome: false,
                peer: Some(peer),
                receiver_id,
                id: ephemeral_message_id,
                message: content.message,
                media: content.media,
                entities: content.entities,
                reply_markup,
                rich_message: content.rich_message,
            })
            .await?;
        Ok(ephemeral_from_updates(&updates, true))
    }

    /// Edits the caption of an ephemeral message (pyrofork
    /// `edit_ephemeral_message_caption`).
    pub async fn edit_ephemeral_message_caption(
        &self,
        chat: impl Into<PeerRef>,
        receiver: impl Into<PeerRef>,
        ephemeral_message_id: i32,
        caption: &str,
        options: EditEphemeralMessageCaptionOptions,
    ) -> Result<Option<EphemeralMessage>, ClientError> {
        let (message, entities) = self.parse_caption(
            caption,
            options.parse_mode,
            options.caption_entities.as_deref(),
        )?;
        let peer = self.resolve_peer(chat.into()).await?;
        let receiver_id = self.receiver(receiver.into()).await?;
        let reply_markup = self.inline_keyboard(options.reply_markup.as_ref()).await?;
        let updates = self
            .invoke(&functions::ephemeral::EditMessage {
                invert_media: options.invert_media,
                welcome: false,
                peer: Some(peer),
                receiver_id,
                id: ephemeral_message_id,
                message: Some(message),
                media: None,
                entities,
                reply_markup,
                rich_message: None,
            })
            .await?;
        Ok(ephemeral_from_updates(&updates, true))
    }

    /// Deletes an ephemeral message (pyrofork `delete_ephemeral_message`).
    pub async fn delete_ephemeral_message(
        &self,
        chat: impl Into<PeerRef>,
        receiver: impl Into<PeerRef>,
        ephemeral_message_id: i32,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat.into()).await?;
        let receiver_id = self.receiver(receiver.into()).await?;
        self.invoke(&functions::ephemeral::DeleteMessage {
            peer: Some(peer),
            receiver_id,
            id: ephemeral_message_id,
        })
        .await
    }

    /// Reports an ephemeral message (pyrofork `report_ephemeral_message`):
    /// report with an empty option first, then with what the result asks.
    pub async fn report_ephemeral_message(
        &self,
        chat: impl Into<PeerRef>,
        ephemeral_message_id: i32,
        option_id: &[u8],
        text: &str,
    ) -> Result<ReportResult, ClientError> {
        let peer = self.resolve_peer(chat.into()).await?;
        let result = self
            .invoke(&functions::ephemeral::ReportMessage {
                peer,
                id: ephemeral_message_id,
                option: option_id.to_vec(),
                message: text.to_string(),
            })
            .await?;
        Ok(ReportResult::from_raw(&result))
    }

    /// Presses a callback button of an ephemeral message (pyrofork
    /// `request_ephemeral_callback_answer`): sent once, failing after
    /// `timeout` ([`EPHEMERAL_CALLBACK_ANSWER_TIMEOUT`] in pyrofork). The
    /// raw answer, as pyrofork returns it.
    pub async fn request_ephemeral_callback_answer(
        &self,
        chat: impl Into<PeerRef>,
        ephemeral_message_id: i32,
        callback_data: impl Into<Vec<u8>>,
        timeout: Duration,
    ) -> Result<enums::messages::BotCallbackAnswer, ClientError> {
        let peer = self.resolve_peer(chat.into()).await?;
        self.invoke_once(
            &functions::ephemeral::GetCallbackAnswer {
                peer,
                id: ephemeral_message_id,
                data: Some(callback_data.into()),
            },
            timeout,
        )
        .await
    }
}

impl EphemeralMessage {
    /// The receiver, which deleted messages don't have.
    fn receiver_id(&self) -> Result<i64, ClientError> {
        self.receiver
            .as_ref()
            .map(|r| r.id)
            .ok_or(ClientError::InvalidArgument(
                "deleted ephemeral messages have no receiver",
            ))
    }

    /// Replies to the sender with an ephemeral message (pyrofork
    /// `EphemeralMessage.reply`): in its topic, replying to it.
    pub async fn reply(
        &self,
        client: &Client,
        options: SendEphemeralMessageOptions,
    ) -> Result<Option<EphemeralMessage>, ClientError> {
        let Some(from_user) = &self.from_user else {
            return Err(ClientError::InvalidArgument(
                "Only ephemeral messages sent by users can be replied to",
            ));
        };
        client
            .send_ephemeral_message(
                self.chat.id,
                from_user.id,
                SendEphemeralMessageOptions {
                    reply_to_ephemeral_message_id: Some(self.id),
                    message_thread_id: self.message_thread_id,
                    ..options
                },
            )
            .await
    }

    /// Edits the message (pyrofork `EphemeralMessage.edit`).
    pub async fn edit(
        &self,
        client: &Client,
        options: EditEphemeralMessageOptions,
    ) -> Result<Option<EphemeralMessage>, ClientError> {
        client
            .edit_ephemeral_message(self.chat.id, self.receiver_id()?, self.id, options)
            .await
    }

    /// Deletes the message (pyrofork `EphemeralMessage.delete`).
    pub async fn delete(&self, client: &Client) -> Result<bool, ClientError> {
        client
            .delete_ephemeral_message(self.chat.id, self.receiver_id()?, self.id)
            .await
    }
}

impl CallbackQuery {
    /// Answers the query with an ephemeral message only the user who pressed
    /// the button sees (pyrofork `CallbackQuery.reply_with_ephemeral_message`):
    /// in the chat and topic of the button's message, answering this query.
    /// `replace_callback_query_message` shows it in place of that message.
    pub async fn reply_with_ephemeral_message(
        &self,
        client: &Client,
        options: SendEphemeralMessageOptions,
    ) -> Result<Option<EphemeralMessage>, ClientError> {
        let (chat, message_thread_id) =
            match (&self.ephemeral_message, &self.message) {
                (Some(m), _) => (m.chat.id, m.message_thread_id),
                (None, Some(m)) => (
                    m.chat
                        .as_ref()
                        .map(|c| c.id)
                        .ok_or(ClientError::InvalidArgument(
                            "the message of the callback query has no chat",
                        ))?,
                    m.message_thread_id,
                ),
                (None, None) => return Err(ClientError::InvalidArgument(
                    "Callback queries of inline messages can't be answered with ephemeral messages",
                )),
            };
        let Some(from_user) = &self.from_user else {
            return Err(ClientError::InvalidArgument(
                "the callback query has no user",
            ));
        };
        client
            .send_ephemeral_message(
                chat,
                from_user.id,
                SendEphemeralMessageOptions {
                    message_thread_id,
                    callback_query_id: Some(self.id),
                    ..options
                },
            )
            .await
    }
}
