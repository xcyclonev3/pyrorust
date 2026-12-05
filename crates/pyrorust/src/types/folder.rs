//! Chat folders (pyrofork `types.Folder`, `types.ExportedFolderLink` and
//! `enums.FolderColor`).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{Chat, MessageEntity};
use crate::utils::input_peer_id;
use crate::{Client, ClientError, PeerRef};

/// The color of a folder's tag (pyrofork `enums.FolderColor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FolderColor {
    /// No color.
    #[default]
    NoColor,
    /// Red.
    Red,
    /// Orange.
    Orange,
    /// Violet.
    Violet,
    /// Green.
    Green,
    /// Cyan.
    Cyan,
    /// Blue.
    Blue,
    /// Pink.
    Pink,
}

impl FolderColor {
    /// The color of Telegram's value; no color for one newer than this
    /// version, as pyrofork.
    pub fn from_value(value: Option<i32>) -> FolderColor {
        match value {
            Some(0) => FolderColor::Red,
            Some(1) => FolderColor::Orange,
            Some(2) => FolderColor::Violet,
            Some(3) => FolderColor::Green,
            Some(4) => FolderColor::Cyan,
            Some(5) => FolderColor::Blue,
            Some(6) => FolderColor::Pink,
            _ => FolderColor::NoColor,
        }
    }

    /// Telegram's value of the color.
    pub fn value(self) -> Option<i32> {
        match self {
            FolderColor::NoColor => None,
            FolderColor::Red => Some(0),
            FolderColor::Orange => Some(1),
            FolderColor::Violet => Some(2),
            FolderColor::Green => Some(3),
            FolderColor::Cyan => Some(4),
            FolderColor::Blue => Some(5),
            FolderColor::Pink => Some(6),
        }
    }
}

/// A chat folder of the account (pyrofork `Folder`). The chat kinds and
/// exclusions are false for a shared folder, where pyrofork gives `None`.
#[derive(Debug, Clone, PartialEq)]
pub struct Folder {
    /// The folder id.
    pub id: i32,
    /// The title.
    pub title: Option<String>,
    /// The entities of the title.
    pub title_entities: Vec<MessageEntity>,
    /// The chats it includes (those that came along).
    pub included_chats: Vec<Chat>,
    /// The chats it excludes.
    pub excluded_chats: Vec<Chat>,
    /// Its pinned chats.
    pub pinned_chats: Vec<Chat>,
    /// Whether it includes contacts.
    pub contacts: bool,
    /// Whether it includes non contacts.
    pub non_contacts: bool,
    /// Whether it includes groups.
    pub groups: bool,
    /// Whether it includes channels.
    pub channels: bool,
    /// Whether it includes bots.
    pub bots: bool,
    /// Whether it excludes muted chats.
    pub exclude_muted: bool,
    /// Whether it excludes read chats.
    pub exclude_read: bool,
    /// Whether it excludes archived chats.
    pub exclude_archived: bool,
    /// Its emoji.
    pub emoji: Option<String>,
    /// The color of its tag.
    pub color: FolderColor,
    /// Whether the account made invite links to it (a shared folder).
    pub has_my_invites: bool,
}

/// pyrofork `folder_chat`: the chat of a folder's peer, Saved Messages
/// included, if it came along.
fn folder_chat(
    peer: &enums::InputPeer,
    me: Option<i64>,
    users: &HashMap<i64, enums::User>,
    chats: &HashMap<i64, enums::Chat>,
) -> Option<Chat> {
    let peer: enums::Peer = match peer {
        enums::InputPeer::InputPeerSelf => types::PeerUser { user_id: me? }.into(),
        enums::InputPeer::InputPeerUser(p) => types::PeerUser { user_id: p.user_id }.into(),
        enums::InputPeer::InputPeerUserFromMessage(p) => {
            types::PeerUser { user_id: p.user_id }.into()
        }
        enums::InputPeer::InputPeerChat(p) => types::PeerChat { chat_id: p.chat_id }.into(),
        enums::InputPeer::InputPeerChannel(p) => types::PeerChannel {
            channel_id: p.channel_id,
        }
        .into(),
        enums::InputPeer::InputPeerChannelFromMessage(p) => types::PeerChannel {
            channel_id: p.channel_id,
        }
        .into(),
        enums::InputPeer::InputPeerEmpty => return None,
    };
    Chat::from_peer(&peer, users, chats)
}

impl Folder {
    /// pyrofork `Folder._parse`, with the users and chats of its peers;
    /// `None` for the folder of all chats. `me` is the account's id, for
    /// Saved Messages.
    pub fn from_raw(
        filter: &enums::DialogFilter,
        me: Option<i64>,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Option<Folder> {
        let chats_of = |peers: &[enums::InputPeer]| -> Vec<Chat> {
            peers
                .iter()
                .filter_map(|p| folder_chat(p, me, users, chats))
                .collect()
        };
        let text = |t: &enums::TextWithEntities| {
            let enums::TextWithEntities::TextWithEntities(t) = t;
            (
                Some(t.text.clone()).filter(|t| !t.is_empty()),
                t.entities.iter().map(MessageEntity::from_raw).collect(),
            )
        };
        Some(match filter {
            enums::DialogFilter::DialogFilter(f) => {
                let (title, title_entities) = text(&f.title);
                Folder {
                    id: f.id,
                    title,
                    title_entities,
                    included_chats: chats_of(&f.include_peers),
                    excluded_chats: chats_of(&f.exclude_peers),
                    pinned_chats: chats_of(&f.pinned_peers),
                    contacts: f.contacts,
                    non_contacts: f.non_contacts,
                    groups: f.groups,
                    channels: f.broadcasts,
                    bots: f.bots,
                    exclude_muted: f.exclude_muted,
                    exclude_read: f.exclude_read,
                    exclude_archived: f.exclude_archived,
                    emoji: f.emoticon.clone().filter(|e| !e.is_empty()),
                    color: FolderColor::from_value(f.color),
                    has_my_invites: false,
                }
            }
            enums::DialogFilter::DialogFilterChatlist(f) => {
                let (title, title_entities) = text(&f.title);
                Folder {
                    id: f.id,
                    title,
                    title_entities,
                    included_chats: chats_of(&f.include_peers),
                    excluded_chats: Vec::new(),
                    pinned_chats: chats_of(&f.pinned_peers),
                    contacts: false,
                    non_contacts: false,
                    groups: false,
                    channels: false,
                    bots: false,
                    exclude_muted: false,
                    exclude_read: false,
                    exclude_archived: false,
                    emoji: f.emoticon.clone().filter(|e| !e.is_empty()),
                    color: FolderColor::from_value(f.color),
                    has_my_invites: f.has_my_invites,
                }
            }
            enums::DialogFilter::DialogFilterDefault => return None,
        })
    }

    fn ids(chats: &[Chat]) -> Vec<PeerRef> {
        chats.iter().map(|c| PeerRef::Id(c.id)).collect()
    }

    /// Deletes the folder (pyrofork `Folder.delete`).
    pub async fn delete(&self, client: &Client) -> Result<bool, ClientError> {
        client.delete_folder(self.id).await
    }

    /// Changes the folder (pyrofork `Folder.update`): what `update` leaves
    /// out stays as it is. As pyrofork, the excluded and pinned chats are
    /// kept only when the included chats are too; given included chats
    /// replace all three lists.
    pub async fn update(&self, client: &Client, update: FolderUpdate) -> Result<bool, ClientError> {
        let mut included = update.included_chats;
        let mut excluded = update.excluded_chats;
        let mut pinned = update.pinned_chats;
        if included.is_empty() {
            included = Self::ids(&self.included_chats);
        }
        if included.is_empty() {
            excluded = Self::ids(&self.excluded_chats);
        }
        if included.is_empty() {
            pinned = Self::ids(&self.pinned_chats);
        }
        let title = update
            .title
            .filter(|t| !t.is_empty())
            .or_else(|| self.title.clone())
            .unwrap_or_default();
        let options = crate::methods::folders::UpdateFolderOptions {
            included_chats: included,
            excluded_chats: excluded,
            pinned_chats: pinned,
            contacts: update.contacts || self.contacts,
            non_contacts: update.non_contacts || self.non_contacts,
            groups: update.groups || self.groups,
            channels: update.channels || self.channels,
            bots: update.bots || self.bots,
            exclude_muted: update.exclude_muted || self.exclude_muted,
            exclude_read: update.exclude_read || self.exclude_read,
            exclude_archived: update.exclude_archived || self.exclude_archived,
            emoji: update
                .emoji
                .filter(|e| !e.is_empty())
                .or_else(|| self.emoji.clone()),
            color: update.color.or(Some(self.color)),
            ..Default::default()
        };
        client.update_folder(self.id, &title, options).await
    }

    /// Adds a chat to the folder (pyrofork `Folder.include_chat`).
    pub async fn include_chat(
        &self,
        client: &Client,
        chat: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        let mut included = Self::ids(&self.included_chats);
        included.push(chat.into());
        self.update(
            client,
            FolderUpdate {
                included_chats: included,
                excluded_chats: Self::ids(&self.excluded_chats),
                pinned_chats: Self::ids(&self.pinned_chats),
                ..FolderUpdate::default()
            },
        )
        .await
    }

    /// Excludes a chat from the folder (pyrofork `Folder.exclude_chat`).
    pub async fn exclude_chat(
        &self,
        client: &Client,
        chat: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        let mut excluded = Self::ids(&self.excluded_chats);
        excluded.push(chat.into());
        self.update(
            client,
            FolderUpdate {
                included_chats: Self::ids(&self.included_chats),
                excluded_chats: excluded,
                pinned_chats: Self::ids(&self.pinned_chats),
                ..FolderUpdate::default()
            },
        )
        .await
    }

    /// Changes the color of the folder's tag (pyrofork `Folder.update_color`).
    pub async fn update_color(
        &self,
        client: &Client,
        color: FolderColor,
    ) -> Result<bool, ClientError> {
        self.update(
            client,
            FolderUpdate {
                color: Some(color),
                ..FolderUpdate::default()
            },
        )
        .await
    }

    /// Pins a chat in the folder, including it (pyrofork `Folder.pin_chat`).
    pub async fn pin_chat(
        &self,
        client: &Client,
        chat: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        let chat = chat.into();
        let mut included = Self::ids(&self.included_chats);
        included.push(chat.clone());
        let mut pinned = Self::ids(&self.pinned_chats);
        pinned.push(chat);
        self.update(
            client,
            FolderUpdate {
                included_chats: included,
                excluded_chats: Self::ids(&self.excluded_chats),
                pinned_chats: pinned,
                ..FolderUpdate::default()
            },
        )
        .await
    }

    /// Takes a chat out of the folder's lists (pyrofork `Folder.remove_chat`).
    pub async fn remove_chat(
        &self,
        client: &Client,
        chat: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        let peer = client.resolve_peer(chat).await?;
        let id = input_peer_id(&peer);
        let without = |chats: &[Chat]| -> Vec<PeerRef> {
            chats
                .iter()
                .filter(|c| Some(c.id) != id)
                .map(|c| PeerRef::Id(c.id))
                .collect()
        };
        self.update(
            client,
            FolderUpdate {
                included_chats: without(&self.included_chats),
                excluded_chats: without(&self.excluded_chats),
                pinned_chats: without(&self.pinned_chats),
                ..FolderUpdate::default()
            },
        )
        .await
    }

    /// An invite link to the folder (pyrofork `Folder.export_link`).
    pub async fn export_link(
        &self,
        client: &Client,
    ) -> Result<Option<ExportedFolderLink>, ClientError> {
        client.export_folder_link(self.id).await
    }
}

/// What [`Folder::update`] changes (the arguments of pyrofork's
/// `Folder.update`): empty lists, `None` and false keep the folder's.
#[derive(Debug, Clone, Default)]
pub struct FolderUpdate {
    /// The chats it includes.
    pub included_chats: Vec<PeerRef>,
    /// The chats it excludes.
    pub excluded_chats: Vec<PeerRef>,
    /// Its pinned chats.
    pub pinned_chats: Vec<PeerRef>,
    /// The title.
    pub title: Option<String>,
    /// Include contacts.
    pub contacts: bool,
    /// Include non contacts.
    pub non_contacts: bool,
    /// Include groups.
    pub groups: bool,
    /// Include channels.
    pub channels: bool,
    /// Include bots.
    pub bots: bool,
    /// Exclude muted chats.
    pub exclude_muted: bool,
    /// Exclude read chats.
    pub exclude_read: bool,
    /// Exclude archived chats.
    pub exclude_archived: bool,
    /// The emoji.
    pub emoji: Option<String>,
    /// The color of the tag.
    pub color: Option<FolderColor>,
}

/// An invite link to a folder (pyrofork `ExportedFolderLink`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportedFolderLink {
    /// The link.
    pub link: String,
    /// The title of the folder.
    pub title: Option<String>,
}

impl ExportedFolderLink {
    /// The link of chatlists.exportedChatlistInvite (pyrofork looks for it
    /// on the wrong object and gives `None`, D77).
    pub fn from_raw(r: &enums::chatlists::ExportedChatlistInvite) -> ExportedFolderLink {
        let enums::chatlists::ExportedChatlistInvite::ExportedChatlistInvite(r) = r;
        let enums::ExportedChatlistInvite::ExportedChatlistInvite(invite) = &r.invite;
        ExportedFolderLink {
            link: invite.url.clone(),
            title: Some(invite.title.clone()).filter(|t| !t.is_empty()),
        }
    }
}
