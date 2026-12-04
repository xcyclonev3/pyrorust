//! Update filters (port of the core of pyrogram/filters.py).
//!
//! Filters combine with `&`, `|` and `!`. Unlike pyrofork's, they are
//! synchronous; a handler can do any async check itself.

use std::sync::Arc;

use crate::types::{ChatType, Message};

type Check = dyn Fn(&Message) -> bool + Send + Sync;

/// A message filter.
#[derive(Clone)]
pub struct Filter(Arc<Check>);

impl std::fmt::Debug for Filter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Filter")
    }
}

impl Filter {
    /// A filter from a function.
    pub fn new(check: impl Fn(&Message) -> bool + Send + Sync + 'static) -> Filter {
        Filter(Arc::new(check))
    }

    /// Whether the message passes.
    pub fn check(&self, message: &Message) -> bool {
        (self.0)(message)
    }
}

impl std::ops::BitAnd for Filter {
    type Output = Filter;
    fn bitand(self, other: Filter) -> Filter {
        Filter::new(move |m| self.check(m) && other.check(m))
    }
}

impl std::ops::BitOr for Filter {
    type Output = Filter;
    fn bitor(self, other: Filter) -> Filter {
        Filter::new(move |m| self.check(m) || other.check(m))
    }
}

impl std::ops::Not for Filter {
    type Output = Filter;
    fn not(self) -> Filter {
        Filter::new(move |m| !self.check(m))
    }
}

/// Every message.
pub fn all() -> Filter {
    Filter::new(|_| true)
}

/// Messages with text.
pub fn text() -> Filter {
    Filter::new(|m| m.text.is_some())
}

/// Messages sent by the account.
pub fn outgoing() -> Filter {
    Filter::new(|m| m.outgoing)
}

/// Messages not sent by the account.
pub fn incoming() -> Filter {
    Filter::new(|m| !m.outgoing)
}

/// Messages in private chats (with users or bots).
pub fn private() -> Filter {
    Filter::new(|m| {
        m.chat
            .as_ref()
            .is_some_and(|c| matches!(c.kind, ChatType::Private | ChatType::Bot))
    })
}

/// Messages in groups and supergroups.
pub fn group() -> Filter {
    Filter::new(|m| {
        m.chat
            .as_ref()
            .is_some_and(|c| matches!(c.kind, ChatType::Group | ChatType::Supergroup))
    })
}

/// Messages in channels.
pub fn channel() -> Filter {
    Filter::new(|m| m.chat.as_ref().is_some_and(|c| c.kind == ChatType::Channel))
}

/// Replies.
pub fn reply() -> Filter {
    Filter::new(|m| m.reply_to_message_id.is_some())
}

/// Media messages.
pub fn media() -> Filter {
    Filter::new(|m| m.media.is_some())
}

/// Service messages.
pub fn service() -> Filter {
    Filter::new(|m| m.service)
}

/// Messages from these users (ids).
pub fn user(ids: impl IntoIterator<Item = i64>) -> Filter {
    let ids: Vec<i64> = ids.into_iter().collect();
    Filter::new(move |m| m.from_user.as_ref().is_some_and(|u| ids.contains(&u.id)))
}

/// Messages in these chats (ids).
pub fn chat(ids: impl IntoIterator<Item = i64>) -> Filter {
    let ids: Vec<i64> = ids.into_iter().collect();
    Filter::new(move |m| m.chat.as_ref().is_some_and(|c| ids.contains(&c.id)))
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
    Filter::new(move |m| {
        let names: Vec<&str> = commands.iter().map(String::as_str).collect();
        m.content()
            .is_some_and(|t| parse_command(t, &names, &options).is_some())
    })
}
