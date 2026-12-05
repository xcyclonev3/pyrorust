//! Discussion threads, read receipts and starting bots (pyrofork
//! `methods/messages/get_discussion_message.py`,
//! `get_discussion_replies.py`, `get_discussion_replies_count.py`,
//! `get_message_read_participants.py` and `start_bot.py`).

use std::collections::HashMap;

use pyrorust_tl::{enums, functions};

use crate::client::{random_id, raw_chat_id};
use crate::methods::chat_members::users_by_id;
use crate::methods::history::messages_count;
use crate::methods::messages::RawMessages;
use crate::types::{Message, ReadParticipant};
use crate::utils::input_user;
use crate::{Client, ClientError, PeerRef, SendOptions};

impl Client {
    /// The first message of the discussion of a channel post or of a
    /// thread in a group (pyrofork `get_discussion_message`): reply to it to
    /// comment the post or continue the thread. It's read as pyrofork's
    /// `Message._parse` (with the message it replies to); an answer without
    /// messages is `UnexpectedAnswer` (pyrofork: IndexError).
    pub async fn get_discussion_message(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
    ) -> Result<Message, ClientError> {
        let enums::messages::DiscussionMessage::DiscussionMessage(r) = self
            .invoke(&functions::messages::GetDiscussionMessage {
                peer: self.resolve_peer(chat).await?,
                msg_id: message_id,
            })
            .await?;
        let raw = r.messages.first().ok_or(ClientError::UnexpectedAnswer(
            "a discussion without messages",
        ))?;
        let users = users_by_id(r.users.clone());
        let chats: HashMap<i64, enums::Chat> = r
            .chats
            .iter()
            .filter_map(|c| raw_chat_id(c).map(|id| (id, c.clone())))
            .collect();
        let message = Message::from_raw(raw, &users, &chats);
        Ok(self.complete_message(raw, message, &users, &chats).await)
    }

    /// The replies of a discussion thread, newest first, read by pages of
    /// 100 (pyrofork `get_discussion_replies`, its generator collected as
    /// D70): each page from the number of replies read so far, until a page
    /// is empty or `limit` replies came (0: all). Replied messages aren't
    /// read.
    pub async fn get_discussion_replies(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        limit: usize,
    ) -> Result<Vec<Message>, ClientError> {
        let chat = chat.into();
        let total = if limit == 0 { (1 << 31) - 1 } else { limit };
        let page = i32::try_from(total.min(100)).unwrap_or(100);
        let mut out = Vec::new();
        loop {
            let answer = self
                .invoke(&functions::messages::GetReplies {
                    peer: self.resolve_peer(chat.clone()).await?,
                    msg_id: message_id,
                    offset_id: 0,
                    offset_date: 0,
                    add_offset: i32::try_from(out.len()).unwrap_or(i32::MAX),
                    limit: page,
                    max_id: 0,
                    min_id: 0,
                    hash: 0,
                })
                .await?;
            let messages = self.parse_messages(RawMessages::from(answer), 0, 0).await?;
            if messages.is_empty() {
                return Ok(out);
            }
            for message in messages {
                out.push(message);
                if out.len() >= total {
                    return Ok(out);
                }
            }
        }
    }

    /// How many replies a discussion thread has (pyrofork
    /// `get_discussion_replies_count`): the count Telegram gives with one
    /// reply, or the number of replies when it gives them all.
    pub async fn get_discussion_replies_count(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
    ) -> Result<i32, ClientError> {
        let answer = self
            .invoke(&functions::messages::GetReplies {
                peer: self.resolve_peer(chat).await?,
                msg_id: message_id,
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

    /// The users who read a message, and when (pyrofork
    /// `get_message_read_participants`, its generator collected as D70);
    /// each user is read with [`Client::get_users`], one request each, as
    /// pyrofork.
    pub async fn get_message_read_participants(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
    ) -> Result<Vec<ReadParticipant>, ClientError> {
        let read = self
            .invoke(&functions::messages::GetMessageReadParticipants {
                peer: self.resolve_peer(chat).await?,
                msg_id: message_id,
            })
            .await?;
        let mut out = Vec::with_capacity(read.len());
        for enums::ReadParticipantDate::ReadParticipantDate(r) in read {
            let user = self.get_users([r.user_id]).await?.into_iter().next();
            out.push(ReadParticipant {
                user: user.ok_or(ClientError::UnexpectedAnswer(
                    "users.getUsers returned no user",
                ))?,
                date: r.date,
            });
        }
        Ok(out)
    }

    /// Starts a bot (pyrofork `start_bot`): without a deep linking
    /// parameter, sends it "/start"; with one, a messages.startBot, whose
    /// new message is read as pyrofork's `Message._parse` (`None` without
    /// one). Something not a user is `InvalidArgument` (pyrofork sends its
    /// InputPeer as the bot, D47).
    pub async fn start_bot(
        &self,
        chat: impl Into<PeerRef>,
        param: &str,
    ) -> Result<Option<Message>, ClientError> {
        let chat = chat.into();
        if param.is_empty() {
            return self
                .send_message(chat, "/start", SendOptions::default())
                .await
                .map(Some);
        }
        let peer = self.resolve_peer(chat).await?;
        let bot = input_user(&peer).ok_or(ClientError::InvalidArgument(
            "the bot id must belong to a bot",
        ))?;
        let updates = self
            .invoke(&functions::messages::StartBot {
                bot,
                peer,
                random_id: random_id(),
                start_param: param.to_string(),
            })
            .await?;
        self.message_from_updates(&updates, false).await
    }
}
