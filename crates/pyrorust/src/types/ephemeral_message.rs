//! Ephemeral messages (pyrofork
//! `types/messages_and_media/ephemeral_message.py`).

use std::collections::HashMap;

use pyrorust_tl::enums;

use crate::types::welcome_message::parse_content;
use crate::types::{
    Animation, Audio, Chat, ChatType, Contact, Document, Location, MessageEntity, MessageMediaType,
    Photo, ReplyMarkup, RichMessage, Sticker, User, Venue, Video, VideoNote, Voice, WebPagePreview,
};
use crate::utils::peer_id;

/// A message of a chat only one of its members sees (pyrofork
/// `EphemeralMessage`). Its content is read as a message's is (D84).
#[derive(Debug, Clone, PartialEq)]
pub struct EphemeralMessage {
    /// Its identifier among the chat's ephemeral messages.
    pub id: i32,
    /// The chat (with only its id and most likely type when the chat didn't
    /// come along).
    pub chat: Box<Chat>,
    /// The user who sees it (`None` for deleted messages).
    pub receiver: Option<User>,
    /// When it was sent, unix time (0 for deleted messages).
    pub date: i32,
    /// The user who sent it.
    pub from_user: Option<User>,
    /// The chat it was sent on behalf of.
    pub sender_chat: Option<Box<Chat>>,
    /// The forum topic.
    pub message_thread_id: Option<i32>,
    /// The message of the chat it replies to.
    pub reply_to_message_id: Option<i32>,
    /// The ephemeral message it replies to.
    pub reply_to_ephemeral_message_id: Option<i32>,
    /// The message of the chat it is shown under.
    pub anchor_message_id: Option<i32>,
    /// The chat instance of the callback queries of its buttons.
    pub chat_instance: Option<String>,
    /// Sent by the account.
    pub outgoing: bool,
    /// Can't be forwarded or saved.
    pub has_protected_content: bool,
    /// Text, for text messages (never empty).
    pub text: Option<String>,
    /// Caption, for media messages (never empty).
    pub caption: Option<String>,
    /// Entities of the text or caption.
    pub entities: Vec<MessageEntity>,
    /// Media kind, if any.
    pub media: Option<MessageMediaType>,
    /// The media is hidden under a spoiler.
    pub has_media_spoiler: bool,
    /// The caption or link preview is shown above the media.
    pub invert_media: bool,
    /// The photo.
    pub photo: Option<Photo>,
    /// The video.
    pub video: Option<Video>,
    /// The audio file.
    pub audio: Option<Audio>,
    /// The file.
    pub document: Option<Document>,
    /// The animation.
    pub animation: Option<Animation>,
    /// The sticker.
    pub sticker: Option<Sticker>,
    /// The voice note.
    pub voice: Option<Voice>,
    /// The video note.
    pub video_note: Option<VideoNote>,
    /// The location.
    pub location: Option<Location>,
    /// The venue.
    pub venue: Option<Venue>,
    /// The contact.
    pub contact: Option<Contact>,
    /// The link preview (D159).
    pub web_page_preview: Option<Box<WebPagePreview>>,
    /// The rich message.
    pub rich_message: Option<Box<RichMessage>>,
    /// The keyboard.
    pub reply_markup: Option<ReplyMarkup>,
}

impl EphemeralMessage {
    /// A deleted ephemeral message: its id and chat (pyrofork's
    /// `EphemeralMessage(id=..., chat=...)` of deleted messages).
    pub fn deleted(id: i32, chat: Chat) -> Self {
        EphemeralMessage {
            id,
            chat: Box::new(chat),
            receiver: None,
            date: 0,
            from_user: None,
            sender_chat: None,
            message_thread_id: None,
            reply_to_message_id: None,
            reply_to_ephemeral_message_id: None,
            anchor_message_id: None,
            chat_instance: None,
            outgoing: false,
            has_protected_content: false,
            text: None,
            caption: None,
            entities: Vec::new(),
            media: None,
            has_media_spoiler: false,
            invert_media: false,
            photo: None,
            video: None,
            audio: None,
            document: None,
            animation: None,
            sticker: None,
            voice: None,
            video_note: None,
            location: None,
            venue: None,
            contact: None,
            web_page_preview: None,
            rich_message: None,
            reply_markup: None,
        }
    }

    /// pyrofork `EphemeralMessage._parse_chat`: the chat of `peer`, or one
    /// with only its id and most likely type.
    pub fn parse_chat(
        peer: &enums::Peer,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Chat {
        Chat::from_peer(peer, users, chats).unwrap_or_else(|| {
            let kind = match peer {
                enums::Peer::PeerUser(_) => ChatType::Private,
                enums::Peer::PeerChat(_) => ChatType::Group,
                enums::Peer::PeerChannel(_) => ChatType::Supergroup,
            };
            Chat::new(peer_id(peer), kind)
        })
    }

    /// pyrofork `EphemeralMessage._parse`: `None` for the templates of
    /// welcome messages and messages without a chat (as TDLib).
    pub fn from_raw(
        message: &enums::EphemeralMessage,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Option<Self> {
        let enums::EphemeralMessage::EphemeralMessage(m) = message;
        if m.welcome_template {
            return None;
        }
        let chat_peer = m.peer_id.as_ref()?;
        let content = parse_content(
            &m.message,
            m.entities.as_deref(),
            m.media.as_ref(),
            m.rich_message.as_ref(),
            m.reply_markup.as_ref(),
            m.invert_media,
            users,
        );
        let (from_user, sender_chat) = match &m.from_id {
            enums::Peer::PeerUser(p) => (users.get(&p.user_id).and_then(User::from_raw), None),
            other => (None, Some(Box::new(Self::parse_chat(other, users, chats)))),
        };
        let (mut reply_to_message_id, mut reply_to_ephemeral_message_id) = (None, None);
        if let Some(enums::MessageReplyHeader::MessageReplyHeader(r)) = &m.reply_to {
            if let Some(id) = r.reply_to_msg_id.filter(|id| *id != 0) {
                if r.reply_to_ephemeral {
                    reply_to_ephemeral_message_id = Some(id);
                } else {
                    reply_to_message_id = Some(id);
                }
            }
        }
        let receiver = users
            .get(&m.receiver_id)
            .and_then(User::from_raw)
            .unwrap_or_else(|| User {
                id: m.receiver_id,
                ..User::default()
            });
        Some(EphemeralMessage {
            id: m.id,
            chat: Box::new(Self::parse_chat(chat_peer, users, chats)),
            receiver: Some(receiver),
            date: m.date,
            from_user,
            sender_chat,
            message_thread_id: m.top_msg_id,
            reply_to_message_id,
            reply_to_ephemeral_message_id,
            anchor_message_id: m.anchor_msg_id,
            chat_instance: m.chat_instance.map(|c| c.to_string()),
            outgoing: m.out,
            has_protected_content: m.noforwards,
            text: content.text,
            caption: content.caption,
            entities: content.entities,
            media: content.media,
            has_media_spoiler: content.has_media_spoiler,
            invert_media: content.invert_media,
            photo: content.photo,
            video: content.video,
            audio: content.audio,
            document: content.document,
            animation: content.animation,
            sticker: content.sticker,
            voice: content.voice,
            video_note: content.video_note,
            location: content.location,
            venue: content.venue,
            contact: content.contact,
            web_page_preview: content.web_page_preview,
            rich_message: content.rich_message,
            reply_markup: content.reply_markup,
        })
    }
}
