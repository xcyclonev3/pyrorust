//! Searches across chats (pyrofork `methods/messages/search_global.py`,
//! `search_global_count.py`, `search_global_hashtag_messages.py` and
//! `search_global_hashtag_messages_count.py`).

use pyrorust_tl::{enums, functions, types};

use crate::methods::chat_members::{chats_by_id, users_by_id};
use crate::methods::history::messages_count;
use crate::methods::messages::RawMessages;
use crate::types::{Message, MessagesFilter};
use crate::utils::peer_id;
use crate::{Client, ClientError, PeerRef};

/// Options of [`Client::search_global`] and [`Client::search_global_count`],
/// as pyrofork's keyword arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchGlobalOptions {
    /// The text looked for.
    pub query: String,
    /// The kind of messages.
    pub filter: MessagesFilter,
    /// Only in channels.
    pub channels_only: bool,
    /// Only in groups.
    pub groups_only: bool,
    /// Only in private chats.
    pub users_only: bool,
    /// At most this many messages; 0 for all of them (search_global only).
    pub limit: usize,
    /// Only in the chats of this community.
    pub community: Option<PeerRef>,
}

/// pyrofork's `sleep_threshold` of each page of the global searches.
const SEARCH_SLEEP_THRESHOLD: i64 = 60;

/// pyrofork `utils.get_next_search_offsets`: the rate, peer and id of the
/// page after a page of global search results, with the key that tells
/// when a page comes again.
struct NextOffsets {
    rate: i32,
    peer: enums::InputPeer,
    id: i32,
    key: (Option<i32>, i32, i64, i32),
}

/// pyrofork's total of a global search: `limit` messages, or all of them.
fn search_total(limit: usize) -> (usize, i32) {
    let total = if limit == 0 { 1 << 31 } else { limit };
    (total, i32::try_from(total.min(100)).unwrap_or(100))
}

impl Client {
    /// pyrofork `get_input_community`: the channel of a community.
    async fn input_community(
        &self,
        community: Option<PeerRef>,
    ) -> Result<Option<enums::InputChannel>, ClientError> {
        let Some(community) = community else {
            return Ok(None);
        };
        match self.resolve_peer(community).await? {
            enums::InputPeer::InputPeerChannel(c) => Ok(Some(
                types::InputChannel {
                    channel_id: c.channel_id,
                    access_hash: c.access_hash,
                }
                .into(),
            )),
            _ => Err(ClientError::InvalidArgument(
                "The community_id must belong to a community.",
            )),
        }
    }

    /// pyrofork `utils.get_next_search_offsets`, from the raw messages of
    /// the page (a parsed message can lack its chat or date): `None` at
    /// the end, when the results all came at once (anything but a slice)
    /// or the page has no message.
    async fn next_search_offsets(&self, answer: &enums::messages::Messages) -> Option<NextOffsets> {
        let enums::messages::Messages::MessagesSlice(r) = answer else {
            return None;
        };
        let (date, peer, id) = r.messages.iter().rev().find_map(|m| match m {
            enums::Message::Message(m) => Some((m.date, &m.peer_id, m.id)),
            enums::Message::MessageService(m) => Some((m.date, &m.peer_id, m.id)),
            enums::Message::MessageEmpty(_) => None,
        })?;
        let users = users_by_id(r.users.clone());
        let chats = chats_by_id(r.chats.clone());
        Some(NextOffsets {
            rate: r.next_rate.unwrap_or(date),
            peer: self.offset_peer(peer, &users, &chats).await,
            id,
            key: (r.next_rate, date, peer_id(peer), id),
        })
    }

    /// Reads the pages of a global search, from `request(rate, peer, id)`,
    /// as pyrofork's search_global and search_global_hashtag_messages: the
    /// messages of each page, then the page after its last message, until
    /// `total` messages, a page that ends the results or the same page
    /// again.
    async fn search_pages<R, F>(
        &self,
        total: usize,
        mut offsets: (i32, enums::InputPeer, i32),
        request: F,
    ) -> Result<Vec<Message>, ClientError>
    where
        R: pyrorust_tl::RemoteCall<Return = enums::messages::Messages>,
        F: Fn(i32, enums::InputPeer, i32) -> R,
    {
        let mut out = Vec::new();
        let mut key = None;
        loop {
            let (rate, peer, id) = offsets;
            let answer = self
                .invoke_with_sleep_threshold(&request(rate, peer, id), SEARCH_SLEEP_THRESHOLD)
                .await?;
            let page = RawMessages::from(answer.clone());
            for message in self.parse_messages(page, 0, SEARCH_SLEEP_THRESHOLD).await? {
                out.push(message);
                if out.len() >= total {
                    return Ok(out);
                }
            }
            let Some(next) = self.next_search_offsets(&answer).await else {
                return Ok(out);
            };
            if key == Some(next.key) {
                return Ok(out);
            }
            key = Some(next.key);
            offsets = (next.rate, next.peer, next.id);
        }
    }

    /// The messages of all chats with a text or of a kind, newest first,
    /// read by pages of 100 (pyrofork `search_global`, its generator
    /// collected as D70). Replied messages aren't read.
    pub async fn search_global(
        &self,
        options: SearchGlobalOptions,
    ) -> Result<Vec<Message>, ClientError> {
        let community = self.input_community(options.community.clone()).await?;
        let (total, limit) = search_total(options.limit);
        self.search_pages(
            total,
            (0, enums::InputPeer::InputPeerEmpty, 0),
            |offset_rate, offset_peer, offset_id| functions::messages::SearchGlobal {
                broadcasts_only: options.channels_only,
                groups_only: options.groups_only,
                users_only: options.users_only,
                folder_id: None,
                community: community.clone(),
                q: options.query.clone(),
                filter: options.filter.to_raw(),
                min_date: 0,
                max_date: 0,
                offset_rate,
                offset_peer,
                offset_id,
                limit,
            },
        )
        .await
    }

    /// How many messages a global search finds (pyrofork
    /// `search_global_count`; `limit` isn't used): the count Telegram
    /// gives with one message, or the number of messages when it gives them
    /// all.
    pub async fn search_global_count(
        &self,
        options: SearchGlobalOptions,
    ) -> Result<i32, ClientError> {
        let community = self.input_community(options.community).await?;
        let answer = self
            .invoke(&functions::messages::SearchGlobal {
                broadcasts_only: options.channels_only,
                groups_only: options.groups_only,
                users_only: options.users_only,
                folder_id: None,
                community,
                q: options.query,
                filter: options.filter.to_raw(),
                min_date: 0,
                max_date: 0,
                offset_rate: 0,
                offset_peer: enums::InputPeer::InputPeerEmpty,
                offset_id: 0,
                limit: 1,
            })
            .await?;
        Ok(messages_count(answer))
    }

    /// The public posts of channels with a hashtag, newest first, read by
    /// pages of 100 from `offset_id` and `offset_date` (unix time, 0: now)
    /// (pyrofork `search_global_hashtag_messages`, its generator collected
    /// as D70; `limit` 0 for all of them).
    pub async fn search_global_hashtag_messages(
        &self,
        hashtag: &str,
        offset_id: i32,
        offset_date: i32,
        limit: usize,
    ) -> Result<Vec<Message>, ClientError> {
        let (total, limit) = search_total(limit);
        self.search_pages(
            total,
            (offset_date, enums::InputPeer::InputPeerEmpty, offset_id),
            |offset_rate, offset_peer, offset_id| functions::channels::SearchPosts {
                hashtag: Some(hashtag.to_string()),
                query: None,
                offset_rate,
                offset_peer,
                offset_id,
                limit,
                allow_paid_stars: None,
            },
        )
        .await
    }

    /// How many public posts of channels have a hashtag (pyrofork
    /// `search_global_hashtag_messages_count`).
    pub async fn search_global_hashtag_messages_count(
        &self,
        hashtag: &str,
    ) -> Result<i32, ClientError> {
        let answer = self
            .invoke(&functions::channels::SearchPosts {
                hashtag: Some(hashtag.to_string()),
                query: None,
                offset_rate: 0,
                offset_peer: enums::InputPeer::InputPeerEmpty,
                offset_id: 0,
                limit: 1,
                allow_paid_stars: None,
            })
            .await?;
        Ok(messages_count(answer))
    }
}
