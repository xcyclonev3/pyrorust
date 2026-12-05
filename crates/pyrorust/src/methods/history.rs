//! The messages of a chat (pyrofork `methods/messages/get_chat_history.py`
//! and `get_chat_history_count.py`).

use pyrorust_tl::{enums, functions};

use crate::methods::messages::RawMessages;
use crate::types::Message;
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

/// pyrofork's `sleep_threshold` of each page of `get_chat_history`.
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
        Ok(match answer {
            enums::messages::Messages::Messages(m) => {
                i32::try_from(m.messages.len()).unwrap_or(i32::MAX)
            }
            enums::messages::Messages::MessagesSlice(m) => m.count,
            enums::messages::Messages::ChannelMessages(m) => m.count,
            enums::messages::Messages::MessagesNotModified(m) => m.count,
        })
    }
}
