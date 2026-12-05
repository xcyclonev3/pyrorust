//! Chat folders (pyrofork `methods/chats/get_folders.py`,
//! `update_folder.py`, `delete_folder.py` and `export_folder_link.py`).

use std::collections::HashMap;

use pyrorust_tl::{enums, functions, types};

use crate::parser::ParseMode;
use crate::types::{ExportedFolderLink, Folder, FolderColor, MessageEntity};
use crate::utils::{get_channel_id, input_peer_id};
use crate::SendOptions;
use crate::{Client, ClientError, PeerRef};

/// What [`Client::update_folder`] sets besides the title (the arguments of
/// pyrofork's `update_folder`).
#[derive(Debug, Clone, Default)]
pub struct UpdateFolderOptions {
    /// The entities of the title, instead of parsing it.
    pub title_entities: Option<Vec<MessageEntity>>,
    /// The chats it includes.
    pub included_chats: Vec<PeerRef>,
    /// The chats it excludes.
    pub excluded_chats: Vec<PeerRef>,
    /// Its pinned chats.
    pub pinned_chats: Vec<PeerRef>,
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
    /// The color of the tag.
    pub color: Option<FolderColor>,
    /// The emoji.
    pub emoji: Option<String>,
    /// How the title is parsed (the client's default if `None`).
    pub parse_mode: Option<ParseMode>,
}

/// pyrofork `folder_peer_id`: the id of a folder's chat, Saved Messages
/// included.
fn folder_peer_id(peer: &enums::InputPeer, me: Option<i64>) -> Option<i64> {
    match peer {
        enums::InputPeer::InputPeerSelf => me,
        enums::InputPeer::InputPeerUserFromMessage(p) => Some(p.user_id),
        enums::InputPeer::InputPeerChannelFromMessage(p) => Some(get_channel_id(p.channel_id)),
        other => input_peer_id(other),
    }
}

fn folder_peers(filter: &enums::DialogFilter) -> Vec<&enums::InputPeer> {
    match filter {
        enums::DialogFilter::DialogFilter(f) => f
            .pinned_peers
            .iter()
            .chain(&f.include_peers)
            .chain(&f.exclude_peers)
            .collect(),
        enums::DialogFilter::DialogFilterChatlist(f) => {
            f.pinned_peers.iter().chain(&f.include_peers).collect()
        }
        enums::DialogFilter::DialogFilterDefault => Vec::new(),
    }
}

fn filter_id(filter: &enums::DialogFilter) -> Option<i32> {
    match filter {
        enums::DialogFilter::DialogFilter(f) => Some(f.id),
        enums::DialogFilter::DialogFilterChatlist(f) => Some(f.id),
        enums::DialogFilter::DialogFilterDefault => None,
    }
}

impl Client {
    /// pyrofork `read_peer_dialogs`: the users and chats of `peers`. A chat
    /// that can't be opened anymore makes Telegram refuse them all: they
    /// are then asked for in halves, and only those it refuses left out.
    async fn read_peer_dialogs(
        &self,
        peers: &[enums::InputPeer],
        users: &mut HashMap<i64, enums::User>,
        chats: &mut HashMap<i64, enums::Chat>,
    ) -> Result<(), ClientError> {
        // The halves still to ask for, the first on top.
        let mut pending = vec![peers];
        while let Some(peers) = pending.pop() {
            let request = functions::messages::GetPeerDialogs {
                peers: peers
                    .iter()
                    .map(|p| types::InputDialogPeer { peer: p.clone() }.into())
                    .collect(),
            };
            match self.invoke(&request).await {
                Ok(enums::messages::PeerDialogs::PeerDialogs(r)) => {
                    users.extend(super::chat_members::users_by_id(r.users));
                    chats.extend(
                        r.chats
                            .into_iter()
                            .filter_map(|c| crate::client::raw_chat_id(&c).map(|id| (id, c))),
                    );
                }
                Err(e) if e.rpc().is_some_and(|r| matches!(r.code, 400 | 403 | 406)) => {
                    if peers.len() > 1 {
                        let (first, second) = peers.split_at(peers.len() / 2);
                        pending.push(second);
                        pending.push(first);
                    }
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// The folders with these ids, or all of them; their chats are read
    /// with them.
    async fn folders(&self, folder_ids: Option<&[i32]>) -> Result<Vec<Folder>, ClientError> {
        let enums::messages::DialogFilters::DialogFilters(r) = self
            .invoke(&functions::messages::GetDialogFilters {})
            .await?;
        let raw_folders: Vec<&enums::DialogFilter> = r
            .filters
            .iter()
            .filter(|f| {
                filter_id(f).is_some_and(|id| folder_ids.is_none_or(|ids| ids.contains(&id)))
            })
            .collect();
        let me = self.me().map(|u| u.id);
        // One peer a chat, where it came first.
        let mut peers: Vec<enums::InputPeer> = Vec::new();
        let mut at: HashMap<i64, usize> = HashMap::new();
        for folder in &raw_folders {
            for peer in folder_peers(folder) {
                let Some(id) = folder_peer_id(peer, me) else {
                    continue;
                };
                match at.get(&id) {
                    Some(&i) => peers[i] = peer.clone(),
                    None => {
                        at.insert(id, peers.len());
                        peers.push(peer.clone());
                    }
                }
            }
        }
        let mut users = HashMap::new();
        let mut chats = HashMap::new();
        for page in peers.chunks(100) {
            self.read_peer_dialogs(page, &mut users, &mut chats).await?;
        }
        Ok(raw_folders
            .into_iter()
            .filter_map(|f| Folder::from_raw(f, me, &users, &chats))
            .collect())
    }

    /// The account's folders with these ids, or all of them (pyrofork
    /// `get_folders` with a list of ids or none; empty where pyrofork
    /// gives `None`).
    pub async fn get_folders(
        &self,
        folder_ids: Option<&[i32]>,
    ) -> Result<Vec<Folder>, ClientError> {
        self.folders(folder_ids).await
    }

    /// One folder of the account (pyrofork `get_folders` with one id: the
    /// chats of all folders are read).
    pub async fn get_folder(&self, folder_id: i32) -> Result<Option<Folder>, ClientError> {
        Ok(self
            .folders(None)
            .await?
            .into_iter()
            .find(|f| f.id == folder_id))
    }

    /// Makes or changes a folder (pyrofork `update_folder`).
    pub async fn update_folder(
        &self,
        folder_id: i32,
        title: &str,
        options: UpdateFolderOptions,
    ) -> Result<bool, ClientError> {
        let (text, entities) = self.parse_text(
            title,
            &SendOptions {
                parse_mode: options.parse_mode,
                entities: options.title_entities.clone(),
                ..SendOptions::default()
            },
        )?;
        let mut resolve = Vec::new();
        for list in [
            &options.pinned_chats,
            &options.included_chats,
            &options.excluded_chats,
        ] {
            let mut peers = Vec::with_capacity(list.len());
            for chat in list {
                peers.push(self.resolve_peer(chat.clone()).await?);
            }
            resolve.push(peers);
        }
        let exclude_peers = resolve.pop().unwrap_or_default();
        let include_peers = resolve.pop().unwrap_or_default();
        let pinned_peers = resolve.pop().unwrap_or_default();
        self.invoke(&functions::messages::UpdateDialogFilter {
            id: folder_id,
            filter: Some(
                types::DialogFilter {
                    contacts: options.contacts,
                    non_contacts: options.non_contacts,
                    groups: options.groups,
                    broadcasts: options.channels,
                    bots: options.bots,
                    exclude_muted: options.exclude_muted,
                    exclude_read: options.exclude_read,
                    exclude_archived: options.exclude_archived,
                    title_noanimate: false,
                    id: folder_id,
                    title: types::TextWithEntities {
                        text,
                        entities: entities.unwrap_or_default(),
                    }
                    .into(),
                    emoticon: options.emoji,
                    color: options.color.and_then(FolderColor::value),
                    pinned_peers,
                    include_peers,
                    exclude_peers,
                }
                .into(),
            ),
        })
        .await
    }

    /// Deletes a folder (pyrofork `delete_folder`).
    pub async fn delete_folder(&self, folder_id: i32) -> Result<bool, ClientError> {
        self.invoke(&functions::messages::UpdateDialogFilter {
            id: folder_id,
            filter: None,
        })
        .await
    }

    /// An invite link to a folder, sharing its included chats (pyrofork
    /// `export_folder_link`); `None` without the folder.
    pub async fn export_folder_link(
        &self,
        folder_id: i32,
    ) -> Result<Option<ExportedFolderLink>, ClientError> {
        let Some(folder) = self.get_folder(folder_id).await? else {
            return Ok(None);
        };
        // As pyrofork: the included chats again for excluded or pinned ones.
        let mut chats = folder.included_chats.clone();
        if !folder.excluded_chats.is_empty() {
            chats.extend(folder.included_chats.iter().cloned());
        }
        if !folder.pinned_chats.is_empty() {
            chats.extend(folder.included_chats.iter().cloned());
        }
        let mut peers = Vec::with_capacity(chats.len());
        for chat in &chats {
            peers.push(self.resolve_peer(chat.id).await?);
        }
        let r = self
            .invoke(&functions::chatlists::ExportChatlistInvite {
                chatlist: types::InputChatlistDialogFilter {
                    filter_id: folder_id,
                }
                .into(),
                title: folder.title.unwrap_or_default(),
                peers,
            })
            .await?;
        Ok(Some(ExportedFolderLink::from_raw(&r)))
    }
}
