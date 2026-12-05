//! pyrofork `Message`'s other bound methods (D173): `link`, the deprecated
//! `forward_*` accessors, `get_media_group`, `edit_text` (alias `edit`),
//! `edit_caption`, `edit_media`, `edit_reply_markup`, `forward`, `delete`,
//! `react`, `retract_vote`, `download`, `vote`, `pin`, `unpin`,
//! `transcribe`, `translate` and `summarize`.

use crate::methods::files::DownloadOptions;
use crate::methods::forward::ForwardOptions;
use crate::methods::input_media::EditMessageMediaOptions;
use crate::methods::translations::TranslateTextOptions;
use crate::types::{
    Chat, ChatType, FormattedText, InlineKeyboardMarkup, InputMedia, Message, MessageOrigin, Poll,
    ReactionEmoji, TranscribedAudio, TranslatedText, User,
};
use crate::utils::get_channel_id;
use crate::{Client, ClientError, PeerRef, SendOptions, SendReactionOptions};

impl Message {
    /// The message's chat, which every bound method acts in.
    fn bound_chat(&self) -> Result<PeerRef, ClientError> {
        self.chat
            .as_ref()
            .map(|c| PeerRef::Id(c.id))
            .ok_or(ClientError::InvalidArgument("the message has no chat"))
    }

    /// The message's business connection unless one is given (pyrofork's
    /// edits: `self.business_connection_id if business_connection_id is
    /// None`).
    fn edit_business(&self, given: &mut Option<String>) {
        if given.is_none() {
            given.clone_from(&self.business_connection_id);
        }
    }

    /// A link to the message (pyrofork `Message.link`): `t.me/<username>`
    /// in a group, supergroup or channel with a username (with the thread
    /// in a supergroup), `tg://openmessage` in a private chat, else
    /// `t.me/c/<channel id>`. `None` without a chat, or in a private chat
    /// without a sender (pyrofork: AttributeError).
    pub fn link(&self) -> Option<String> {
        let chat = self.chat.as_ref()?;
        let thread = self.message_thread_id.filter(|&t| t != 0);
        let username = chat.username.as_deref().filter(|u| !u.is_empty());
        if let (ChatType::Group | ChatType::Supergroup | ChatType::Channel, Some(username)) =
            (chat.kind, username)
        {
            return Some(match thread {
                Some(thread) if chat.kind == ChatType::Supergroup => {
                    format!("https://t.me/{username}/{thread}/{}", self.id)
                }
                _ => format!("https://t.me/{username}/{}", self.id),
            });
        }
        if chat.kind == ChatType::Private {
            let user = self.from_user.as_ref()?;
            return Some(format!(
                "tg://openmessage?user_id={}&message_id={}",
                user.id, self.id
            ));
        }
        let channel = get_channel_id(chat.id);
        Some(match thread {
            Some(thread) => format!("https://t.me/c/{channel}/{thread}/{}", self.id),
            None => format!("https://t.me/c/{channel}/{}", self.id),
        })
    }

    /// pyrofork's deprecated `Message.forward_from`: the user of the
    /// forward's origin.
    #[deprecated(note = "use `forward_origin`'s `sender_user`")]
    pub fn forward_from(&self) -> Option<&User> {
        match self.forward_origin.as_deref()? {
            MessageOrigin::User { sender_user, .. } => sender_user.as_ref(),
            _ => None,
        }
    }

    /// pyrofork's deprecated `Message.forward_sender_name`: the name of the
    /// forward's hidden or imported sender.
    #[deprecated(note = "use `forward_origin`'s `sender_user_name`")]
    pub fn forward_sender_name(&self) -> Option<&str> {
        match self.forward_origin.as_deref()? {
            MessageOrigin::HiddenUser {
                sender_user_name, ..
            } => Some(sender_user_name),
            MessageOrigin::Import {
                sender_user_name, ..
            } => sender_user_name.as_deref(),
            _ => None,
        }
    }

    /// pyrofork's deprecated `Message.forward_from_chat`: the channel, else
    /// the sender chat, of the forward's origin.
    #[deprecated(note = "use `forward_origin`'s `chat` or `sender_chat`")]
    pub fn forward_from_chat(&self) -> Option<&Chat> {
        match self.forward_origin.as_deref()? {
            MessageOrigin::Channel { chat, .. } => chat.as_ref(),
            MessageOrigin::Chat { sender_chat, .. } => sender_chat.as_ref(),
            _ => None,
        }
    }

    /// pyrofork's deprecated `Message.forward_from_message_id`: the post's
    /// id of a channel origin.
    #[deprecated(note = "use `forward_origin`'s `message_id`")]
    pub fn forward_from_message_id(&self) -> Option<i32> {
        match self.forward_origin.as_deref()? {
            MessageOrigin::Channel { message_id, .. } => Some(*message_id),
            _ => None,
        }
    }

    /// pyrofork's deprecated `Message.forward_signature`: the author's
    /// signature of a chat or channel origin.
    #[deprecated(note = "use `forward_origin`'s `author_signature`")]
    pub fn forward_signature(&self) -> Option<&str> {
        match self.forward_origin.as_deref()? {
            MessageOrigin::Chat {
                author_signature, ..
            }
            | MessageOrigin::Channel {
                author_signature, ..
            } => author_signature.as_deref(),
            _ => None,
        }
    }

    /// pyrofork's deprecated `Message.forward_date`: the date of the
    /// forward's origin (unix time).
    #[deprecated(note = "use `forward_origin`'s `date`")]
    pub fn forward_date(&self) -> Option<i32> {
        Some(match self.forward_origin.as_deref()? {
            MessageOrigin::User { date, .. }
            | MessageOrigin::HiddenUser { date, .. }
            | MessageOrigin::Chat { date, .. }
            | MessageOrigin::Channel { date, .. }
            | MessageOrigin::Import { date, .. } => *date,
        })
    }

    /// The messages of the message's album (pyrofork
    /// `Message.get_media_group`).
    pub async fn get_media_group(&self, client: &Client) -> Result<Vec<Message>, ClientError> {
        client.get_media_group(self.bound_chat()?, self.id).await
    }

    /// Edits the message's text (pyrofork `Message.edit_text`, alias
    /// `edit`), through the message's business connection unless the
    /// options give one.
    pub async fn edit_text(
        &self,
        client: &Client,
        text: &str,
        mut options: SendOptions,
    ) -> Result<Message, ClientError> {
        let chat = self.bound_chat()?;
        self.edit_business(&mut options.business_connection_id);
        client.edit_message_text(chat, self.id, text, options).await
    }

    /// pyrofork `Message.edit`: [`Message::edit_text`].
    pub async fn edit(
        &self,
        client: &Client,
        text: &str,
        options: SendOptions,
    ) -> Result<Message, ClientError> {
        self.edit_text(client, text, options).await
    }

    /// Edits the message's caption (pyrofork `Message.edit_caption`).
    pub async fn edit_caption(
        &self,
        client: &Client,
        caption: &str,
        mut options: SendOptions,
    ) -> Result<Message, ClientError> {
        let chat = self.bound_chat()?;
        self.edit_business(&mut options.business_connection_id);
        client
            .edit_message_caption(chat, self.id, caption, options)
            .await
    }

    /// Replaces the message's media (pyrofork `Message.edit_media`).
    pub async fn edit_media(
        &self,
        client: &Client,
        media: impl Into<InputMedia>,
        mut options: EditMessageMediaOptions,
    ) -> Result<Message, ClientError> {
        let chat = self.bound_chat()?;
        self.edit_business(&mut options.business_connection_id);
        client
            .edit_message_media(chat, self.id, media, options)
            .await
    }

    /// Replaces the message's inline keyboard (pyrofork
    /// `Message.edit_reply_markup`).
    pub async fn edit_reply_markup(
        &self,
        client: &Client,
        reply_markup: Option<InlineKeyboardMarkup>,
        business_connection_id: Option<&str>,
    ) -> Result<Option<Message>, ClientError> {
        let chat = self.bound_chat()?;
        let business = business_connection_id.or(self.business_connection_id.as_deref());
        client
            .edit_message_reply_markup(chat, self.id, reply_markup, business)
            .await
    }

    /// Forwards the message (pyrofork `Message.forward`; the messages sent,
    /// always a `Vec` as forward_messages', D46).
    pub async fn forward(
        &self,
        client: &Client,
        chat: impl Into<PeerRef>,
        options: ForwardOptions,
    ) -> Result<Vec<Message>, ClientError> {
        client
            .forward_messages(chat, self.bound_chat()?, vec![self.id], options)
            .await
    }

    /// Deletes the message (pyrofork `Message.delete`; pyrofork's default
    /// `revoke` is true): the number of messages deleted.
    pub async fn delete(&self, client: &Client, revoke: bool) -> Result<i32, ClientError> {
        client
            .delete_messages(self.bound_chat()?, vec![self.id], revoke)
            .await
    }

    /// Reacts to the message, an empty `emoji` retracting the reaction
    /// (pyrofork `Message.react`, whose `add_to_recent` is never sent).
    pub async fn react(
        &self,
        client: &Client,
        emoji: &str,
        big: bool,
    ) -> Result<Option<crate::types::MessageReactions>, ClientError> {
        let options = SendReactionOptions {
            message_id: Some(self.id),
            emoji: if emoji.is_empty() {
                Vec::new()
            } else {
                vec![ReactionEmoji::Emoji(emoji.to_string())]
            },
            big,
            ..SendReactionOptions::default()
        };
        client.send_reaction(self.bound_chat()?, options).await
    }

    /// Retracts the account's vote in the message's poll (pyrofork
    /// `Message.retract_vote`).
    pub async fn retract_vote(&self, client: &Client) -> Result<Poll, ClientError> {
        client.retract_vote(self.bound_chat()?, self.id).await
    }

    /// Downloads the message's media (pyrofork `Message.download`).
    pub async fn download(
        &self,
        client: &Client,
        file_name: impl AsRef<std::path::Path>,
        options: DownloadOptions,
    ) -> Result<std::path::PathBuf, ClientError> {
        client.download_media(self, file_name, options).await
    }

    /// Votes in the message's poll (pyrofork `Message.vote`).
    pub async fn vote(&self, client: &Client, options: &[usize]) -> Result<Poll, ClientError> {
        client.vote_poll(self.bound_chat()?, self.id, options).await
    }

    /// Pins the message (pyrofork `Message.pin`; no business connection, as
    /// pyrofork's): the service message, when there is one.
    pub async fn pin(
        &self,
        client: &Client,
        disable_notification: bool,
        both_sides: bool,
    ) -> Result<Option<Message>, ClientError> {
        client
            .pin_chat_message(
                self.bound_chat()?,
                self.id,
                disable_notification,
                both_sides,
                None,
            )
            .await
    }

    /// Unpins the message (pyrofork `Message.unpin`).
    pub async fn unpin(&self, client: &Client) -> Result<bool, ClientError> {
        client
            .unpin_chat_message(self.bound_chat()?, self.id, None)
            .await
    }

    /// Transcribes the message's voice or video note (pyrofork
    /// `Message.transcribe`).
    pub async fn transcribe(&self, client: &Client) -> Result<TranscribedAudio, ClientError> {
        client.transcribe_audio(self.bound_chat()?, self.id).await
    }

    /// Translates the message's text (pyrofork `Message.translate`; always a
    /// `Vec`, as translate_message_text's).
    pub async fn translate(
        &self,
        client: &Client,
        to_language_code: &str,
        tone: Option<&str>,
    ) -> Result<Vec<TranslatedText>, ClientError> {
        let options = TranslateTextOptions {
            chat_id: Some(self.bound_chat()?),
            message_ids: Some(vec![self.id]),
            tone: tone.map(Into::into),
            ..TranslateTextOptions::default()
        };
        client
            .translate_message_text(to_language_code, options)
            .await
    }

    /// Summarizes the message (pyrofork `Message.summarize`).
    pub async fn summarize(
        &self,
        client: &Client,
        translate_to_language_code: Option<&str>,
        tone: Option<&str>,
    ) -> Result<FormattedText, ClientError> {
        client
            .summarize_message(
                self.bound_chat()?,
                self.id,
                translate_to_language_code,
                tone,
            )
            .await
    }
}
