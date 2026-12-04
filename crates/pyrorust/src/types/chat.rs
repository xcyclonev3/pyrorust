//! Chats (pyrofork `types.Chat` and `enums.ChatType`, the fields the client core uses).

use std::collections::HashMap;

use pyrorust_tl::enums;

use crate::types::User;
use crate::utils::get_channel_id;

/// The kind of a chat (pyrofork `enums.ChatType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ChatType {
    /// A private chat with a user.
    Private,
    /// A private chat with a bot.
    Bot,
    /// A basic group (or a channel that is neither broadcast nor megagroup).
    Group,
    /// A supergroup.
    Supergroup,
    /// A broadcast channel.
    Channel,
    /// A supergroup with topics.
    Forum,
    /// The direct messages of a channel.
    Monoforum,
    /// A community: a group of supergroups, channels and chats with bots.
    Community,
}

/// pyrofork `_parse_channel_chat`: the type of a channel, in its order.
fn channel_type(c: &pyrorust_tl::types::Channel) -> ChatType {
    if c.monoforum {
        ChatType::Monoforum
    } else if c.forum {
        ChatType::Forum
    } else if c.megagroup {
        ChatType::Supergroup
    } else if c.broadcast {
        ChatType::Channel
    } else {
        ChatType::Group
    }
}

/// A chat: a private chat, a group, a supergroup or a channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    /// Bot API style id (users > 0, groups < 0, channels < -10^12).
    pub id: i64,
    /// Kind.
    pub kind: ChatType,
    /// Title, for groups and channels.
    pub title: Option<String>,
    /// Username, for users, supergroups and channels.
    pub username: Option<String>,
    /// First name, for private chats.
    pub first_name: Option<String>,
    /// Last name, for private chats.
    pub last_name: Option<String>,
    /// Verified by Telegram.
    pub is_verified: bool,
    /// Flagged as scam.
    pub is_scam: bool,
}

impl Chat {
    /// The private chat with a user.
    pub fn from_user(user: &User) -> Chat {
        Chat {
            id: user.id,
            kind: if user.is_bot {
                ChatType::Bot
            } else {
                ChatType::Private
            },
            title: None,
            username: user.username.clone(),
            first_name: user.first_name.clone(),
            last_name: user.last_name.clone(),
            is_verified: user.is_verified,
            is_scam: user.is_scam,
        }
    }

    /// Parses a raw chat or channel.
    pub fn from_raw(chat: &enums::Chat) -> Option<Chat> {
        Some(match chat {
            enums::Chat::Chat(c) => Chat {
                id: -c.id,
                kind: ChatType::Group,
                title: Some(c.title.clone()),
                username: None,
                first_name: None,
                last_name: None,
                is_verified: false,
                is_scam: false,
            },
            enums::Chat::ChatForbidden(c) => Chat {
                id: -c.id,
                kind: ChatType::Group,
                title: Some(c.title.clone()),
                username: None,
                first_name: None,
                last_name: None,
                is_verified: false,
                is_scam: false,
            },
            enums::Chat::Channel(c) => Chat {
                id: get_channel_id(c.id),
                kind: channel_type(c),
                title: Some(c.title.clone()),
                username: c.username.clone(),
                first_name: None,
                last_name: None,
                is_verified: c.verified,
                is_scam: c.scam,
            },
            enums::Chat::ChannelForbidden(c) => Chat {
                id: get_channel_id(c.id),
                kind: if c.monoforum {
                    ChatType::Monoforum
                } else if c.megagroup {
                    ChatType::Supergroup
                } else if c.broadcast {
                    ChatType::Channel
                } else {
                    ChatType::Group
                },
                title: Some(c.title.clone()),
                username: None,
                first_name: None,
                last_name: None,
                is_verified: false,
                is_scam: false,
            },
            enums::Chat::Community(c) => Chat {
                id: get_channel_id(c.id),
                kind: ChatType::Community,
                title: Some(c.title.clone()),
                username: None,
                first_name: None,
                last_name: None,
                is_verified: false,
                is_scam: false,
            },
            enums::Chat::CommunityForbidden(c) => Chat {
                id: get_channel_id(c.id),
                kind: ChatType::Community,
                title: Some(c.title.clone()),
                username: None,
                first_name: None,
                last_name: None,
                is_verified: false,
                is_scam: false,
            },
            enums::Chat::ChatEmpty(_) => return None,
        })
    }

    /// A chat with only an id and the most likely type (pyrofork `_parse_peer`
    /// with `fallback=True`, for peers that came without their chat).
    pub fn minimal(peer: &enums::Peer) -> Chat {
        let (id, kind) = match peer {
            enums::Peer::PeerUser(p) => (p.user_id, ChatType::Private),
            enums::Peer::PeerChat(p) => (-p.chat_id, ChatType::Group),
            enums::Peer::PeerChannel(p) => (get_channel_id(p.channel_id), ChatType::Supergroup),
        };
        Chat {
            id,
            kind,
            title: None,
            username: None,
            first_name: None,
            last_name: None,
            is_verified: false,
            is_scam: false,
        }
    }

    /// The chat of a peer, from the users and chats that came with it.
    pub fn from_peer(
        peer: &enums::Peer,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Option<Chat> {
        match peer {
            enums::Peer::PeerUser(p) => users
                .get(&p.user_id)
                .and_then(User::from_raw)
                .map(|u| Chat::from_user(&u)),
            enums::Peer::PeerChat(p) => chats.get(&p.chat_id).and_then(Chat::from_raw),
            enums::Peer::PeerChannel(p) => chats.get(&p.channel_id).and_then(Chat::from_raw),
        }
    }
}
