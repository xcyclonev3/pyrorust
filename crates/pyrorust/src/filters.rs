//! Update filters.
//!
//! Filters combine with `&`, `|` and `!`. They are synchronous; a handler can do any async check
//! itself. Each filter tests the matching `Message` field, media type or service type.

use std::sync::{Arc, Mutex};

use crate::python_re;
pub use crate::python_re::RegexError;
use crate::types::{
    ChatType, Message, MessageMediaType, MessageOrigin, MessageServiceType, ReplyMarkup, User,
};
use crate::Client;
/// The regular expressions of [`compile_regex`].
pub use fancy_regex;

type Check<T> = dyn Fn(Option<&Client>, &T) -> bool + Send + Sync;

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
        Filter(Arc::new(move |_, update: &T| check(update)))
    }

    /// A filter from a function that also reads the client, as the functions of pyrofork's
    /// `filters.create` do. The client is `None` when the filter is checked without one
    /// ([`Filter::check`]).
    pub fn with_client(
        check: impl Fn(Option<&Client>, &T) -> bool + Send + Sync + 'static,
    ) -> Filter<T> {
        Filter(Arc::new(check))
    }

    /// Whether the update passes, without a client (as the handlers check it, see
    /// [`Filter::check_with`]).
    pub fn check(&self, update: &T) -> bool {
        (self.0)(None, update)
    }

    /// Whether the update passes, for the handlers of `client`.
    pub fn check_with(&self, client: &Client, update: &T) -> bool {
        (self.0)(Some(client), update)
    }
}

impl<T: 'static> std::ops::BitAnd for Filter<T> {
    type Output = Filter<T>;
    fn bitand(self, other: Filter<T>) -> Filter<T> {
        Filter::with_client(move |c, m: &T| (self.0)(c, m) && (other.0)(c, m))
    }
}

impl<T: 'static> std::ops::BitOr for Filter<T> {
    type Output = Filter<T>;
    fn bitor(self, other: Filter<T>) -> Filter<T> {
        Filter::with_client(move |c, m: &T| (self.0)(c, m) || (other.0)(c, m))
    }
}

impl<T: 'static> std::ops::Not for Filter<T> {
    type Output = Filter<T>;
    fn not(self) -> Filter<T> {
        Filter::with_client(move |c, m: &T| !(self.0)(c, m))
    }
}

/// Compiles a regular expression of Python's `re`, as pyrofork's `regex` filters do: the same
/// syntax, and the same meaning of `$`, `\s`, `\w`, `\b` and case-insensitive matching. In a
/// handler, [`find_matches`] gives what pyrofork's `matches` holds.
///
/// What still differs: `\N{...}` is refused, and the Unicode tables are Rust's (Unicode 16, where
/// Python 3.12 has 15).
pub fn compile_regex(pattern: &str) -> Result<fancy_regex::Regex, RegexError> {
    python_re::compile(pattern, false)
}

/// Python's `finditer` with a regex of [`compile_regex`]: every match of `text`, what pyrofork's
/// `matches` holds. It differs from `captures_iter` on empty matches: one right after a match is
/// kept, as Python keeps it.
pub fn find_matches<'t>(re: &fancy_regex::Regex, text: &'t str) -> Vec<fancy_regex::Captures<'t>> {
    python_re::find_iter(re, text)
}

/// Whether a filter's regex matches `value`, which pyrofork takes only when it isn't empty. A
/// match that gives up (fancy-regex's backtrack limit) is no match.
fn regex_matches(re: &fancy_regex::Regex, value: &str) -> bool {
    !value.is_empty() && re.is_match(value).unwrap_or(false)
}

/// One item of a [`PeerSet`]: an id, or a name (a username without its `@`s, in lowercase; `"me"`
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

/// A set shared by the filters made from it, which can be changed while they run (the `user`,
/// `chat` and `topic` filters take one).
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

    /// Removes an item; false when it wasn't there.
    pub fn remove(&self, item: impl Into<T>) -> bool {
        self.write().remove(&item.into())
    }

    /// Removes every item.
    pub fn clear(&self) {
        self.write().clear();
    }

    /// Whether the item is there.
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

    /// The name as it is.
    fn has_name(&self, name: &str) -> bool {
        self.read().contains(&PeerKey::Name(name.to_string()))
    }

    fn has_name_or_lower(&self, name: &str) -> bool {
        self.has_name(name) || self.has_name(&name.to_lowercase())
    }

    /// The `user` check of a sender: its id, username, `"me"` for the account, or one of its
    /// usernames.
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

    /// The check of a chat's id and username.
    fn has_chat(&self, chat: &crate::types::Chat) -> bool {
        self.has_id(chat.id)
            || chat
                .username
                .as_deref()
                .is_some_and(|u| !u.is_empty() && self.has_name(&u.to_lowercase()))
    }

    /// The check of one of a chat's usernames.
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

/// Filters of callback queries (`user` and `chat` filters, which also take callback queries).
pub mod callback {
    use super::{compile_regex, regex_matches, Filter, PeerKey, PeerSet, RegexError};
    use crate::types::CallbackQuery;

    /// Queries whose data (as text) matches `pattern`, a regular expression of Python's `re` (see
    /// [`compile_regex`]). Empty data never matches.
    pub fn regex(pattern: &str) -> Result<Filter<CallbackQuery>, RegexError> {
        let re = compile_regex(pattern)?;
        Ok(Filter::new(move |q: &CallbackQuery| {
            q.data_str().is_some_and(|d| regex_matches(&re, d))
        }))
    }

    /// Queries with exactly this data.
    pub fn data(data: impl Into<Vec<u8>>) -> Filter<CallbackQuery> {
        let data = data.into();
        Filter::new(move |q: &CallbackQuery| q.data.as_deref() == Some(&data[..]))
    }

    /// Queries of these users.
    pub fn user<I: Into<PeerKey>>(users: impl IntoIterator<Item = I>) -> Filter<CallbackQuery> {
        user_in(&PeerSet::new(users))
    }

    /// Queries of the users of `set`, as it is when they come.
    pub fn user_in(set: &PeerSet) -> Filter<CallbackQuery> {
        let set = set.clone();
        Filter::new(move |q: &CallbackQuery| set.has_user(q.from_user.as_ref()))
    }

    /// Queries of buttons in these chats.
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

/// Filters of inline queries.
pub mod inline_query {
    use super::{compile_regex, regex_matches, Filter, PeerKey, PeerSet, RegexError};
    use crate::types::InlineQuery;

    /// Queries whose text matches `pattern`, a regular expression of Python's `re` (see
    /// [`compile_regex`]). An empty query never matches.
    pub fn regex(pattern: &str) -> Result<Filter<InlineQuery>, RegexError> {
        let re = compile_regex(pattern)?;
        Ok(Filter::new(move |q: &InlineQuery| {
            regex_matches(&re, &q.query)
        }))
    }

    /// Queries of these users.
    pub fn user<I: Into<PeerKey>>(users: impl IntoIterator<Item = I>) -> Filter<InlineQuery> {
        user_in(&PeerSet::new(users))
    }

    /// Queries of the users of `set`, as it is when they come.
    pub fn user_in(set: &PeerSet) -> Filter<InlineQuery> {
        let set = set.clone();
        Filter::new(move |q: &InlineQuery| set.has_user(Some(&q.from_user)))
    }
}

/// Filters of pre-checkout queries.
pub mod pre_checkout {
    use super::{compile_regex, regex_matches, Filter, RegexError};
    use crate::types::PreCheckoutQuery;

    /// Queries whose payload (as text) matches `pattern`, a regular expression of Python's `re`
    /// (see [`compile_regex`]). An empty payload never matches.
    pub fn regex(pattern: &str) -> Result<Filter<PreCheckoutQuery>, RegexError> {
        let re = compile_regex(pattern)?;
        Ok(Filter::new(move |q: &PreCheckoutQuery| {
            std::str::from_utf8(&q.payload).is_ok_and(|p| regex_matches(&re, p))
        }))
    }
}

/// Filters of stories.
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

    /// Stories of these users.
    pub fn user<I: Into<PeerKey>>(users: impl IntoIterator<Item = I>) -> Filter<StoryItem> {
        user_in(&PeerSet::new(users))
    }

    /// Stories of the users of `set`, as it is when they come.
    pub fn user_in(set: &PeerSet) -> Filter<StoryItem> {
        let set = set.clone();
        Filter::new(move |s: &StoryItem| set.has_user(poster(s).0))
    }

    /// Stories of these chats or users.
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

/// Messages sent by the account.
pub fn me() -> Filter {
    Filter::new(|m: &Message| m.from_user.as_ref().is_some_and(|u| u.is_self) || m.outgoing)
}

/// Messages sent by bots.
pub fn bot() -> Filter {
    Filter::new(|m: &Message| m.from_user.as_ref().is_some_and(|u| u.is_bot))
}

/// Messages edited silently, e.g. by a reaction (`edit_hide`).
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

/// Messages with a link preview.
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

/// A supergroup was created.
pub fn supergroup_chat_created() -> Filter {
    service_is(MessageServiceType::ChannelChatCreated)
        & Filter::new(|m: &Message| {
            m.chat
                .as_ref()
                .is_some_and(|c| c.kind == ChatType::Supergroup)
        })
}

/// A channel was created.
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

/// Messages whose text or caption matches `pattern`, a regular expression of Python's `re` (see
/// [`compile_regex`], which also gives the matches in a handler).
pub fn regex(pattern: &str) -> Result<Filter, RegexError> {
    let re = compile_regex(pattern)?;
    Ok(Filter::new(move |m: &Message| {
        m.content().is_some_and(|t| regex_matches(&re, t))
    }))
}

/// Messages from these users: ids, usernames (with or without `@`, any case) or `"me"` / `"self"`
/// for the account.
pub fn user<I: Into<PeerKey>>(users: impl IntoIterator<Item = I>) -> Filter {
    user_in(&PeerSet::new(users))
}

/// Messages from the users of `set`, as it is when they come.
pub fn user_in(set: &PeerSet) -> Filter {
    let set = set.clone();
    Filter::new(move |m: &Message| set.has_user(m.from_user.as_ref()))
}

/// Messages in these chats: ids, usernames or `"me"` / `"self"` for Saved Messages.
pub fn chat<I: Into<PeerKey>>(chats: impl IntoIterator<Item = I>) -> Filter {
    chat_in(&PeerSet::new(chats))
}

/// Messages in the chats of `set`, as it is when they come. `"me"` takes the
/// account's messages that aren't outgoing, and a chat's other usernames only messages that aren't
/// outgoing.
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

/// Messages in these forum topics.
pub fn topic(topics: impl IntoIterator<Item = i32>) -> Filter {
    topic_in(&TopicSet::new(topics))
}

/// Messages in the topics of `set`, as it is when they come: the message's thread, when it is in a
/// topic.
pub fn topic_in(set: &TopicSet) -> Filter {
    let set = set.clone();
    Filter::new(move |m: &Message| {
        m.is_topic_message && m.message_thread_id.is_some_and(|t| set.contains(t))
    })
}

/// Options of [`command`].
#[derive(Debug, Clone)]
pub struct CommandOptions {
    /// Prefixes. None (or only `""`) takes commands with no prefix, as pyrofork's `None` and `""`.
    pub prefixes: Vec<String>,
    /// Match command names case-sensitively.
    pub case_sensitive: bool,
    /// The username of `/cmd@username`. `None`, the default, takes the account's usernames, as
    /// pyrofork does; outside a handler (in [`parse_command`]) it takes no username.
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

/// A parsed command: name and arguments, pyrofork's `message.command`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Command {
    /// The command, as declared in the filter, in lowercase unless the filter is case-sensitive.
    pub name: String,
    /// The arguments, split on whitespace; quoted parts stay together, without their quotes.
    pub args: Vec<String>,
}

/// The two regexes of one command and one username: pyrofork's match, and its removal of the
/// command before the arguments.
struct CommandRegexes {
    command: String,
    matches: fancy_regex::Regex,
    strip: fancy_regex::Regex,
}

/// pyrofork's argument split: `(["'])(.*?)(?<!\\)\1|(\S+)`.
fn argument_regex() -> &'static fancy_regex::Regex {
    static ARGS: std::sync::OnceLock<fancy_regex::Regex> = std::sync::OnceLock::new();
    ARGS.get_or_init(|| {
        // INFALLIBLE: a fixed pattern, compiled by the tests.
        python_re::compile(r#"(["'])(.*?)(?<!\\)\1|(\S+)"#, false)
            .unwrap_or_else(|e| unreachable!("the argument regex: {e}"))
    })
}

/// `re.sub(r"\\([\"'])", r"\1", text)`: escaped quotes lose their backslash.
fn unescape_quotes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match chars.peek() {
            Some(&q @ ('"' | '\'')) if c == '\\' => {
                out.push(q);
                chars.next();
            }
            _ => out.push(c),
        }
    }
    out
}

/// The usernames the regexes were made for, and the regexes.
type CachedRegexes = (Vec<String>, Arc<Vec<CommandRegexes>>);

/// The parts of a command filter that stay: its commands and prefixes as pyrofork keeps them, and
/// the regexes of the last usernames seen.
struct CommandMatcher {
    commands: Vec<String>,
    prefixes: Vec<String>,
    case_sensitive: bool,
    username: Option<String>,
    cache: Mutex<Option<CachedRegexes>>,
}

impl CommandMatcher {
    fn new(commands: &[&str], options: &CommandOptions) -> Self {
        let mut kept: Vec<String> = Vec::new();
        for c in commands {
            let c = if options.case_sensitive {
                c.to_string()
            } else {
                c.to_lowercase()
            };
            if !kept.contains(&c) {
                kept.push(c);
            }
        }
        let mut prefixes: Vec<String> = Vec::new();
        for p in &options.prefixes {
            if !prefixes.contains(p) {
                prefixes.push(p.clone());
            }
        }
        if prefixes.is_empty() {
            prefixes.push(String::new());
        }
        CommandMatcher {
            commands: kept,
            prefixes,
            case_sensitive: options.case_sensitive,
            username: options.username.clone(),
            cache: Mutex::new(None),
        }
    }

    /// pyrofork's usernames: the account's username (or `""`), then its other usernames when it
    /// has some. A username of the options replaces them.
    fn usernames<'a>(&'a self, me: Option<&'a User>) -> impl Iterator<Item = &'a str> + 'a {
        let (first, others) = match (&self.username, me) {
            (Some(username), _) => (username.as_str(), None),
            (None, Some(me)) => (me.username.as_deref().unwrap_or(""), Some(&me.usernames)),
            (None, None) => ("", None),
        };
        std::iter::once(first).chain(others.into_iter().flatten().map(|u| u.username.as_str()))
    }

    /// The regexes of each command with each username, in pyrofork's order. A command that isn't
    /// a valid pattern (pyrofork raises then) matches nothing. They are made again only when the
    /// usernames change.
    fn regexes(&self, client: Option<&Client>) -> Arc<Vec<CommandRegexes>> {
        let read = |me: Option<&User>| {
            let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((names, regexes)) = cache.as_ref() {
                if names.iter().map(String::as_str).eq(self.usernames(me)) {
                    return regexes.clone();
                }
            }
            let names: Vec<String> = self.usernames(me).map(str::to_string).collect();
            let regexes = self.compile(&names);
            *cache = Some((names, regexes.clone()));
            regexes
        };
        match client {
            Some(client) => client.with_me(read),
            None => read(None),
        }
    }

    fn compile(&self, usernames: &[String]) -> Arc<Vec<CommandRegexes>> {
        let ignore_case = !self.case_sensitive;
        let regexes: Vec<CommandRegexes> = self
            .commands
            .iter()
            .flat_map(|cmd| usernames.iter().map(move |u| (cmd, u)))
            .filter_map(|(cmd, username)| {
                let matches = python_re::compile(
                    &format!(r"^(?:{cmd}(?:@?{username})?)(?:\s|$)"),
                    ignore_case,
                );
                let strip = python_re::compile(&format!(r"{cmd}(?:@?{username})?\s?"), ignore_case);
                match (matches, strip) {
                    (Ok(matches), Ok(strip)) => Some(CommandRegexes {
                        command: cmd.clone(),
                        matches,
                        strip,
                    }),
                    _ => None,
                }
            })
            .collect();
        Arc::new(regexes)
    }

    fn parse(&self, client: Option<&Client>, text: &str) -> Option<Command> {
        if text.is_empty() {
            return None;
        }
        // Most messages start with no prefix: they don't need the regexes.
        if !self.prefixes.iter().any(|p| text.starts_with(p.as_str())) {
            return None;
        }
        let regexes = self.regexes(client);
        for prefix in &self.prefixes {
            let Some(rest) = text.strip_prefix(prefix.as_str()) else {
                continue;
            };
            for r in regexes.iter() {
                if !r.matches.is_match(rest).unwrap_or(false) {
                    continue;
                }
                // The first match of the command goes (`re.sub(..., count=1)`).
                let without = match r.strip.find(rest) {
                    Ok(Some(m)) => format!("{}{}", &rest[..m.start()], &rest[m.end()..]),
                    _ => rest.to_string(),
                };
                let args = argument_regex()
                    .captures_iter(&without)
                    .filter_map(Result::ok)
                    .map(|c| {
                        let part = c.get(2).or_else(|| c.get(3)).map_or("", |m| m.as_str());
                        unescape_quotes(part)
                    })
                    .collect();
                return Some(Command {
                    name: r.command.clone(),
                    args,
                });
            }
        }
        None
    }
}

/// Parses `text` as one of `commands`, as pyrofork's `command` filter does. Outside a handler
/// there is no account: `/cmd@username` needs [`CommandOptions::username`] (see [`command_of`]).
pub fn parse_command(text: &str, commands: &[&str], options: &CommandOptions) -> Option<Command> {
    CommandMatcher::new(commands, options).parse(None, text)
}

/// The command of a message, pyrofork's `message.command` after a `command` filter: with the
/// usernames of the account of `client`.
pub fn command_of(
    client: &Client,
    message: &Message,
    commands: &[&str],
    options: &CommandOptions,
) -> Option<Command> {
    CommandMatcher::new(commands, options).parse(Some(client), message.content()?)
}

/// Messages starting with one of the commands (`/start`, `/help@bot args`, ...), as pyrofork's
/// `command` filter: a command is a pattern of Python's `re`, matched case-insensitively unless
/// [`CommandOptions::case_sensitive`], and `@username` takes the account's usernames.
pub fn command(commands: &[&str], options: CommandOptions) -> Filter {
    let matcher = CommandMatcher::new(commands, &options);
    Filter::with_client(move |client, m: &Message| {
        m.content()
            .is_some_and(|t| matcher.parse(client, t).is_some())
    })
}

#[cfg(test)]
mod tests {
    use super::{command, command_of, parse_command, CommandOptions};
    use crate::types::{Message, User, Username};
    use crate::{Client, ClientConfig};

    fn client(username: Option<&str>, others: &[&str]) -> Client {
        let mut config = ClientConfig::new("filters", 1, "hash");
        config.in_memory = true;
        let client = Client::new(config);
        client.set_me(Some(User {
            username: username.map(str::to_string),
            usernames: others
                .iter()
                .map(|u| Username {
                    username: u.to_string(),
                    editable: false,
                    active: true,
                    deletable: false,
                    expired: false,
                })
                .collect(),
            ..User::default()
        }));
        client
    }

    fn text(t: &str) -> Message {
        Message {
            text: Some(t.into()),
            ..Message::default()
        }
    }

    /// pyrofork reads `client.me`: its username, then its other usernames when it has some
    /// (expectations from pyrofork).
    #[tokio::test]
    async fn commands_take_the_account_usernames() {
        let options = CommandOptions::default();
        let start = command(&["start"], options.clone());
        let bot = client(Some("MyBot"), &[]);
        for (t, expected) in [
            ("/start@MyBot", true),
            ("/start@mybot", true),
            ("/startMyBot", true),
            ("/start@", false),
            ("/start@Other", false),
        ] {
            assert_eq!(start.check_with(&bot, &text(t)), expected, "{t}");
        }
        // Without a client there is no username, as with a `me` without one.
        assert!(!start.check(&text("/start@MyBot")));
        let collectible = client(None, &["first", "second"]);
        for (t, expected) in [
            ("/start@second", true),
            ("/start@first", true),
            ("/start@MyBot", false),
            ("/start", true),
        ] {
            assert_eq!(start.check_with(&collectible, &text(t)), expected, "{t}");
        }
        let got = command_of(&bot, &text("/START@MyBot a 'b c'"), &["Start"], &options)
            .map(|c| (c.name, c.args));
        assert_eq!(got, Some(("start".into(), vec!["a".into(), "b c".into()])));
        // A username of the options replaces the account's.
        let other = CommandOptions {
            username: Some("Other".into()),
            ..options
        };
        assert!(command(&["start"], other.clone()).check_with(&bot, &text("/start@Other")));
        assert!(parse_command("/start@MyBot", &["start"], &other).is_none());
    }
}
