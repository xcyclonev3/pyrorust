//! Welcome messages of a chat (pyrofork `methods/chats/
//! add_chat_welcome_message.py`, `edit_chat_welcome_message.py`,
//! `delete_chat_welcome_message.py`, `delete_all_chat_welcome_messages.py`
//! and `get_chat_welcome_messages.py`).

use std::collections::HashMap;

use pyrorust_tl::{enums, functions};

use crate::client::random_id;
use crate::parser::ParseMode;
use crate::types::rich_messages::upload_input_media;
use crate::types::{InputMedia, InputRichMessage, MessageEntity, WelcomeMessage};
use crate::{Client, ClientError, PeerRef};

/// The content of a welcome message (the arguments of pyrofork's
/// `add_chat_welcome_message` and `edit_chat_welcome_message` besides the
/// chat): exactly one of `text`, `media` and `rich_message`.
#[derive(Debug, Clone, Default)]
pub struct WelcomeMessageOptions {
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
    /// Show the caption above the media.
    pub invert_media: bool,
}

/// The raw text, entities, media and rich message of a message given as a
/// text, an `InputMedia` (with its caption) or an `InputRichMessage`
/// (pyrofork `utils.get_input_message_content`).
pub(crate) struct InputMessageContent {
    pub message: Option<String>,
    pub entities: Option<Vec<enums::MessageEntity>>,
    pub media: Option<enums::InputMedia>,
    pub rich_message: Option<enums::InputRichMessage>,
}

impl InputMessageContent {
    pub(crate) fn is_empty(&self) -> bool {
        self.message.is_none() && self.media.is_none() && self.rich_message.is_none()
    }
}

impl Client {
    /// pyrofork `utils.get_input_message_content`.
    pub(crate) async fn input_message_content(
        &self,
        chat: &PeerRef,
        text: Option<&str>,
        parse_mode: Option<ParseMode>,
        entities: Option<&[MessageEntity]>,
        media: Option<&InputMedia>,
        rich_message: Option<&InputRichMessage>,
    ) -> Result<InputMessageContent, ClientError> {
        let given = [text.is_some(), media.is_some(), rich_message.is_some()];
        if given.iter().filter(|g| **g).count() > 1 {
            return Err(ClientError::InvalidArgument(
                "Pass only one of text, media and rich_message",
            ));
        }
        if let Some(rich_message) = rich_message {
            return Ok(InputMessageContent {
                message: Some(String::new()),
                entities: None,
                media: None,
                rich_message: Some(rich_message.write(self, Some(chat.clone()), None).await?),
            });
        }
        if let Some(media) = media {
            let input_media = upload_input_media(self, Some(chat.clone()), media).await?;
            let (caption, parse_mode, caption_entities) = media.caption();
            let (message, entities) =
                self.parse_caption(caption.unwrap_or(""), parse_mode, caption_entities)?;
            return Ok(InputMessageContent {
                message: Some(message),
                entities,
                media: Some(input_media),
                rich_message: None,
            });
        }
        let Some(text) = text else {
            return Ok(InputMessageContent {
                message: None,
                entities: None,
                media: None,
                rich_message: None,
            });
        };
        let (message, entities) = self.parse_caption(text, parse_mode, entities)?;
        Ok(InputMessageContent {
            message: Some(message),
            entities,
            media: None,
            rich_message: None,
        })
    }

    /// The content of a welcome message, which must have one.
    async fn welcome_content(
        &self,
        chat: &PeerRef,
        options: &WelcomeMessageOptions,
    ) -> Result<InputMessageContent, ClientError> {
        let content = self
            .input_message_content(
                chat,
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
        Ok(content)
    }

    /// Adds a welcome message to a chat, shown to its new members (pyrofork
    /// `add_chat_welcome_message`). Needs the *can_send_welcome_messages*
    /// privilege.
    pub async fn add_chat_welcome_message(
        &self,
        chat: impl Into<PeerRef>,
        options: WelcomeMessageOptions,
    ) -> Result<bool, ClientError> {
        let chat = chat.into();
        let content = self.welcome_content(&chat, &options).await?;
        let peer = self.resolve_peer(chat).await?;
        self.invoke(&functions::ephemeral::SendMessage {
            invert_media: options.invert_media,
            welcome: true,
            anchor: false,
            noforwards: false,
            peer: Some(peer),
            receiver_id: enums::InputUser::InputUserEmpty,
            query_id: None,
            message: content.message.unwrap_or_default(),
            entities: content.entities,
            media: content.media,
            reply_markup: None,
            rich_message: content.rich_message,
            random_id: random_id(),
            reply_to: None,
        })
        .await?;
        Ok(true)
    }

    /// Edits a welcome message of a chat (pyrofork
    /// `edit_chat_welcome_message`).
    pub async fn edit_chat_welcome_message(
        &self,
        chat: impl Into<PeerRef>,
        welcome_message_id: i32,
        options: WelcomeMessageOptions,
    ) -> Result<bool, ClientError> {
        let chat = chat.into();
        let content = self.welcome_content(&chat, &options).await?;
        let peer = self.resolve_peer(chat).await?;
        self.invoke(&functions::ephemeral::EditMessage {
            invert_media: options.invert_media,
            welcome: true,
            peer: Some(peer),
            receiver_id: enums::InputUser::InputUserEmpty,
            id: welcome_message_id,
            message: Some(content.message.unwrap_or_default()),
            media: content.media,
            entities: content.entities,
            reply_markup: None,
            rich_message: content.rich_message,
        })
        .await?;
        Ok(true)
    }

    /// Deletes a welcome message of a chat (pyrofork
    /// `delete_chat_welcome_message`).
    pub async fn delete_chat_welcome_message(
        &self,
        chat: impl Into<PeerRef>,
        welcome_message_id: i32,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat.into()).await?;
        self.invoke(&functions::ephemeral::DeleteWelcomeMessage {
            peer,
            id: welcome_message_id,
        })
        .await
    }

    /// Deletes every welcome message of a chat (pyrofork
    /// `delete_all_chat_welcome_messages`).
    pub async fn delete_all_chat_welcome_messages(
        &self,
        chat: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat.into()).await?;
        self.invoke(&functions::ephemeral::DeleteAllWelcomeMessages { peer })
            .await
    }

    /// The welcome messages of a chat, from the first to the last sent
    /// (pyrofork `get_chat_welcome_messages`).
    pub async fn get_chat_welcome_messages(
        &self,
        chat: impl Into<PeerRef>,
    ) -> Result<Vec<WelcomeMessage>, ClientError> {
        let peer = self.resolve_peer(chat.into()).await?;
        let result = self
            .invoke(&functions::ephemeral::GetWelcomeMessages { peer, hash: 0 })
            .await?;
        Ok(match result {
            enums::ephemeral::WelcomeMessages::WelcomeMessages(r) => r
                .messages
                .iter()
                .map(|m| WelcomeMessage::from_raw(m, &HashMap::new()))
                .collect(),
            enums::ephemeral::WelcomeMessages::WelcomeMessagesNotModified => Vec::new(),
        })
    }
}
