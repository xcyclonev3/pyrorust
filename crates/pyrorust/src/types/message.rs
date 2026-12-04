//! Messages (pyrofork `types.Message`, the core fields: text, entities,
//! sender, chat, reply, edit date, media kind).

use std::collections::HashMap;

use pyrorust_tl::enums;

use crate::parser;
use crate::types::{Chat, MessageEntity, User};

/// The kind of media a message carries (pyrofork `enums.MessageMediaType`, subset).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MessageMediaType {
    /// A photo.
    Photo,
    /// A document (file, video, audio, sticker, ...).
    Document,
    /// A location.
    Location,
    /// A contact.
    Contact,
    /// A poll.
    Poll,
    /// A dice.
    Dice,
    /// A web page preview.
    WebPage,
    /// Anything else.
    Other,
}

/// A message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// Identifier in its chat.
    pub id: i32,
    /// The chat it belongs to (when known).
    pub chat: Option<Chat>,
    /// The sender, for messages sent by users.
    pub from_user: Option<User>,
    /// The sender chat, for messages sent on behalf of a chat.
    pub sender_chat: Option<Chat>,
    /// Unix time it was sent.
    pub date: i32,
    /// Unix time of its last edit.
    pub edit_date: Option<i32>,
    /// Text, for text messages.
    pub text: Option<String>,
    /// Caption, for media messages.
    pub caption: Option<String>,
    /// Entities of the text or caption.
    pub entities: Vec<MessageEntity>,
    /// Sent by the account.
    pub outgoing: bool,
    /// Mentions the account.
    pub mentioned: bool,
    /// Sent silently.
    pub silent: bool,
    /// The message it replies to.
    pub reply_to_message_id: Option<i32>,
    /// Media kind, if any.
    pub media: Option<MessageMediaType>,
    /// A service message (join, pin, ...).
    pub service: bool,
    /// An empty (deleted or unknown) message.
    pub empty: bool,
}

fn media_type(media: &enums::MessageMedia) -> Option<MessageMediaType> {
    use enums::MessageMedia as M;
    Some(match media {
        M::MessageMediaEmpty => return None,
        M::MessageMediaPhoto(_) => MessageMediaType::Photo,
        M::MessageMediaDocument(_) => MessageMediaType::Document,
        M::MessageMediaGeo(_) | M::MessageMediaGeoLive(_) | M::MessageMediaVenue(_) => {
            MessageMediaType::Location
        }
        M::MessageMediaContact(_) => MessageMediaType::Contact,
        M::MessageMediaPoll(_) => MessageMediaType::Poll,
        M::MessageMediaDice(_) => MessageMediaType::Dice,
        M::MessageMediaWebPage(_) => MessageMediaType::WebPage,
        _ => MessageMediaType::Other,
    })
}

fn reply_id(reply: &Option<enums::MessageReplyHeader>) -> Option<i32> {
    match reply {
        Some(enums::MessageReplyHeader::MessageReplyHeader(h)) => h.reply_to_msg_id,
        _ => None,
    }
}

impl Message {
    fn empty(id: i32) -> Message {
        Message {
            id,
            chat: None,
            from_user: None,
            sender_chat: None,
            date: 0,
            edit_date: None,
            text: None,
            caption: None,
            entities: Vec::new(),
            outgoing: false,
            mentioned: false,
            silent: false,
            reply_to_message_id: None,
            media: None,
            service: false,
            empty: true,
        }
    }

    /// Parses a raw message with the users and chats that came with it.
    pub fn from_raw(
        message: &enums::Message,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Message {
        match message {
            enums::Message::MessageEmpty(m) => {
                let mut out = Message::empty(m.id);
                out.chat = m
                    .peer_id
                    .as_ref()
                    .and_then(|p| Chat::from_peer(p, users, chats));
                out
            }
            enums::Message::MessageService(m) => {
                let mut out = Message::empty(m.id);
                out.empty = false;
                out.service = true;
                out.date = m.date;
                out.outgoing = m.out;
                out.chat = Chat::from_peer(&m.peer_id, users, chats);
                Self::set_sender(&mut out, m.from_id.as_ref(), &m.peer_id, users, chats);
                out.reply_to_message_id = reply_id(&m.reply_to);
                out
            }
            enums::Message::Message(m) => {
                let media = m.media.as_ref().and_then(media_type);
                let entities: Vec<MessageEntity> = m
                    .entities
                    .iter()
                    .flatten()
                    .map(MessageEntity::from_raw)
                    .collect();
                let has_caption = media.is_some() && media != Some(MessageMediaType::WebPage);
                let mut out = Message {
                    id: m.id,
                    chat: Chat::from_peer(&m.peer_id, users, chats),
                    from_user: None,
                    sender_chat: None,
                    date: m.date,
                    edit_date: m.edit_date,
                    // pyrofork: `Str(message.message) or None`: empty is None.
                    text: (!has_caption)
                        .then(|| m.message.clone())
                        .filter(|t| !t.is_empty()),
                    caption: has_caption
                        .then(|| m.message.clone())
                        .filter(|c| !c.is_empty()),
                    entities,
                    outgoing: m.out,
                    mentioned: m.mentioned,
                    silent: m.silent,
                    reply_to_message_id: reply_id(&m.reply_to),
                    media,
                    service: false,
                    empty: false,
                };
                Self::set_sender(&mut out, m.from_id.as_ref(), &m.peer_id, users, chats);
                out
            }
        }
    }

    fn set_sender(
        out: &mut Message,
        from: Option<&enums::Peer>,
        peer: &enums::Peer,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) {
        // Private chats have no from_id: the sender is the peer (or the account, for outgoing messages).
        let sender = from.unwrap_or(peer);
        match sender {
            enums::Peer::PeerUser(p) => {
                out.from_user = users.get(&p.user_id).and_then(User::from_raw)
            }
            other => out.sender_chat = Chat::from_peer(other, users, chats),
        }
    }

    /// The text or caption.
    pub fn content(&self) -> Option<&str> {
        self.text.as_deref().or(self.caption.as_deref())
    }

    /// The text or caption as HTML (pyrofork `message.text.html`).
    pub fn html(&self) -> Option<String> {
        self.content()
            .map(|t| parser::html::unparse(t, &self.entities))
    }

    /// The text or caption as Markdown (pyrofork `message.text.markdown`).
    pub fn markdown(&self) -> Option<String> {
        self.content()
            .map(|t| parser::markdown::unparse(t, &self.entities))
    }
}
