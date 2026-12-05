//! The payloads of service messages (pyrofork `VideoChatScheduled`,
//! `VideoChatEnded`, `VideoChatMembersInvited`, `WebAppData`, `ChatTheme`,
//! `BotAllowed`, `BotApp`, `GiveawayLaunched`, `ManagedBotCreated`,
//! `ChatOwnerLeft`, `ChatOwnerChanged`, `ChatHasProtectedContentToggled`
//! and `ChatHasProtectedContentDisableRequested`, D156).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{Document, Photo, User};

/// A video chat was scheduled (pyrofork `VideoChatScheduled`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoChatScheduled {
    /// When it starts (Unix time).
    pub start_date: i32,
}

/// A video chat ended (pyrofork `VideoChatEnded`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoChatEnded {
    /// How long it lasted, in seconds.
    pub duration: i32,
}

/// Users were invited to a video chat (pyrofork `VideoChatMembersInvited`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoChatMembersInvited {
    /// The users (a user with only its id when it didn't come along; deleted
    /// users are left out).
    pub users: Vec<User>,
}

/// Data a web app sent to the bot (pyrofork `WebAppData`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebAppData {
    /// The data.
    pub data: String,
    /// The text of the button that opened the web app.
    pub button_text: String,
}

/// The chat's theme changed (pyrofork `ChatTheme`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatTheme {
    /// The emoji of the theme; none for a gift's theme (D156).
    pub emoticon: Option<String>,
}

/// A web app of a bot (pyrofork `BotApp`).
#[derive(Debug, Clone, PartialEq)]
pub struct BotApp {
    /// Its id.
    pub id: i64,
    /// Its short name.
    pub short_name: String,
    /// Its title.
    pub title: String,
    /// Its description.
    pub description: String,
    /// Its photo.
    pub photo: Option<Photo>,
    /// Its animation.
    pub document: Option<Document>,
}

impl BotApp {
    /// pyrofork `BotApp._parse`; `None` for `botAppNotModified` (pyrofork
    /// fails on it).
    pub fn from_raw(app: &enums::BotApp) -> Option<BotApp> {
        let enums::BotApp::BotApp(app) = app else {
            return None;
        };
        let document = match &app.document {
            Some(enums::Document::Document(doc)) => {
                // pyrofork: the last file name attribute.
                let file_name = doc.attributes.iter().rev().find_map(|a| match a {
                    enums::DocumentAttribute::DocumentAttributeFilename(f) => {
                        Some(f.file_name.clone())
                    }
                    _ => None,
                });
                Some(Document::from_document(doc, file_name))
            }
            _ => None,
        };
        Some(BotApp {
            id: app.id,
            short_name: app.short_name.clone(),
            title: app.title.clone(),
            description: app.description.clone(),
            photo: Photo::from_raw(&app.photo, None),
            document,
        })
    }
}

/// The user allowed the bot to message them (pyrofork `BotAllowed`).
#[derive(Debug, Clone, PartialEq)]
pub struct BotAllowed {
    /// Through the bot's attachment menu.
    pub attach_menu: bool,
    /// Through a request of the bot's web app.
    pub from_request: bool,
    /// Through a login on this website.
    pub domain: Option<String>,
    /// Through this web app.
    pub app: Option<BotApp>,
    /// The user that added the bot to a chat (messageActionBotInvite).
    pub inviter: Option<User>,
}

impl BotAllowed {
    /// pyrofork `BotAllowed._parse`.
    pub fn from_raw(action: &types::MessageActionBotAllowed) -> BotAllowed {
        BotAllowed {
            attach_menu: action.attach_menu,
            from_request: action.from_request,
            domain: action.domain.clone(),
            app: action.app.as_ref().and_then(BotApp::from_raw),
            inviter: None,
        }
    }
}

/// A giveaway was launched (pyrofork `GiveawayLaunched`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GiveawayLaunched {
    /// The Telegram Stars given away, for a Stars giveaway.
    pub stars: Option<i64>,
}

/// A bot was created for the user by a manager bot (pyrofork
/// `ManagedBotCreated`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagedBotCreated {
    /// The created bot (none when it didn't come along).
    pub bot: Option<User>,
    /// The manager bot: the chat's bot for the user's messages, the current
    /// bot for those it receives (filled by the client).
    pub manager_bot: Option<User>,
}

impl ManagedBotCreated {
    pub(crate) fn from_raw(
        action: &types::MessageActionManagedBotCreated,
        users: &HashMap<i64, enums::User>,
        manager_bot: Option<User>,
    ) -> Self {
        ManagedBotCreated {
            bot: users.get(&action.bot_id).and_then(User::from_raw),
            manager_bot,
        }
    }
}

/// The chat's owner left; a new one will take over (pyrofork `ChatOwnerLeft`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatOwnerLeft {
    /// The next owner, if any.
    pub new_owner: Option<User>,
}

/// The chat's owner changed (pyrofork `ChatOwnerChanged`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatOwnerChanged {
    /// The new owner (none when it didn't come along).
    pub new_owner: Option<User>,
}

/// The chat's content protection was turned on or off (pyrofork
/// `ChatHasProtectedContentToggled`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChatHasProtectedContentToggled {
    /// The request it answers, if any.
    pub request_message_id: Option<i32>,
    /// Whether the content was protected before.
    pub old_has_protected_content: bool,
    /// Whether it is protected now.
    pub new_has_protected_content: bool,
}

/// A member asked to turn off the chat's content protection (pyrofork
/// `ChatHasProtectedContentDisableRequested`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChatHasProtectedContentDisableRequested {
    /// The request expired.
    pub is_expired: bool,
}

impl ChatHasProtectedContentDisableRequested {
    /// pyrofork `_parse`: only requests to turn the protection off, as TDLib.
    pub fn from_raw(action: &types::MessageActionNoForwardsRequest) -> Option<Self> {
        (action.prev_value && !action.new_value).then_some(Self {
            is_expired: action.expired,
        })
    }
}
