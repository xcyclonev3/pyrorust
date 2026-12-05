//! Reactions to messages (pyrofork `types/messages_and_media/reaction.py`,
//! `message_reactions.py`, `message_reactor.py` and
//! `enums/reaction_type.py`).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{Chat, User};

/// The kind of a reaction (pyrofork `enums.ReactionType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ReactionType {
    /// An emoji.
    Emoji,
    /// A custom emoji.
    CustomEmoji,
    /// A paid reaction (stars).
    Paid,
}

/// A reaction, with how many reacted so when it is counted (pyrofork
/// `Reaction`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reaction {
    /// Its kind.
    pub kind: ReactionType,
    /// The emoji, for emoji reactions.
    pub emoji: Option<String>,
    /// The custom emoji's id, for custom emoji reactions.
    pub custom_emoji_id: Option<i64>,
    /// How many reacted so.
    pub count: Option<i32>,
    /// Where the account's reaction is in its order of reactions, if it
    /// reacted so.
    pub chosen_order: Option<i32>,
}

impl Reaction {
    /// pyrofork `Reaction._parse`: `None` for no reaction.
    pub fn from_raw(reaction: &enums::Reaction) -> Option<Reaction> {
        let (kind, emoji, custom_emoji_id) = match reaction {
            enums::Reaction::ReactionEmoji(r) => {
                (ReactionType::Emoji, Some(r.emoticon.clone()), None)
            }
            enums::Reaction::ReactionCustomEmoji(r) => {
                (ReactionType::CustomEmoji, None, Some(r.document_id))
            }
            enums::Reaction::ReactionPaid => (ReactionType::Paid, None, None),
            enums::Reaction::ReactionEmpty => return None,
        };
        Some(Reaction {
            kind,
            emoji,
            custom_emoji_id,
            count: None,
            chosen_order: None,
        })
    }

    /// pyrofork `Reaction._parse_count`: the reaction with its count
    /// (`None` for no reaction, where pyrofork fails).
    pub fn from_count(count: &enums::ReactionCount) -> Option<Reaction> {
        let enums::ReactionCount::ReactionCount(c) = count;
        Reaction::from_raw(&c.reaction).map(|r| Reaction {
            count: Some(c.count),
            chosen_order: c.chosen_order,
            ..r
        })
    }
}

/// One of the top senders of paid reactions to a message (pyrofork
/// `MessageReactor`).
#[derive(Debug, Clone, PartialEq)]
pub struct MessageReactor {
    /// How many stars it sent.
    pub amount: i32,
    /// One of the top senders.
    pub is_top: bool,
    /// The account.
    pub is_my: bool,
    /// Anonymous: no sender is given.
    pub is_anonymous: bool,
    /// The user who sent them.
    pub from_user: Option<User>,
    /// The channel that sent them.
    pub sender_chat: Option<Chat>,
}

impl MessageReactor {
    /// pyrofork `MessageReactor._parse`.
    pub fn from_raw(
        reactor: &enums::MessageReactor,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> MessageReactor {
        let enums::MessageReactor::MessageReactor(r) = reactor;
        let (mut from_user, mut sender_chat) = (None, None);
        if !r.anonymous {
            match &r.peer_id {
                Some(enums::Peer::PeerUser(p)) => {
                    from_user = users.get(&p.user_id).and_then(User::from_raw);
                }
                Some(enums::Peer::PeerChannel(p)) => {
                    sender_chat = chats.get(&p.channel_id).and_then(Chat::from_raw);
                }
                _ => {}
            }
        }
        MessageReactor {
            amount: r.count,
            is_top: r.top,
            is_my: r.my,
            is_anonymous: r.anonymous,
            from_user,
            sender_chat,
        }
    }
}

/// The reactions to a message (pyrofork `MessageReactions`).
#[derive(Debug, Clone, PartialEq)]
pub struct MessageReactions {
    /// The reactions, with their counts.
    pub reactions: Vec<Reaction>,
    /// The top senders of paid reactions.
    pub top_reactors: Vec<MessageReactor>,
}

impl MessageReactions {
    /// pyrofork `MessageReactions._parse`.
    pub fn from_raw(
        reactions: &enums::MessageReactions,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> MessageReactions {
        let enums::MessageReactions::MessageReactions(r) = reactions;
        MessageReactions {
            reactions: r.results.iter().filter_map(Reaction::from_count).collect(),
            top_reactors: r
                .top_reactors
                .iter()
                .flatten()
                .map(|t| MessageReactor::from_raw(t, users, chats))
                .collect(),
        }
    }
}

/// A reaction to send (pyrofork's `emoji` of `send_reaction`: a str or an
/// int).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ReactionEmoji {
    /// An emoji.
    Emoji(String),
    /// A custom emoji, by id.
    CustomEmoji(i64),
}

impl ReactionEmoji {
    /// The reaction as Telegram takes it.
    pub fn to_raw(&self) -> enums::Reaction {
        match self {
            ReactionEmoji::Emoji(emoticon) => types::ReactionEmoji {
                emoticon: emoticon.clone(),
            }
            .into(),
            ReactionEmoji::CustomEmoji(document_id) => types::ReactionCustomEmoji {
                document_id: *document_id,
            }
            .into(),
        }
    }
}

impl From<&str> for ReactionEmoji {
    fn from(emoji: &str) -> Self {
        ReactionEmoji::Emoji(emoji.to_string())
    }
}

impl From<i64> for ReactionEmoji {
    fn from(custom_emoji_id: i64) -> Self {
        ReactionEmoji::CustomEmoji(custom_emoji_id)
    }
}
