//! pyrofork `Message`'s reply methods (D172): `reply_text` (alias
//! `reply`), `reply_animation`, `reply_audio`, `reply_cached_media`,
//! `reply_chat_action`, `reply_contact`, `reply_document`, `reply_game`,
//! `reply_inline_bot_result`, `reply_location`, `reply_media_group`,
//! `reply_photo`, `reply_poll`, `reply_sticker`, `reply_venue`,
//! `reply_video`, `reply_video_note`, `reply_voice` and `reply_web_page`.

use crate::methods::bots::{SendGameOptions, SendInlineBotResultOptions};
use crate::methods::input_media::SendMediaGroupOptions;
use crate::methods::media::{
    AnimationAttributes, AudioAttributes, DocumentAttributes, InputFile, SendMediaOptions,
    StickerAttributes, VideoAttributes, VideoNoteAttributes, VoiceAttributes,
};
use crate::methods::media_misc::{ContactAttributes, LocationAttributes, VenueAttributes};
use crate::methods::polls::SendPollOptions;
use crate::methods::web_page::SendWebPageOptions;
use crate::types::{ChatAction, ChatType, InputMedia, InputPollOption, Message};
use crate::{Client, ClientError, PeerRef, SendChatActionOptions, SendOptions};

/// How a message is replied to (pyrofork's `quote` and `reply_in_chat_id`
/// of `Message`'s reply methods).
#[derive(Debug, Clone, Default)]
pub struct MessageReply {
    /// Reply to the message (a reply to `reply_to_message_id` of the
    /// options if they have one); `None`: in all chats but private ones
    /// (pyrofork's `self.chat.type != ChatType.PRIVATE`, so in a bot's
    /// chat too).
    pub quote: Option<bool>,
    /// Send to this chat instead, replying to the message in its own chat.
    pub reply_in_chat_id: Option<PeerRef>,
}

impl From<bool> for MessageReply {
    fn from(quote: bool) -> MessageReply {
        MessageReply {
            quote: Some(quote),
            reply_in_chat_id: None,
        }
    }
}

/// What a reply fills in: where it is sent, the message it replies to, the
/// thread and the replied message's chat.
struct ReplyTo {
    chat: PeerRef,
    reply_to_message_id: Option<i32>,
    message_thread_id: Option<i32>,
    reply_to_chat_id: Option<PeerRef>,
}

/// Fills the reply fields of `$options` from `$to`, keeping a thread the
/// options give when the message has none.
macro_rules! fill {
    ($options:ident, $to:ident) => {
        $options.reply_to_message_id = $to.reply_to_message_id;
        if $to.message_thread_id.is_some() {
            $options.message_thread_id = $to.message_thread_id;
        }
        if $to.reply_to_chat_id.is_some() {
            $options.reply_to_chat_id = $to.reply_to_chat_id;
        }
    };
}

impl Message {
    /// The id of the message's chat.
    fn chat_id(&self) -> Result<i64, ClientError> {
        self.chat
            .as_ref()
            .map(|c| c.id)
            .ok_or(ClientError::InvalidArgument("the message has no chat"))
    }

    /// pyrofork's reply preamble: `quote` defaults to the chat not being
    /// private, a quote replies to the message, the thread is the
    /// message's, and `reply_in_chat_id` sends elsewhere replying to the
    /// message's chat.
    fn reply_to(
        &self,
        reply: MessageReply,
        reply_to_message_id: Option<i32>,
    ) -> Result<ReplyTo, ClientError> {
        let chat_id = self.chat_id()?;
        let quote = reply.quote.unwrap_or_else(|| {
            self.chat
                .as_ref()
                .is_some_and(|c| c.kind != ChatType::Private)
        });
        let reply_to_message_id = match reply_to_message_id {
            None if quote => Some(self.id),
            other => other,
        };
        let (chat, reply_to_chat_id) = match reply.reply_in_chat_id {
            Some(other) => (other, Some(PeerRef::Id(chat_id))),
            None => (PeerRef::Id(chat_id), None),
        };
        Ok(ReplyTo {
            chat,
            reply_to_message_id,
            message_thread_id: self.message_thread_id.filter(|&t| t != 0),
            reply_to_chat_id,
        })
    }

    /// pyrofork: the message's business connection when none is given.
    fn business_connection(&self, given: &mut Option<String>) {
        if given.is_none() {
            *given = self
                .business_connection_id
                .clone()
                .filter(|c| !c.is_empty());
        }
    }

    /// Replies with a text (pyrofork `Message.reply_text`, alias `reply`).
    pub async fn reply_text(
        &self,
        client: &Client,
        text: &str,
        reply: impl Into<MessageReply>,
        mut options: SendOptions,
    ) -> Result<Message, ClientError> {
        let to = self.reply_to(reply.into(), options.reply_to_message_id)?;
        self.business_connection(&mut options.business_connection_id);
        let chat = to.chat.clone();
        fill!(options, to);
        client.send_message(chat, text, options).await
    }

    /// pyrofork `Message.reply`: [`Message::reply_text`].
    pub async fn reply(
        &self,
        client: &Client,
        text: &str,
        reply: impl Into<MessageReply>,
        options: SendOptions,
    ) -> Result<Message, ClientError> {
        self.reply_text(client, text, reply, options).await
    }

    /// The reply fields of media options, with the message's business
    /// connection unless `keep_business` is false (pyrofork's
    /// `reply_cached_media` doesn't take it).
    fn media_reply(
        &self,
        reply: MessageReply,
        options: &mut SendMediaOptions,
        keep_business: bool,
    ) -> Result<PeerRef, ClientError> {
        let to = self.reply_to(reply, options.reply_to_message_id)?;
        if keep_business {
            self.business_connection(&mut options.business_connection_id);
        }
        let chat = to.chat.clone();
        fill!(options, to);
        Ok(chat)
    }

    /// Replies with an animation (pyrofork `Message.reply_animation`).
    pub async fn reply_animation(
        &self,
        client: &Client,
        animation: InputFile,
        attributes: AnimationAttributes,
        reply: impl Into<MessageReply>,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let chat = self.media_reply(reply.into(), &mut options, true)?;
        client
            .send_animation(chat, animation, attributes, options)
            .await
    }

    /// Replies with an audio file (pyrofork `Message.reply_audio`).
    pub async fn reply_audio(
        &self,
        client: &Client,
        audio: InputFile,
        attributes: AudioAttributes,
        reply: impl Into<MessageReply>,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let chat = self.media_reply(reply.into(), &mut options, true)?;
        client.send_audio(chat, audio, attributes, options).await
    }

    /// Replies with a file already on Telegram (pyrofork
    /// `Message.reply_cached_media`: the message's business connection
    /// isn't used).
    pub async fn reply_cached_media(
        &self,
        client: &Client,
        file_id: &str,
        reply: impl Into<MessageReply>,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let chat = self.media_reply(reply.into(), &mut options, false)?;
        client.send_cached_media(chat, file_id, options).await
    }

    /// Tells the message's chat what the account is doing (pyrofork
    /// `Message.reply_chat_action`).
    pub async fn reply_chat_action(
        &self,
        client: &Client,
        action: ChatAction,
        mut options: SendChatActionOptions,
    ) -> Result<bool, ClientError> {
        let chat = self.chat_id()?;
        self.business_connection(&mut options.business_connection_id);
        client.send_chat_action(chat, action, options).await
    }

    /// Replies with a contact (pyrofork `Message.reply_contact`).
    pub async fn reply_contact(
        &self,
        client: &Client,
        phone_number: &str,
        first_name: &str,
        attributes: ContactAttributes,
        reply: impl Into<MessageReply>,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let chat = self.media_reply(reply.into(), &mut options, true)?;
        client
            .send_contact(chat, phone_number, first_name, attributes, options)
            .await
    }

    /// Replies with a document (pyrofork `Message.reply_document`).
    pub async fn reply_document(
        &self,
        client: &Client,
        document: InputFile,
        attributes: DocumentAttributes,
        reply: impl Into<MessageReply>,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let chat = self.media_reply(reply.into(), &mut options, true)?;
        client
            .send_document(chat, document, attributes, options)
            .await
    }

    /// Replies with a game of the bot (pyrofork `Message.reply_game`: in
    /// the message's chat).
    pub async fn reply_game(
        &self,
        client: &Client,
        game_short_name: &str,
        quote: Option<bool>,
        mut options: SendGameOptions,
    ) -> Result<Option<Message>, ClientError> {
        let reply = MessageReply {
            quote,
            reply_in_chat_id: None,
        };
        let to = self.reply_to(reply, options.reply_to_message_id)?;
        self.business_connection(&mut options.business_connection_id);
        let chat = to.chat.clone();
        fill!(options, to);
        client.send_game(chat, game_short_name, options).await
    }

    /// Replies with a result of an inline bot's answer (pyrofork
    /// `Message.reply_inline_bot_result`: in the message's chat).
    pub async fn reply_inline_bot_result(
        &self,
        client: &Client,
        query_id: i64,
        result_id: &str,
        quote: Option<bool>,
        mut options: SendInlineBotResultOptions,
    ) -> Result<Option<Message>, ClientError> {
        let reply = MessageReply {
            quote,
            reply_in_chat_id: None,
        };
        let to = self.reply_to(reply, options.reply_to_message_id)?;
        let chat = to.chat.clone();
        fill!(options, to);
        client
            .send_inline_bot_result(chat, query_id, result_id, options)
            .await
    }

    /// Replies with a location (pyrofork `Message.reply_location`).
    pub async fn reply_location(
        &self,
        client: &Client,
        latitude: f64,
        longitude: f64,
        attributes: LocationAttributes,
        reply: impl Into<MessageReply>,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let chat = self.media_reply(reply.into(), &mut options, true)?;
        client
            .send_location(chat, latitude, longitude, attributes, options)
            .await
    }

    /// Replies with an album (pyrofork `Message.reply_media_group`).
    pub async fn reply_media_group(
        &self,
        client: &Client,
        media: Vec<InputMedia>,
        reply: impl Into<MessageReply>,
        mut options: SendMediaGroupOptions,
    ) -> Result<Vec<Message>, ClientError> {
        let to = self.reply_to(reply.into(), options.reply_to_message_id)?;
        self.business_connection(&mut options.business_connection_id);
        let chat = to.chat.clone();
        fill!(options, to);
        client.send_media_group(chat, media, options).await
    }

    /// Replies with a photo (pyrofork `Message.reply_photo`).
    pub async fn reply_photo(
        &self,
        client: &Client,
        photo: InputFile,
        reply: impl Into<MessageReply>,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let chat = self.media_reply(reply.into(), &mut options, true)?;
        client.send_photo(chat, photo, options).await
    }

    /// Replies with a poll (pyrofork `Message.reply_poll`).
    pub async fn reply_poll(
        &self,
        client: &Client,
        question: &str,
        poll_options: Vec<InputPollOption>,
        reply: impl Into<MessageReply>,
        mut options: SendPollOptions,
    ) -> Result<Message, ClientError> {
        let to = self.reply_to(reply.into(), options.reply_to_message_id)?;
        self.business_connection(&mut options.business_connection_id);
        let chat = to.chat.clone();
        fill!(options, to);
        client
            .send_poll(chat, question, poll_options, options)
            .await
    }

    /// Replies with a sticker (pyrofork `Message.reply_sticker`).
    pub async fn reply_sticker(
        &self,
        client: &Client,
        sticker: InputFile,
        attributes: StickerAttributes,
        reply: impl Into<MessageReply>,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let chat = self.media_reply(reply.into(), &mut options, true)?;
        client
            .send_sticker(chat, sticker, attributes, options)
            .await
    }

    /// Replies with a venue (pyrofork `Message.reply_venue`).
    pub async fn reply_venue(
        &self,
        client: &Client,
        latitude: f64,
        longitude: f64,
        venue: VenueAttributes,
        reply: impl Into<MessageReply>,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let chat = self.media_reply(reply.into(), &mut options, true)?;
        client
            .send_venue(chat, latitude, longitude, venue, options)
            .await
    }

    /// Replies with a video (pyrofork `Message.reply_video`).
    pub async fn reply_video(
        &self,
        client: &Client,
        video: InputFile,
        attributes: VideoAttributes,
        reply: impl Into<MessageReply>,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let chat = self.media_reply(reply.into(), &mut options, true)?;
        client.send_video(chat, video, attributes, options).await
    }

    /// Replies with a video note (pyrofork `Message.reply_video_note`).
    pub async fn reply_video_note(
        &self,
        client: &Client,
        video_note: InputFile,
        attributes: VideoNoteAttributes,
        reply: impl Into<MessageReply>,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let chat = self.media_reply(reply.into(), &mut options, true)?;
        client
            .send_video_note(chat, video_note, attributes, options)
            .await
    }

    /// Replies with a voice note (pyrofork `Message.reply_voice`).
    pub async fn reply_voice(
        &self,
        client: &Client,
        voice: InputFile,
        attributes: VoiceAttributes,
        reply: impl Into<MessageReply>,
        mut options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let chat = self.media_reply(reply.into(), &mut options, true)?;
        client.send_voice(chat, voice, attributes, options).await
    }

    /// Replies with a link preview (pyrofork `Message.reply_web_page`).
    pub async fn reply_web_page(
        &self,
        client: &Client,
        url: Option<&str>,
        text: &str,
        reply: impl Into<MessageReply>,
        mut options: SendWebPageOptions,
    ) -> Result<Option<Message>, ClientError> {
        let to = self.reply_to(reply.into(), options.reply_to_message_id)?;
        self.business_connection(&mut options.business_connection_id);
        let chat = to.chat.clone();
        fill!(options, to);
        client.send_web_page(chat, url, text, options).await
    }
}
