//! The account's chat list (pyrofork `methods/chats/get_dialogs.py` and
//! `get_dialogs_count.py`).

use std::collections::{HashMap, HashSet};

use pyrorust_tl::{enums, functions, types};

use crate::types::{Chat, Dialog, Message};
use crate::utils::peer_id;
use crate::{Client, ClientError};

/// The chat, id and date of a message that isn't empty.
fn message_key(message: &enums::Message) -> Option<(i64, i32, i32)> {
    match message {
        enums::Message::Message(m) => Some((peer_id(&m.peer_id), m.id, m.date)),
        enums::Message::MessageService(m) => Some((peer_id(&m.peer_id), m.id, m.date)),
        enums::Message::MessageEmpty(_) => None,
    }
}

impl Client {
    /// pyrofork `utils.get_offset_peer`: the input peer of `peer` for the
    /// offsets of a list, from the users and chats that came with it or,
    /// for min peers, from the storage; InputPeerEmpty when it can't be
    /// found, so the list goes on without it.
    pub(crate) async fn offset_peer(
        &self,
        peer: &enums::Peer,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> enums::InputPeer {
        match peer {
            enums::Peer::PeerChat(p) => {
                return types::InputPeerChat { chat_id: p.chat_id }.into();
            }
            enums::Peer::PeerUser(p) => {
                if let Some(enums::User::User(u)) = users.get(&p.user_id) {
                    if let (false, Some(access_hash)) = (u.min, u.access_hash) {
                        return types::InputPeerUser {
                            user_id: u.id,
                            access_hash,
                        }
                        .into();
                    }
                }
            }
            enums::Peer::PeerChannel(p) => {
                let found = match chats.get(&p.channel_id) {
                    Some(enums::Chat::Channel(c)) if !c.min => c.access_hash,
                    Some(enums::Chat::ChannelForbidden(c)) => Some(c.access_hash),
                    _ => None,
                };
                if let Some(access_hash) = found {
                    return types::InputPeerChannel {
                        channel_id: p.channel_id,
                        access_hash,
                    }
                    .into();
                }
            }
        }
        self.resolve_peer(peer_id(peer))
            .await
            .unwrap_or(enums::InputPeer::InputPeerEmpty)
    }

    /// The account's chats, most recent first, pinned ones on top (pyrofork
    /// `get_dialogs`; its generator collected, D70): all of them for a
    /// `limit` of 0. A dialog whose chat doesn't come along is left out.
    pub async fn get_dialogs(&self, limit: usize) -> Result<Vec<Dialog>, ClientError> {
        let total = if limit == 0 { (1 << 31) - 1 } else { limit };
        let page = i32::try_from(total.min(100)).unwrap_or(100);
        let mut out = Vec::new();
        let mut offset_date = 0;
        let mut offset_id = 0;
        let mut offset_peer = enums::InputPeer::InputPeerEmpty;
        let mut offset_key: Option<(i32, i32, i64)> = None;
        let mut seen = HashSet::new();
        loop {
            let answer = self
                .invoke_with_sleep_threshold(
                    &functions::messages::GetDialogs {
                        // Pinned dialogs all come on the first page.
                        exclude_pinned: offset_key.is_some(),
                        folder_id: None,
                        offset_date,
                        offset_id,
                        offset_peer: offset_peer.clone(),
                        limit: page,
                        hash: 0,
                    },
                    60,
                )
                .await?;
            let (slice, r) = match answer {
                enums::messages::Dialogs::Dialogs(r) => (
                    false,
                    types::messages::DialogsSlice {
                        count: 0,
                        topics: r.topics,
                        dialogs: r.dialogs,
                        messages: r.messages,
                        chats: r.chats,
                        users: r.users,
                    },
                ),
                enums::messages::Dialogs::DialogsSlice(r) => (true, *r),
                enums::messages::Dialogs::DialogsNotModified(_) => return Ok(out),
            };
            let users = super::chat_members::users_by_id(r.users);
            let chats: HashMap<i64, enums::Chat> = r
                .chats
                .into_iter()
                .filter_map(|c| crate::client::raw_chat_id(&c).map(|id| (id, c)))
                .collect();
            // Messages of different chats can have the same id.
            let top_messages: HashMap<(i64, i32), &enums::Message> = r
                .messages
                .iter()
                .filter_map(|m| message_key(m).map(|(chat, id, _)| ((chat, id), m)))
                .collect();
            let mut last_with_message = None;
            for dialog in &r.dialogs {
                // The folder of archived chats.
                let enums::Dialog::Dialog(dialog) = dialog else {
                    continue;
                };
                let chat_id = peer_id(&dialog.peer);
                let top_message = top_messages.get(&(chat_id, dialog.top_message)).copied();
                // The next page starts after the last dialog whose top
                // message came along.
                if let Some(m) = top_message {
                    last_with_message = Some((&dialog.peer, m));
                }
                // A dialog can come again on the next page.
                if seen.contains(&chat_id) {
                    continue;
                }
                let Some(chat) = Chat::from_peer(&dialog.peer, &users, &chats) else {
                    tracing::debug!(chat_id, "dialog left out: its chat didn't come along");
                    continue;
                };
                seen.insert(chat_id);
                let parsed = match top_message {
                    Some(raw) => {
                        let message = Message::from_raw(raw, &users, &chats);
                        Some(self.complete_message(raw, message, &users, &chats).await)
                    }
                    None => None,
                };
                out.push(Dialog::from_raw(dialog, chat, parsed));
                if out.len() >= total {
                    return Ok(out);
                }
            }
            // All of them at once, or a page without a dialog with its top
            // message, is the end of the list; a short page isn't.
            let Some((peer, top_message)) = last_with_message.filter(|_| slice) else {
                return Ok(out);
            };
            let Some((chat, id, date)) = message_key(top_message) else {
                return Ok(out);
            };
            let next_key = (date, id, chat);
            // The same page again: asking once more would never end.
            if offset_key == Some(next_key) {
                return Ok(out);
            }
            offset_key = Some(next_key);
            offset_date = date;
            offset_id = id;
            offset_peer = self.offset_peer(peer, &users, &chats).await;
        }
    }

    /// How many chats the account has, or how many are pinned (pyrofork
    /// `get_dialogs_count`).
    pub async fn get_dialogs_count(&self, pinned_only: bool) -> Result<usize, ClientError> {
        if pinned_only {
            let enums::messages::PeerDialogs::PeerDialogs(r) = self
                .invoke(&functions::messages::GetPinnedDialogs { folder_id: 0 })
                .await?;
            return Ok(r.dialogs.len());
        }
        let answer = self
            .invoke(&functions::messages::GetDialogs {
                exclude_pinned: false,
                folder_id: None,
                offset_date: 0,
                offset_id: 0,
                offset_peer: enums::InputPeer::InputPeerEmpty,
                limit: 1,
                hash: 0,
            })
            .await?;
        Ok(match answer {
            enums::messages::Dialogs::Dialogs(r) => r.dialogs.len(),
            enums::messages::Dialogs::DialogsSlice(r) => usize::try_from(r.count).unwrap_or(0),
            enums::messages::Dialogs::DialogsNotModified(r) => {
                usize::try_from(r.count).unwrap_or(0)
            }
        })
    }
}
