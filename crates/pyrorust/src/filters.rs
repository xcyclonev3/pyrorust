//! Update filters (port of pyrogram/filters.py, message filters).
//!
//! Filters combine with `&`, `|` and `!`. Unlike pyrofork's, they are
//! synchronous; a handler can do any async check itself. Each filter tests
//! what pyrofork's tests, through the matching Message field, media type
//! or service type.

use std::sync::Arc;

use crate::types::{
    ChatType, Message, MessageMediaType, MessageOrigin, MessageServiceType, ReplyMarkup,
};

type Check<T> = dyn Fn(&T) -> bool + Send + Sync;

/// A filter of messages (or, with another `T`, of other updates, e.g.
/// `Filter<CallbackQuery>` from [`callback`]).
pub struct Filter<T = Message>(Arc<Check<T>>);

impl<T> Clone for Filter<T> {
    fn clone(&self) -> Self {
        Filter(self.0.clone())
    }
}

impl<T> std::fmt::Debug for Filter<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Filter")
    }
}

impl<T> Filter<T> {
    /// A filter from a function.
    pub fn new(check: impl Fn(&T) -> bool + Send + Sync + 'static) -> Filter<T> {
        Filter(Arc::new(check))
    }

    /// Whether the update passes.
    pub fn check(&self, update: &T) -> bool {
        (self.0)(update)
    }
}

impl<T: 'static> std::ops::BitAnd for Filter<T> {
    type Output = Filter<T>;
    fn bitand(self, other: Filter<T>) -> Filter<T> {
        Filter::new(move |m: &T| self.check(m) && other.check(m))
    }
}

impl<T: 'static> std::ops::BitOr for Filter<T> {
    type Output = Filter<T>;
    fn bitor(self, other: Filter<T>) -> Filter<T> {
        Filter::new(move |m: &T| self.check(m) || other.check(m))
    }
}

impl<T: 'static> std::ops::Not for Filter<T> {
    type Output = Filter<T>;
    fn not(self) -> Filter<T> {
        Filter::new(move |m: &T| !self.check(m))
    }
}

/// One item of a [`PeerSet`], as pyrofork's `user` and `chat` filters keep
/// it: an id, or a name (a username without its `@`s, in lowercase; `"me"`
/// and `"self"` are `"me"`, the account).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PeerKey {
    /// A user or chat id.
    Id(i64),
    /// A username (lowercase, without `@`), or `"me"`.
    Name(String),
}

impl From<i64> for PeerKey {
    fn from(id: i64) -> PeerKey {
        PeerKey::Id(id)
    }
}

impl From<i32> for PeerKey {
    fn from(id: i32) -> PeerKey {
        PeerKey::Id(i64::from(id))
    }
}

impl From<&str> for PeerKey {
    /// pyrofork's `"me" if u in ["me", "self"] else u.lower().strip("@")`.
    fn from(name: &str) -> PeerKey {
        if name == "me" || name == "self" {
            return PeerKey::Name("me".into());
        }
        PeerKey::Name(name.to_lowercase().trim_matches('@').to_string())
    }
}

impl From<String> for PeerKey {
    fn from(name: String) -> PeerKey {
        PeerKey::from(name.as_str())
    }
}

/// A set shared by the filters made from it and changeable while they run
/// (pyrofork's `user`, `chat` and `topic` filters are sets: "use set bound
/// methods to manipulate the container").
#[derive(Debug)]
pub struct SharedSet<T>(Arc<std::sync::RwLock<std::collections::HashSet<T>>>);

impl<T> Clone for SharedSet<T> {
    fn clone(&self) -> Self {
        SharedSet(self.0.clone())
    }
}

impl<T> Default for SharedSet<T> {
    fn default() -> Self {
        SharedSet(Arc::default())
    }
}

/// The ids and names of [`user_in`] and [`chat_in`].
pub type PeerSet = SharedSet<PeerKey>;
/// The topic ids of [`topic_in`].
pub type TopicSet = SharedSet<i32>;

impl<T: Eq + std::hash::Hash> SharedSet<T> {
    /// A set of these items.
    pub fn new<I: Into<T>>(items: impl IntoIterator<Item = I>) -> Self {
        let set = SharedSet::default();
        for item in items {
            set.add(item);
        }
        set
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, std::collections::HashSet<T>> {
        self.0
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, std::collections::HashSet<T>> {
        self.0
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Adds an item; false when it was there.
    pub fn add(&self, item: impl Into<T>) -> bool {
        self.write().insert(item.into())
    }

    /// Removes an item; false when it wasn't there (pyrofork's `discard`).
    pub fn remove(&self, item: impl Into<T>) -> bool {
        self.write().remove(&item.into())
    }

    /// Removes every item.
    pub fn clear(&self) {
        self.write().clear();
    }

    /// Whether the item is there (pyrofork's `in`).
    pub fn contains(&self, item: impl Into<T>) -> bool {
        self.read().contains(&item.into())
    }

    /// How many items there are.
    pub fn len(&self) -> usize {
        self.read().len()
    }

    /// Whether there is none.
    pub fn is_empty(&self) -> bool {
        self.read().is_empty()
    }
}

impl PeerSet {
    fn has_id(&self, id: i64) -> bool {
        self.read().contains(&PeerKey::Id(id))
    }

    /// pyrofork's `name in self`: the name as it is.
    fn has_name(&self, name: &str) -> bool {
        self.read().contains(&PeerKey::Name(name.to_string()))
    }

    /// pyrofork's `name in self or name.lower() in self`.
    fn has_name_or_lower(&self, name: &str) -> bool {
        self.has_name(name) || self.has_name(&name.to_lowercase())
    }

    /// pyrofork's `user` check of a sender: its id, username, `"me"` for the
    /// account, or one of its usernames.
    fn has_user(&self, user: Option<&crate::types::User>) -> bool {
        let Some(user) = user else {
            return false;
        };
        self.has_id(user.id)
            || user
                .username
                .as_deref()
                .is_some_and(|u| !u.is_empty() && self.has_name(&u.to_lowercase()))
            || (user.is_self && self.has_name("me"))
            || user
                .usernames
                .iter()
                .any(|u| self.has_name_or_lower(&u.username))
    }

    /// pyrofork's check of a chat's id and username.
    fn has_chat(&self, chat: &crate::types::Chat) -> bool {
        self.has_id(chat.id)
            || chat
                .username
                .as_deref()
                .is_some_and(|u| !u.is_empty() && self.has_name(&u.to_lowercase()))
    }

    /// pyrofork's check of one of a chat's usernames.
    fn has_chat_usernames(&self, chat: &crate::types::Chat) -> bool {
        chat.usernames
            .iter()
            .any(|u| self.has_name_or_lower(&u.username))
    }
}

/// Filters of ephemeral messages.
pub mod ephemeral {
    use super::Filter;
    use crate::types::EphemeralMessage;

    /// Ephemeral messages in these chats (ids).
    pub fn chat(ids: impl IntoIterator<Item = i64>) -> Filter<EphemeralMessage> {
        let ids: Vec<i64> = ids.into_iter().collect();
        Filter::new(move |m: &EphemeralMessage| ids.contains(&m.chat.id))
    }

    /// Ephemeral messages from these users (ids).
    pub fn user(ids: impl IntoIterator<Item = i64>) -> Filter<EphemeralMessage> {
        let ids: Vec<i64> = ids.into_iter().collect();
        Filter::new(move |m: &EphemeralMessage| {
            m.from_user.as_ref().is_some_and(|u| ids.contains(&u.id))
        })
    }

    /// Text ephemeral messages.
    pub fn text() -> Filter<EphemeralMessage> {
        Filter::new(|m: &EphemeralMessage| m.text.is_some())
    }
}

/// Filters of callback queries (pyrofork's `regex`, `user` and `chat`
/// filters, which also take callback queries).
pub mod callback {
    use super::{Filter, PeerKey, PeerSet};
    use crate::types::CallbackQuery;

    /// Queries whose data (as text) matches `pattern` (pyrofork `regex`).
    pub fn regex(pattern: &str) -> Result<Filter<CallbackQuery>, regex::Error> {
        let re = regex::Regex::new(pattern)?;
        Ok(Filter::new(move |q: &CallbackQuery| {
            q.data_str().is_some_and(|d| re.is_match(d))
        }))
    }

    /// Queries with exactly this data.
    pub fn data(data: impl Into<Vec<u8>>) -> Filter<CallbackQuery> {
        let data = data.into();
        Filter::new(move |q: &CallbackQuery| q.data.as_deref() == Some(&data[..]))
    }

    /// Queries of these users (ids, usernames or `"me"`; pyrofork `user`).
    pub fn user<I: Into<PeerKey>>(users: impl IntoIterator<Item = I>) -> Filter<CallbackQuery> {
        user_in(&PeerSet::new(users))
    }

    /// Queries of the users of `set`, as it is when they come.
    pub fn user_in(set: &PeerSet) -> Filter<CallbackQuery> {
        let set = set.clone();
        Filter::new(move |q: &CallbackQuery| set.has_user(q.from_user.as_ref()))
    }

    /// Queries of buttons in these chats (ids or usernames; pyrofork's
    /// `chat` filter fails on callback queries, which have no chat).
    pub fn chat<I: Into<PeerKey>>(chats: impl IntoIterator<Item = I>) -> Filter<CallbackQuery> {
        chat_in(&PeerSet::new(chats))
    }

    /// Queries of buttons in the chats of `set`, as it is when they come.
    pub fn chat_in(set: &PeerSet) -> Filter<CallbackQuery> {
        let set = set.clone();
        Filter::new(move |q: &CallbackQuery| {
            q.message
                .as_ref()
                .and_then(|m| m.chat.as_ref())
                .is_some_and(|c| set.has_chat(c) || set.has_chat_usernames(c))
        })
    }
}

/// Filters of inline queries (pyrofork's `regex` and `user` filters, which
/// also take inline queries).
pub mod inline_query {
    use super::{Filter, PeerKey, PeerSet};
    use crate::types::InlineQuery;

    /// Queries whose text matches `pattern` (pyrofork `regex`: an empty
    /// query never matches).
    pub fn regex(pattern: &str) -> Result<Filter<InlineQuery>, regex::Error> {
        let re = regex::Regex::new(pattern)?;
        Ok(Filter::new(move |q: &InlineQuery| {
            !q.query.is_empty() && re.is_match(&q.query)
        }))
    }

    /// Queries of these users (ids, usernames or `"me"`; pyrofork `user`).
    pub fn user<I: Into<PeerKey>>(users: impl IntoIterator<Item = I>) -> Filter<InlineQuery> {
        user_in(&PeerSet::new(users))
    }

    /// Queries of the users of `set`, as it is when they come.
    pub fn user_in(set: &PeerSet) -> Filter<InlineQuery> {
        let set = set.clone();
        Filter::new(move |q: &InlineQuery| set.has_user(Some(&q.from_user)))
    }
}

/// Filters of pre-checkout queries (pyrofork's `regex`, which also takes
/// them).
pub mod pre_checkout {
    use super::Filter;
    use crate::types::PreCheckoutQuery;

    /// Queries whose payload (as text) matches `pattern` (pyrofork `regex`:
    /// an empty payload never matches).
    pub fn regex(pattern: &str) -> Result<Filter<PreCheckoutQuery>, regex::Error> {
        let re = regex::Regex::new(pattern)?;
        Ok(Filter::new(move |q: &PreCheckoutQuery| {
            std::str::from_utf8(&q.payload).is_ok_and(|p| !p.is_empty() && re.is_match(p))
        }))
    }
}

/// Filters of stories (pyrofork's `user` and `chat` filters, which also
/// take stories).
pub mod story {
    use super::{Filter, PeerKey, PeerSet};
    use crate::types::{Chat, StoryItem, User};

    fn poster(story: &StoryItem) -> (Option<&User>, Option<&Chat>) {
        match story {
            StoryItem::Story(s) => (s.from_user.as_ref(), s.sender_chat.as_ref()),
            StoryItem::Skipped(s) => (s.from_user.as_ref(), s.sender_chat.as_ref()),
            StoryItem::Deleted(s) => (s.from_user.as_ref(), s.sender_chat.as_ref()),
        }
    }

    /// Stories of these users (ids, usernames or `"me"`; pyrofork `user`).
    pub fn user<I: Into<PeerKey>>(users: impl IntoIterator<Item = I>) -> Filter<StoryItem> {
        user_in(&PeerSet::new(users))
    }

    /// Stories of the users of `set`, as it is when they come.
    pub fn user_in(set: &PeerSet) -> Filter<StoryItem> {
        let set = set.clone();
        Filter::new(move |s: &StoryItem| set.has_user(poster(s).0))
    }

    /// Stories of these chats or users (ids or usernames; pyrofork `chat`:
    /// the sender chat, else the user).
    pub fn chat<I: Into<PeerKey>>(chats: impl IntoIterator<Item = I>) -> Filter<StoryItem> {
        chat_in(&PeerSet::new(chats))
    }

    /// Stories of the chats of `set`, as it is when they come.
    pub fn chat_in(set: &PeerSet) -> Filter<StoryItem> {
        let set = set.clone();
        Filter::new(move |s: &StoryItem| {
            let (user, chat) = poster(s);
            chat.is_some_and(|c| set.has_chat(c) || set.has_chat_usernames(c))
                || user.is_some_and(|u| {
                    set.has_id(u.id)
                        || u.username
                            .as_deref()
                            .is_some_and(|n| !n.is_empty() && set.has_name(&n.to_lowercase()))
                })
        })
    }
}

/// Every message.
pub fn all() -> Filter {
    Filter::new(|_: &Message| true)
}

/// Messages with text (not captions).
pub fn text() -> Filter {
    Filter::new(|m: &Message| m.text.is_some())
}

/// Messages sent by the account.
pub fn outgoing() -> Filter {
    Filter::new(|m: &Message| m.outgoing)
}

/// Messages not sent by the account.
pub fn incoming() -> Filter {
    Filter::new(|m: &Message| !m.outgoing)
}

/// Messages in private chats (with users or bots).
pub fn private() -> Filter {
    Filter::new(|m: &Message| {
        m.chat
            .as_ref()
            .is_some_and(|c| matches!(c.kind, ChatType::Private | ChatType::Bot))
    })
}

/// Messages in groups and supergroups.
pub fn group() -> Filter {
    Filter::new(|m: &Message| {
        m.chat
            .as_ref()
            .is_some_and(|c| matches!(c.kind, ChatType::Group | ChatType::Supergroup))
    })
}

/// Messages in channels.
pub fn channel() -> Filter {
    Filter::new(|m: &Message| m.chat.as_ref().is_some_and(|c| c.kind == ChatType::Channel))
}

/// Replies.
pub fn reply() -> Filter {
    Filter::new(|m: &Message| m.reply_to_message_id.is_some())
}

/// Media messages.
pub fn media() -> Filter {
    Filter::new(|m: &Message| m.media.is_some())
}

/// Service messages.
pub fn service() -> Filter {
    Filter::new(|m: &Message| m.service.is_some())
}

fn media_is(kind: MessageMediaType) -> Filter {
    Filter::new(move |m: &Message| m.media == Some(kind))
}

fn service_is(kind: MessageServiceType) -> Filter {
    Filter::new(move |m: &Message| m.service == Some(kind))
}

/// Messages sent by the account (pyrofork `me`).
pub fn me() -> Filter {
    Filter::new(|m: &Message| m.from_user.as_ref().is_some_and(|u| u.is_self) || m.outgoing)
}

/// Messages sent by bots.
pub fn bot() -> Filter {
    Filter::new(|m: &Message| m.from_user.as_ref().is_some_and(|u| u.is_bot))
}

/// Messages edited silently, e.g. by a reaction (pyrofork `react`: `edit_hide`).
pub fn react() -> Filter {
    Filter::new(|m: &Message| m.edit_hide)
}

/// Forwarded messages.
pub fn forwarded() -> Filter {
    Filter::new(|m: &Message| m.forward_origin.is_some())
}

/// Messages with a caption.
pub fn caption() -> Filter {
    Filter::new(|m: &Message| m.caption.is_some())
}

/// Audio files.
pub fn audio() -> Filter {
    media_is(MessageMediaType::Audio)
}

/// General files.
pub fn document() -> Filter {
    media_is(MessageMediaType::Document)
}

/// Photos.
pub fn photo() -> Filter {
    media_is(MessageMediaType::Photo)
}

/// Stickers.
pub fn sticker() -> Filter {
    media_is(MessageMediaType::Sticker)
}

/// Animations.
pub fn animation() -> Filter {
    media_is(MessageMediaType::Animation)
}

/// Games.
pub fn game() -> Filter {
    media_is(MessageMediaType::Game)
}

/// Giveaways.
pub fn giveaway() -> Filter {
    media_is(MessageMediaType::Giveaway)
}

/// Giveaway results (the media, or the service message of a finished giveaway).
pub fn giveaway_result() -> Filter {
    media_is(MessageMediaType::GiveawayResult) | service_is(MessageServiceType::GiveawayResult)
}

/// Gift codes.
pub fn gift_code() -> Filter {
    service_is(MessageServiceType::GiftCode)
}

/// Star gifts.
pub fn star_gift() -> Filter {
    service_is(MessageServiceType::Gift)
}

/// Videos.
pub fn video() -> Filter {
    media_is(MessageMediaType::Video)
}

/// Messages of an album.
pub fn media_group() -> Filter {
    Filter::new(|m: &Message| m.media_group_id.is_some_and(|id| id != 0))
}

/// Voice notes.
pub fn voice() -> Filter {
    media_is(MessageMediaType::Voice)
}

/// Round video notes.
pub fn video_note() -> Filter {
    media_is(MessageMediaType::VideoNote)
}

/// Shared contacts.
pub fn contact() -> Filter {
    media_is(MessageMediaType::Contact)
}

/// Locations.
pub fn location() -> Filter {
    media_is(MessageMediaType::Location)
}

/// Venues.
pub fn venue() -> Filter {
    media_is(MessageMediaType::Venue)
}

/// Messages with a link preview (pyrofork's `web_page` reads a field that no
/// longer exists; this is its intent, see D42).
pub fn web_page() -> Filter {
    media_is(MessageMediaType::WebPagePreview)
}

/// Polls.
pub fn poll() -> Filter {
    media_is(MessageMediaType::Poll)
}

/// Dice.
pub fn dice() -> Filter {
    media_is(MessageMediaType::Dice)
}

/// Media under a spoiler.
pub fn media_spoiler() -> Filter {
    Filter::new(|m: &Message| m.has_media_spoiler)
}

/// Members joined.
pub fn new_chat_members() -> Filter {
    service_is(MessageServiceType::NewChatMembers)
}

/// A member left (or was removed).
pub fn left_chat_member() -> Filter {
    service_is(MessageServiceType::LeftChatMembers)
}

/// The chat title changed.
pub fn new_chat_title() -> Filter {
    service_is(MessageServiceType::NewChatTitle)
}

/// The chat photo changed.
pub fn new_chat_photo() -> Filter {
    service_is(MessageServiceType::NewChatPhoto)
}

/// The chat photo was deleted.
pub fn delete_chat_photo() -> Filter {
    service_is(MessageServiceType::DeleteChatPhoto)
}

/// A basic group was created.
pub fn group_chat_created() -> Filter {
    service_is(MessageServiceType::GroupChatCreated)
}

/// A supergroup was created (pyrofork never sets this one, see D42).
pub fn supergroup_chat_created() -> Filter {
    service_is(MessageServiceType::ChannelChatCreated)
        & Filter::new(|m: &Message| {
            m.chat
                .as_ref()
                .is_some_and(|c| c.kind == ChatType::Supergroup)
        })
}

/// A channel (or supergroup, as in pyrofork) was created.
pub fn channel_chat_created() -> Filter {
    service_is(MessageServiceType::ChannelChatCreated)
}

/// The group migrated to a supergroup.
pub fn migrate_to_chat_id() -> Filter {
    service_is(MessageServiceType::MigrateToChatId)
}

/// The supergroup was migrated from a group.
pub fn migrate_from_chat_id() -> Filter {
    service_is(MessageServiceType::MigrateFromChatId)
}

/// A message was pinned.
pub fn pinned_message() -> Filter {
    service_is(MessageServiceType::PinnedMessage)
}

/// A game high score.
pub fn game_high_score() -> Filter {
    service_is(MessageServiceType::GameHighScore)
}

/// Messages with a reply keyboard.
pub fn reply_keyboard() -> Filter {
    Filter::new(|m: &Message| matches!(m.reply_markup, Some(ReplyMarkup::ReplyKeyboard(_))))
}

/// Messages with an inline keyboard.
pub fn inline_keyboard() -> Filter {
    Filter::new(|m: &Message| matches!(m.reply_markup, Some(ReplyMarkup::InlineKeyboard(_))))
}

/// Messages mentioning the account.
pub fn mentioned() -> Filter {
    Filter::new(|m: &Message| m.mentioned)
}

/// Messages sent through an inline bot.
pub fn via_bot() -> Filter {
    Filter::new(|m: &Message| m.via_bot.is_some())
}

/// A video chat started.
pub fn video_chat_started() -> Filter {
    service_is(MessageServiceType::VideoChatStarted)
}

/// A video chat ended.
pub fn video_chat_ended() -> Filter {
    service_is(MessageServiceType::VideoChatEnded)
}

/// Members were invited to a video chat.
pub fn video_chat_members_invited() -> Filter {
    service_is(MessageServiceType::VideoChatMembersInvited)
}

/// A payment succeeded.
pub fn successful_payment() -> Filter {
    service_is(MessageServiceType::SuccessfulPayment)
}

/// Scheduled messages.
pub fn scheduled() -> Filter {
    Filter::new(|m: &Message| m.scheduled)
}

/// Messages sent by the scheduler.
pub fn from_scheduled() -> Filter {
    Filter::new(|m: &Message| m.from_scheduled)
}

/// Posts of the linked channel, forwarded automatically to its discussion group.
pub fn linked_channel() -> Filter {
    Filter::new(|m: &Message| {
        m.from_user.is_none()
            && matches!(
                m.forward_origin.as_deref(),
                Some(MessageOrigin::Channel { chat: Some(_), .. })
            )
    })
}

/// A forum topic was closed.
pub fn forum_topic_closed() -> Filter {
    service_is(MessageServiceType::ForumTopicClosed)
}

/// A forum topic was created.
pub fn forum_topic_created() -> Filter {
    service_is(MessageServiceType::ForumTopicCreated)
}

/// A forum topic was edited.
pub fn forum_topic_edited() -> Filter {
    service_is(MessageServiceType::ForumTopicEdited)
}

/// A forum topic was reopened.
pub fn forum_topic_reopened() -> Filter {
    service_is(MessageServiceType::ForumTopicReopened)
}

/// The general forum topic was hidden.
pub fn general_forum_topic_hidden() -> Filter {
    service_is(MessageServiceType::GeneralTopicHidden)
}

/// The general forum topic was unhidden.
pub fn general_forum_topic_unhidden() -> Filter {
    service_is(MessageServiceType::GeneralTopicUnhidden)
}

/// Messages whose text or caption matches `pattern` (pyrofork `regex`).
///
/// The syntax is the `regex` crate's (no look-around or backreferences;
/// flags inline, e.g. `(?i)` for pyrofork's `re.IGNORECASE`). pyrofork
/// stores the matches in `message.matches`; here, run the pattern again in
/// the handler to get them.
pub fn regex(pattern: &str) -> Result<Filter, regex::Error> {
    let re = regex::Regex::new(pattern)?;
    Ok(Filter::new(move |m: &Message| {
        m.content().is_some_and(|t| re.is_match(t))
    }))
}

/// Messages from these users: ids, usernames (with or without `@`, any
/// case) or `"me"` / `"self"` for the account (pyrofork `user`).
pub fn user<I: Into<PeerKey>>(users: impl IntoIterator<Item = I>) -> Filter {
    user_in(&PeerSet::new(users))
}

/// Messages from the users of `set`, as it is when they come (pyrofork's
/// `user` filter is the set itself).
pub fn user_in(set: &PeerSet) -> Filter {
    let set = set.clone();
    Filter::new(move |m: &Message| set.has_user(m.from_user.as_ref()))
}

/// Messages in these chats: ids, usernames or `"me"` / `"self"` for Saved
/// Messages (pyrofork `chat`).
pub fn chat<I: Into<PeerKey>>(chats: impl IntoIterator<Item = I>) -> Filter {
    chat_in(&PeerSet::new(chats))
}

/// Messages in the chats of `set`, as it is when they come (pyrofork's
/// `chat` filter is the set itself). As pyrofork's: `"me"` takes the
/// account's messages that aren't outgoing, and a chat's other usernames
/// only messages that aren't outgoing.
pub fn chat_in(set: &PeerSet) -> Filter {
    let set = set.clone();
    Filter::new(move |m: &Message| {
        let Some(chat) = m.chat.as_deref() else {
            return false;
        };
        set.has_chat(chat)
            || (set.has_name("me")
                && m.from_user.as_ref().is_some_and(|u| u.is_self)
                && !m.outgoing)
            || (set.has_chat_usernames(chat) && !m.outgoing)
    })
}

/// Messages in these forum topics (ids; 1 is the general topic; pyrofork
/// `topic`).
pub fn topic(topics: impl IntoIterator<Item = i32>) -> Filter {
    topic_in(&TopicSet::new(topics))
}

/// Messages in the topics of `set`, as it is when they come (pyrofork's
/// `topic` filter is the set itself): the message's thread, when it is in
/// a topic.
pub fn topic_in(set: &TopicSet) -> Filter {
    let set = set.clone();
    Filter::new(move |m: &Message| {
        m.is_topic_message && m.message_thread_id.is_some_and(|t| set.contains(t))
    })
}

/// Options of [`command`].
#[derive(Debug, Clone)]
pub struct CommandOptions {
    /// Prefixes (pyrofork default `/`).
    pub prefixes: Vec<String>,
    /// Match command names case-sensitively.
    pub case_sensitive: bool,
    /// The bot's username, to accept `/cmd@username` (and reject other bots').
    pub username: Option<String>,
}

impl Default for CommandOptions {
    fn default() -> Self {
        CommandOptions {
            prefixes: vec!["/".into()],
            case_sensitive: false,
            username: None,
        }
    }
}

/// A parsed command: name and arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    /// The command, as declared in the filter (pyrofork `message.command[0]`).
    pub name: String,
    /// The arguments, split on whitespace; quoted parts stay together.
    pub args: Vec<String>,
}

/// pyrofork's argument split: whitespace separated, double or single quotes group.
fn split_args(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut has = false;
    for c in text.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => current.push(c),
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                has = true;
            }
            None if c.is_whitespace() => {
                if has || !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                    has = false;
                }
            }
            None => current.push(c),
        }
    }
    if has || !current.is_empty() {
        out.push(current);
    }
    out
}

/// Parses `text` as one of `commands` (the part of pyrofork's `filters.command` that matches).
pub fn parse_command(text: &str, commands: &[&str], options: &CommandOptions) -> Option<Command> {
    for prefix in &options.prefixes {
        let Some(rest) = text.strip_prefix(prefix.as_str()) else {
            continue;
        };
        let (word, args) = match rest.find(char::is_whitespace) {
            Some(p) => (&rest[..p], &rest[p..]),
            None => (rest, ""),
        };
        let name = match word.split_once('@') {
            Some((name, mention)) => {
                let ours = options
                    .username
                    .as_deref()
                    .is_some_and(|u| u.eq_ignore_ascii_case(mention));
                if !ours {
                    continue;
                }
                name
            }
            None => word,
        };
        let matched = commands.iter().find(|c| {
            if options.case_sensitive {
                **c == name
            } else {
                c.to_lowercase() == name.to_lowercase()
            }
        });
        if let Some(command) = matched.filter(|_| !name.is_empty()) {
            // pyrofork puts the declared command first, whatever case was written.
            return Some(Command {
                name: command.to_string(),
                args: split_args(args),
            });
        }
    }
    None
}

/// Messages starting with one of the commands (`/start`, `/help@bot args`, ...).
pub fn command(commands: &[&str], options: CommandOptions) -> Filter {
    let commands: Vec<String> = commands.iter().map(|c| c.to_string()).collect();
    Filter::new(move |m: &Message| {
        let names: Vec<&str> = commands.iter().map(String::as_str).collect();
        m.content()
            .is_some_and(|t| parse_command(t, &names, &options).is_some())
    })
}
