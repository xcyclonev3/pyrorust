//! The payloads of service messages (pyrofork `VideoChatScheduled`,
//! `VideoChatEnded`, `VideoChatMembersInvited`, `WebAppData`, `ChatTheme`,
//! `BotAllowed`, `BotApp`, `GiveawayLaunched`, `ManagedBotCreated`,
//! `ChatOwnerLeft`, `ChatOwnerChanged`, `ChatHasProtectedContentToggled`
//! and `ChatHasProtectedContentDisableRequested`, D156; `RequestedChats`,
//! `RequestedChat` and `RequestedUser`, D157).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{ChatType, Document, Photo, User};
use crate::utils::{get_channel_id, raw_peer_id};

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

/// Chats and users shared with the bot through a request button (pyrofork
/// `RequestedChats`).
#[derive(Debug, Clone, PartialEq)]
pub struct RequestedChats {
    /// The id of the button.
    pub button_id: i32,
    /// The chats shared (none for none).
    pub chats: Option<Vec<RequestedChat>>,
    /// The users shared (none for none).
    pub users: Option<Vec<RequestedUser>>,
}

/// A chat shared with the bot (pyrofork `RequestedChat`).
#[derive(Debug, Clone, PartialEq)]
pub struct RequestedChat {
    /// Its id (pyrofork's `get_channel_id` of the raw id, a basic group's too).
    pub chat_id: i64,
    /// `Channel` for a supergroup or channel, else `Group` (as pyrofork).
    pub chat_type: ChatType,
    /// Its title, when the bot asked for it.
    pub name: Option<String>,
    /// Its username, when the bot asked for it.
    pub username: Option<String>,
    /// Its photo, when the bot asked for it.
    pub photo: Option<Photo>,
}

/// A user shared with the bot (pyrofork `RequestedUser`).
#[derive(Debug, Clone, PartialEq)]
pub struct RequestedUser {
    /// Their id.
    pub user_id: i64,
    /// Their first name, when the bot asked for it.
    pub first_name: Option<String>,
    /// Their last name, when the bot asked for it.
    pub last_name: Option<String>,
    /// Their username, when the bot asked for it.
    pub username: Option<String>,
    /// Their photo, when the bot asked for it.
    pub photo: Option<Photo>,
}

impl RequestedUser {
    /// The first and last names (pyrofork `full_name`).
    pub fn full_name(&self) -> Option<String> {
        let name = [&self.first_name, &self.last_name]
            .into_iter()
            .flatten()
            .filter(|n| !n.is_empty())
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ");
        (!name.is_empty()).then_some(name)
    }
}

impl RequestedChats {
    /// pyrofork `RequestedChats._parse` of messageActionRequestedPeer (what
    /// the user sent).
    pub fn from_peers(button_id: i32, peers: &[enums::Peer]) -> Self {
        let mut chats = Vec::new();
        let mut users = Vec::new();
        for peer in peers {
            match peer {
                enums::Peer::PeerUser(p) => users.push(RequestedUser {
                    user_id: p.user_id,
                    first_name: None,
                    last_name: None,
                    username: None,
                    photo: None,
                }),
                other => chats.push(RequestedChat {
                    chat_id: get_channel_id(raw_peer_id(other)),
                    chat_type: if matches!(other, enums::Peer::PeerChannel(_)) {
                        ChatType::Channel
                    } else {
                        ChatType::Group
                    },
                    name: None,
                    username: None,
                    photo: None,
                }),
            }
        }
        Self::new(button_id, chats, users)
    }

    /// pyrofork `RequestedChats._parse` of messageActionRequestedPeerSentMe
    /// (what the bot received).
    pub fn from_requested(button_id: i32, peers: &[enums::RequestedPeer]) -> Self {
        // pyrofork: Photo._parse(photo, 0), for a photo that is truthy.
        let photo = |p: &Option<enums::Photo>| p.as_ref().and_then(|p| Photo::from_raw(p, Some(0)));
        let mut chats = Vec::new();
        let mut users = Vec::new();
        for peer in peers {
            match peer {
                enums::RequestedPeer::RequestedPeerUser(u) => users.push(RequestedUser {
                    user_id: u.user_id,
                    first_name: u.first_name.clone(),
                    last_name: u.last_name.clone(),
                    username: u.username.clone(),
                    photo: photo(&u.photo),
                }),
                enums::RequestedPeer::RequestedPeerChat(c) => chats.push(RequestedChat {
                    chat_id: get_channel_id(c.chat_id),
                    chat_type: ChatType::Group,
                    name: c.title.clone(),
                    username: None,
                    photo: photo(&c.photo),
                }),
                enums::RequestedPeer::RequestedPeerChannel(c) => chats.push(RequestedChat {
                    chat_id: get_channel_id(c.channel_id),
                    chat_type: ChatType::Channel,
                    name: c.title.clone(),
                    username: c.username.clone(),
                    photo: photo(&c.photo),
                }),
            }
        }
        Self::new(button_id, chats, users)
    }

    fn new(button_id: i32, chats: Vec<RequestedChat>, users: Vec<RequestedUser>) -> Self {
        RequestedChats {
            button_id,
            chats: (!chats.is_empty()).then_some(chats),
            users: (!users.is_empty()).then_some(users),
        }
    }
}
