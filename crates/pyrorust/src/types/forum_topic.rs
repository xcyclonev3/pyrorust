//! Forum topics (pyrofork `types/user_and_chats/forum_topic.py`,
//! `forum_topic_deleted.py`, `peer_user.py` and `peer_channel.py`).

use pyrorust_tl::enums;

use crate::types::DraftMessage;

/// A user or chat a forum topic refers to (pyrofork `PeerUser` and
/// `PeerChannel`; a basic group, which pyrofork can't read, is `Chat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Peer {
    /// A user (pyrofork `PeerUser`).
    User {
        /// The user's id.
        user_id: i64,
    },
    /// A basic group.
    Chat {
        /// The group's id.
        chat_id: i64,
    },
    /// A supergroup or channel (pyrofork `PeerChannel`).
    Channel {
        /// The channel's id (without the -100 prefix).
        channel_id: i64,
    },
}

impl Peer {
    /// pyrofork `PeerUser._parse` / `PeerChannel._parse`.
    pub fn from_raw(peer: &enums::Peer) -> Self {
        match peer {
            enums::Peer::PeerUser(p) => Peer::User { user_id: p.user_id },
            enums::Peer::PeerChat(p) => Peer::Chat { chat_id: p.chat_id },
            enums::Peer::PeerChannel(p) => Peer::Channel {
                channel_id: p.channel_id,
            },
        }
    }
}

/// A topic of a forum (pyrofork `ForumTopic`; a deleted topic, pyrofork's
/// `ForumTopicDeleted`, has only its id and `is_deleted`, D87).
#[derive(Debug, Clone, PartialEq)]
pub struct ForumTopic {
    /// Its id (the id of the message that created it).
    pub id: i32,
    /// When it was created (unix time).
    pub date: i32,
    /// Its title.
    pub title: String,
    /// The color of its icon (RGB).
    pub icon_color: i32,
    /// Its last message.
    pub top_message: i32,
    /// The last message read by the account.
    pub read_inbox_max_id: i32,
    /// The last message of the account read by the others.
    pub read_outbox_max_id: i32,
    /// Its unread messages.
    pub unread_count: i32,
    /// Its unread mentions.
    pub unread_mentions_count: i32,
    /// Its unread reactions.
    pub unread_reactions_count: i32,
    /// Who created it.
    pub from_id: Option<Peer>,
    /// Created by the account.
    pub my: bool,
    /// Closed.
    pub closed: bool,
    /// Pinned.
    pub pinned: bool,
    /// Read with a short view of the topic only.
    pub short: bool,
    /// The custom emoji of its icon.
    pub icon_emoji_id: Option<i64>,
    /// Its unread poll votes.
    pub unread_poll_votes_count: i32,
    /// The draft of the account in it.
    pub draft: Option<DraftMessage>,
    /// It was deleted (pyrofork `ForumTopicDeleted`): only `id` is set.
    pub is_deleted: bool,
}

impl ForumTopic {
    /// pyrofork `ForumTopic._parse` (and `ForumTopicDeleted._parse`).
    pub fn from_raw(topic: &enums::ForumTopic) -> Self {
        match topic {
            enums::ForumTopic::ForumTopicDeleted(t) => ForumTopic {
                id: t.id,
                date: 0,
                title: String::new(),
                icon_color: 0,
                top_message: 0,
                read_inbox_max_id: 0,
                read_outbox_max_id: 0,
                unread_count: 0,
                unread_mentions_count: 0,
                unread_reactions_count: 0,
                from_id: None,
                my: false,
                closed: false,
                pinned: false,
                short: false,
                icon_emoji_id: None,
                unread_poll_votes_count: 0,
                draft: None,
                is_deleted: true,
            },
            enums::ForumTopic::ForumTopic(t) => ForumTopic {
                id: t.id,
                date: t.date,
                title: t.title.clone(),
                icon_color: t.icon_color,
                top_message: t.top_message,
                read_inbox_max_id: t.read_inbox_max_id,
                read_outbox_max_id: t.read_outbox_max_id,
                unread_count: t.unread_count,
                unread_mentions_count: t.unread_mentions_count,
                unread_reactions_count: t.unread_reactions_count,
                from_id: Some(Peer::from_raw(&t.from_id)),
                my: t.my,
                closed: t.closed,
                pinned: t.pinned,
                short: t.short,
                icon_emoji_id: t.icon_emoji_id,
                unread_poll_votes_count: t.unread_poll_votes_count,
                draft: t.draft.as_ref().and_then(DraftMessage::from_raw),
                is_deleted: false,
            },
        }
    }
}

/// A topic just created (pyrofork `ForumTopicCreated`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForumTopicCreated {
    /// Its id (the id of the message that created it).
    pub id: i32,
    /// Its title.
    pub title: Option<String>,
    /// The color of its icon (RGB).
    pub icon_color: Option<i32>,
    /// The custom emoji of its icon.
    pub custom_emoji_id: Option<i64>,
}

impl ForumTopicCreated {
    /// pyrofork `ForumTopicCreated._parse`: the message's id and its
    /// "topic created" action's fields (none without that action).
    pub fn from_raw(message: &enums::Message) -> Self {
        let (id, action) = match message {
            enums::Message::Message(m) => (m.id, None),
            enums::Message::MessageService(m) => (m.id, Some(&m.action)),
            enums::Message::MessageEmpty(m) => (m.id, None),
        };
        match action {
            Some(enums::MessageAction::MessageActionTopicCreate(a)) => ForumTopicCreated {
                id,
                title: Some(a.title.clone()),
                icon_color: Some(a.icon_color),
                custom_emoji_id: a.icon_emoji_id,
            },
            _ => ForumTopicCreated {
                id,
                ..ForumTopicCreated::default()
            },
        }
    }
}

/// A topic was edited (pyrofork `ForumTopicEdited`): what changed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ForumTopicEdited {
    /// Its new title.
    pub title: Option<String>,
    /// Never set: the action has no color (as pyrofork's).
    pub icon_color: Option<i32>,
    /// Its new custom emoji icon.
    pub custom_emoji_id: Option<i64>,
    /// Whether it is closed now.
    pub is_closed: Option<bool>,
    /// Whether it is hidden now.
    pub is_hidden: Option<bool>,
}

impl ForumTopicEdited {
    /// pyrofork `ForumTopicEdited._parse`.
    pub fn from_raw(action: &pyrorust_tl::types::MessageActionTopicEdit) -> Self {
        ForumTopicEdited {
            title: action.title.clone(),
            icon_color: None,
            custom_emoji_id: action.icon_emoji_id,
            is_closed: action.closed,
            is_hidden: action.hidden,
        }
    }
}
