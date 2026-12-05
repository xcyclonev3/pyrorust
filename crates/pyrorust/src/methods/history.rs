//! The messages of a chat, searches in it, reading and deleting its history
//! and its scheduled messages (pyrofork `methods/messages/get_chat_history.py`,
//! `get_chat_history_count.py`, `search_messages.py`,
//! `search_messages_count.py`, `read_chat_history.py`,
//! `delete_chat_history.py`, `get_scheduled_messages.py` and
//! `delete_scheduled_messages.py`).

use pyrorust_tl::{enums, functions, types};

use crate::methods::messages::{GetMessagesOptions, MessageIds, RawMessages};
use crate::types::{Message, MessagesFilter};
use crate::{Client, ClientError, PeerRef};

/// Options of [`Client::get_chat_history`], as pyrofork's keyword
/// arguments.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GetChatHistoryOptions {
    /// At most this many messages; 0 for all of them.
    pub limit: usize,
    /// Skips this many messages (negative to get newer ones); kept for
    /// every page, as pyrofork.
    pub offset: i32,
    /// Starts from this message (0: the newest one).
    pub offset_id: i32,
    /// Starts from the messages before this date (unix time, 0: now).
    pub offset_date: i32,
    /// Only messages with a greater id.
    pub min_id: i32,
    /// Only messages with a smaller id.
    pub max_id: i32,
    /// Reverses each page (pyrofork `reverse`).
    pub reverse: bool,
}

/// Options of [`Client::search_messages`] and
/// [`Client::search_messages_count`], as pyrofork's keyword arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchMessagesOptions {
    /// The text looked for (empty: any message of the filter's kind).
    pub query: String,
    /// Skips this many messages (search_messages only).
    pub offset: i32,
    /// The kind of messages.
    pub filter: MessagesFilter,
    /// At most this many messages; 0 for all of them (search_messages
    /// only).
    pub limit: usize,
    /// Only the messages this user sent.
    pub from_user: Option<PeerRef>,
    /// Only the messages of this thread or forum topic.
    pub thread_id: Option<i32>,
}

/// Options of [`Client::delete_chat_history`], as pyrofork's keyword
/// arguments.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DeleteChatHistoryOptions {
    /// Only the messages up to this one (0: all of them).
    pub max_id: i32,
    /// For everyone, not only for this account.
    pub revoke: bool,
    /// Only clears the history (not in channels and supergroups).
    pub just_clear: bool,
    /// Only the messages sent from this date (unix time; not in channels
    /// and supergroups).
    pub min_date: Option<i32>,
    /// Only the messages sent up to this date (unix time; not in channels
    /// and supergroups).
    pub max_date: Option<i32>,
}

/// pyrofork's `sleep_threshold` of each page of `get_chat_history` and
/// `search_messages`.
const HISTORY_SLEEP_THRESHOLD: i64 = 60;

impl Client {
    /// The messages of a chat, newest first, read by pages of 100 (pyrofork
    /// `get_chat_history`, its generator collected as D70); a page is read
    /// from the last message of the previous one, until a page is empty or
    /// `limit` messages came. Replied messages aren't read.
    pub async fn get_chat_history(
        &self,
        chat: impl Into<PeerRef>,
        options: GetChatHistoryOptions,
    ) -> Result<Vec<Message>, ClientError> {
        let chat = chat.into();
        let total = if options.limit == 0 {
            (1 << 31) - 1
        } else {
            options.limit
        };
        let limit = i32::try_from(total.min(100)).unwrap_or(100);
        let mut offset_id = options.offset_id;
        let mut out = Vec::new();
        loop {
            let peer = self.resolve_peer(chat.clone()).await?;
            let answer = self
                .invoke_with_sleep_threshold(
                    &functions::messages::GetHistory {
                        peer,
                        offset_id,
                        offset_date: options.offset_date,
                        add_offset: options.offset,
                        limit,
                        max_id: options.max_id,
                        min_id: options.min_id,
                        hash: 0,
                    },
                    HISTORY_SLEEP_THRESHOLD,
                )
                .await?;
            let mut raw = RawMessages::from(answer);
            if options.reverse {
                raw.messages.reverse();
            }
            let messages = self.parse_messages(raw, 0, HISTORY_SLEEP_THRESHOLD).await?;
            let Some(last) = messages.last() else {
                return Ok(out);
            };
            offset_id = last.id;
            for message in messages {
                out.push(message);
                if out.len() >= total {
                    return Ok(out);
                }
            }
        }
    }

    /// How many messages a chat has (pyrofork `get_chat_history_count`):
    /// the count Telegram gives with one message, or the number of
    /// messages when it gives them all.
    pub async fn get_chat_history_count(
        &self,
        chat: impl Into<PeerRef>,
    ) -> Result<i32, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let answer = self
            .invoke(&functions::messages::GetHistory {
                peer,
                offset_id: 0,
                offset_date: 0,
                add_offset: 0,
                limit: 1,
                max_id: 0,
                min_id: 0,
                hash: 0,
            })
            .await?;
        Ok(messages_count(answer))
    }

    /// pyrofork's messages.search of `search_messages` and
    /// `search_messages_count`.
    async fn search_request(
        &self,
        chat: PeerRef,
        options: &SearchMessagesOptions,
        add_offset: i32,
        limit: i32,
    ) -> Result<functions::messages::Search, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let from_id = match options.from_user.clone() {
            Some(user) => Some(self.resolve_peer(user).await?),
            None => None,
        };
        Ok(functions::messages::Search {
            peer,
            q: options.query.clone(),
            from_id,
            saved_peer_id: None,
            saved_reaction: None,
            top_msg_id: options.thread_id,
            filter: options.filter.to_raw(),
            min_date: 0,
            max_date: 0,
            offset_id: 0,
            add_offset,
            limit,
            max_id: 0,
            min_id: 0,
            hash: 0,
        })
    }

    /// The messages of a chat with a text, of a kind or from a user,
    /// newest first, read by pages of 100 (pyrofork `search_messages`, its
    /// generator collected as D70); each page is read after the messages
    /// already read, until a page is empty or `limit` messages came.
    /// Replied messages aren't read.
    pub async fn search_messages(
        &self,
        chat: impl Into<PeerRef>,
        options: SearchMessagesOptions,
    ) -> Result<Vec<Message>, ClientError> {
        let chat = chat.into();
        let total = if options.limit == 0 {
            (1 << 31) - 1
        } else {
            options.limit
        };
        let limit = i32::try_from(total.min(100)).unwrap_or(100);
        let mut offset = options.offset;
        let mut out = Vec::new();
        loop {
            let request = self
                .search_request(chat.clone(), &options, offset, limit)
                .await?;
            let answer = self
                .invoke_with_sleep_threshold(&request, HISTORY_SLEEP_THRESHOLD)
                .await?;
            let messages = self
                .parse_messages(RawMessages::from(answer), 0, HISTORY_SLEEP_THRESHOLD)
                .await?;
            if messages.is_empty() {
                return Ok(out);
            }
            offset += i32::try_from(messages.len()).unwrap_or(i32::MAX);
            for message in messages {
                out.push(message);
                if out.len() >= total {
                    return Ok(out);
                }
            }
        }
    }

    /// How many messages of a chat a search finds (pyrofork
    /// `search_messages_count`; `offset` and `limit` aren't used): the
    /// count Telegram gives with one message, or the number of messages
    /// when it gives them all.
    pub async fn search_messages_count(
        &self,
        chat: impl Into<PeerRef>,
        options: SearchMessagesOptions,
    ) -> Result<i32, ClientError> {
        let request = self.search_request(chat.into(), &options, 0, 1).await?;
        Ok(messages_count(self.invoke(&request).await?))
    }

    /// Marks the messages of a chat up to `max_id` (0: all of them) as read
    /// (pyrofork `read_chat_history`): channels.readHistory in channels
    /// and supergroups, messages.readHistory elsewhere.
    pub async fn read_chat_history(
        &self,
        chat: impl Into<PeerRef>,
        max_id: i32,
    ) -> Result<bool, ClientError> {
        match self.resolve_peer(chat).await? {
            enums::InputPeer::InputPeerChannel(c) => {
                self.invoke(&functions::channels::ReadHistory {
                    channel: types::InputChannel {
                        channel_id: c.channel_id,
                        access_hash: c.access_hash,
                    }
                    .into(),
                    max_id,
                })
                .await?;
            }
            peer => {
                self.invoke(&functions::messages::ReadHistory { peer, max_id })
                    .await?;
            }
        }
        Ok(true)
    }

    /// Deletes the history of a chat (pyrofork `delete_chat_history`):
    /// channels.deleteHistory in channels and supergroups, giving how many
    /// messages the first update of the answer deletes; messages.deleteHistory
    /// elsewhere, giving its `pts_count`.
    pub async fn delete_chat_history(
        &self,
        chat: impl Into<PeerRef>,
        options: DeleteChatHistoryOptions,
    ) -> Result<i32, ClientError> {
        match self.resolve_peer(chat).await? {
            enums::InputPeer::InputPeerChannel(c) => {
                let updates = self
                    .invoke(&functions::channels::DeleteHistory {
                        for_everyone: options.revoke,
                        channel: types::InputChannel {
                            channel_id: c.channel_id,
                            access_hash: c.access_hash,
                        }
                        .into(),
                        max_id: options.max_id,
                    })
                    .await?;
                let first = match &updates {
                    enums::Updates::Updates(u) => u.updates.first(),
                    enums::Updates::UpdatesCombined(u) => u.updates.first(),
                    _ => None,
                };
                let deleted = match first {
                    Some(enums::Update::UpdateDeleteChannelMessages(u)) => u.messages.len(),
                    Some(enums::Update::UpdateDeleteMessages(u)) => u.messages.len(),
                    _ => 0,
                };
                Ok(i32::try_from(deleted).unwrap_or(i32::MAX))
            }
            peer => {
                let enums::messages::AffectedHistory::AffectedHistory(r) = self
                    .invoke(&functions::messages::DeleteHistory {
                        just_clear: options.just_clear,
                        revoke: options.revoke,
                        peer,
                        max_id: options.max_id,
                        min_date: options.min_date,
                        max_date: options.max_date,
                    })
                    .await?;
                Ok(r.pts_count)
            }
        }
    }

    /// Scheduled messages of a chat (pyrofork `get_scheduled_messages`,
    /// flood waits all waited out). As pyrofork's `parse_messages` with
    /// `is_scheduled`, the message each one replies to in its chat (not an
    /// external reply) is read on its own, without its replies.
    pub async fn get_scheduled_messages(
        &self,
        chat: impl Into<PeerRef>,
        message_ids: impl IntoIterator<Item = i32>,
    ) -> Result<Vec<Message>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let answer = self
            .invoke_with_sleep_threshold(
                &functions::messages::GetScheduledMessages {
                    peer,
                    id: message_ids.into_iter().collect(),
                },
                -1,
            )
            .await?;
        let raw = RawMessages::from(answer);
        let external: Vec<bool> = raw
            .messages
            .iter()
            .map(|m| {
                matches!(m, enums::Message::Message(m) if matches!(
                    &m.reply_to,
                    Some(enums::MessageReplyHeader::MessageReplyHeader(h)) if h.reply_from.is_some()
                ))
            })
            .collect();
        let mut messages = self.parse_messages(raw, 0, -1).await?;
        for (message, external) in messages.iter_mut().zip(external) {
            let (false, Some(reply_id), Some(chat)) =
                (external, message.reply_to_message_id, message.chat.as_ref())
            else {
                continue;
            };
            let replied = self
                .get_messages(
                    chat.id,
                    MessageIds::Ids(vec![reply_id]),
                    GetMessagesOptions {
                        replies: 0,
                        sleep_threshold: -1,
                    },
                )
                .await?;
            message.reply_to_message = replied.into_iter().next().map(Box::new);
        }
        Ok(messages)
    }

    /// Deletes scheduled messages of a chat; the ids the answer says were
    /// deleted (pyrofork `delete_scheduled_messages`; none when Telegram
    /// answers that there were too many updates).
    pub async fn delete_scheduled_messages(
        &self,
        chat: impl Into<PeerRef>,
        message_ids: impl IntoIterator<Item = i32>,
    ) -> Result<Vec<i32>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let answer = self
            .invoke(&functions::messages::DeleteScheduledMessages {
                peer,
                id: message_ids.into_iter().collect(),
            })
            .await?;
        let updates = match answer {
            enums::Updates::Updates(u) => u.updates,
            enums::Updates::UpdatesCombined(u) => u.updates,
            enums::Updates::UpdateShort(u) => vec![u.update],
            _ => Vec::new(),
        };
        Ok(updates
            .into_iter()
            .filter_map(|u| match u {
                enums::Update::UpdateDeleteScheduledMessages(u) => Some(u.messages),
                _ => None,
            })
            .flatten()
            .collect())
    }

    /// The latest messages of a user's personal channel (pyrofork
    /// `get_personal_chat_history`), replied messages not read. A limit that
    /// isn't positive, or something not a user, is `InvalidArgument`.
    pub async fn get_personal_chat_history(
        &self,
        user: impl Into<PeerRef>,
        limit: i32,
    ) -> Result<Vec<Message>, ClientError> {
        if limit <= 0 {
            return Err(ClientError::InvalidArgument("The limit must be positive."));
        }
        let peer = self.resolve_peer(user).await?;
        let user_id = crate::utils::input_user(&peer).ok_or(ClientError::InvalidArgument(
            "the user id must belong to a user",
        ))?;
        let answer = self
            .invoke(&functions::messages::GetPersonalChannelHistory {
                user_id,
                limit,
                // Like TDLib: the latest messages.
                max_id: i32::MAX,
                min_id: 0,
                hash: 0,
            })
            .await?;
        self.parse_messages(RawMessages::from(answer), 0, 0).await
    }
}

/// pyrofork's count of a messages.Messages answer: its `count`, or the
/// number of messages when it has none.
pub(crate) fn messages_count(answer: enums::messages::Messages) -> i32 {
    match answer {
        enums::messages::Messages::Messages(m) => {
            i32::try_from(m.messages.len()).unwrap_or(i32::MAX)
        }
        enums::messages::Messages::MessagesSlice(m) => m.count,
        enums::messages::Messages::ChannelMessages(m) => m.count,
        enums::messages::Messages::MessagesNotModified(m) => m.count,
    }
}
