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
    use super::Filter;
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

    /// Queries of these users (ids).
    pub fn user(ids: impl IntoIterator<Item = i64>) -> Filter<CallbackQuery> {
        let ids: Vec<i64> = ids.into_iter().collect();
        Filter::new(move |q: &CallbackQuery| {
            q.from_user.as_ref().is_some_and(|u| ids.contains(&u.id))
        })
    }

    /// Queries of buttons in these chats (ids).
    pub fn chat(ids: impl IntoIterator<Item = i64>) -> Filter<CallbackQuery> {
        let ids: Vec<i64> = ids.into_iter().collect();
        Filter::new(move |q: &CallbackQuery| {
            q.message
                .as_ref()
                .and_then(|m| m.chat.as_ref())
                .is_some_and(|c| ids.contains(&c.id))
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

/// Messages from these users (ids).
pub fn user(ids: impl IntoIterator<Item = i64>) -> Filter {
    let ids: Vec<i64> = ids.into_iter().collect();
    Filter::new(move |m: &Message| m.from_user.as_ref().is_some_and(|u| ids.contains(&u.id)))
}

/// Messages in these chats (ids).
pub fn chat(ids: impl IntoIterator<Item = i64>) -> Filter {
    let ids: Vec<i64> = ids.into_iter().collect();
    Filter::new(move |m: &Message| m.chat.as_ref().is_some_and(|c| ids.contains(&c.id)))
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
