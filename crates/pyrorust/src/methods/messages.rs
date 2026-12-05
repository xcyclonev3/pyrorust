//! Message methods (port of pyrogram/methods/messages): reading messages
//! (get_messages) with pyrofork's read_messages / parse_messages rules.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

use pyrorust_tl::{enums, functions, types};

use crate::client::lock;
use crate::types::{Chat, ForumTopic, Message, MessageMediaType, MessageServiceType};
use crate::utils::{get_channel_id, get_peer_type, input_peer_id, peer_id, PeerType};
use crate::{Client, ClientError, PeerRef};

/// How long a topic read for the messages of updates is kept (pyrofork
/// `TOPIC_CACHE_SECONDS`).
const TOPIC_CACHE_SECONDS: u64 = 300;

/// How long a topic that couldn't be read is not read again (pyrofork
/// `TOPIC_RETRY_SECONDS`).
const TOPIC_RETRY_SECONDS: u64 = 30;

/// Which messages [`Client::get_messages`] reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageIds {
    /// These messages (pyrofork `message_ids`).
    Ids(Vec<i32>),
    /// The messages these ones reply to (pyrofork `reply_to_message_ids`).
    RepliesTo(Vec<i32>),
}

/// Options of [`Client::get_messages`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetMessagesOptions {
    /// How deep replied messages are read (pyrofork `replies`, default 1;
    /// 0 reads none, negative reads them all).
    pub replies: i32,
    /// Flood waits up to this many seconds are waited out (pyrofork default
    /// -1: all of them).
    pub sleep_threshold: i64,
}

impl Default for GetMessagesOptions {
    fn default() -> Self {
        GetMessagesOptions {
            replies: 1,
            sleep_threshold: -1,
        }
    }
}

/// The raw messages, users and chats of a `messages.Messages` answer.
pub(crate) struct RawMessages {
    pub(crate) messages: Vec<enums::Message>,
    pub(crate) topics: Vec<enums::ForumTopic>,
    pub(crate) users: Vec<enums::User>,
    pub(crate) chats: Vec<enums::Chat>,
}

impl From<enums::messages::Messages> for RawMessages {
    fn from(answer: enums::messages::Messages) -> Self {
        use enums::messages::Messages as M;
        let (messages, topics, users, chats) = match answer {
            M::Messages(m) => (m.messages, m.topics, m.users, m.chats),
            M::MessagesSlice(m) => (m.messages, m.topics, m.users, m.chats),
            M::ChannelMessages(m) => (m.messages, m.topics, m.users, m.chats),
            M::MessagesNotModified(_) => (Vec::new(), Vec::new(), Vec::new(), Vec::new()),
        };
        RawMessages {
            messages,
            topics,
            users,
            chats,
        }
    }
}

type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// pyrofork `get_raw_peer`: the Peer of a Bot API id.
fn raw_peer(id: i64) -> enums::Peer {
    match get_peer_type(id) {
        Some(PeerType::User) => types::PeerUser { user_id: id }.into(),
        Some(PeerType::Chat) => types::PeerChat { chat_id: -id }.into(),
        _ => types::PeerChannel {
            channel_id: get_channel_id(id),
        }
        .into(),
    }
}

fn message_peer(message: &enums::Message) -> Option<&enums::Peer> {
    match message {
        enums::Message::Message(m) => Some(&m.peer_id),
        enums::Message::MessageService(m) => Some(&m.peer_id),
        enums::Message::MessageEmpty(m) => m.peer_id.as_ref(),
    }
}

fn reply_header(message: &enums::Message) -> Option<&types::MessageReplyHeader> {
    let reply = match message {
        enums::Message::Message(m) => m.reply_to.as_ref(),
        enums::Message::MessageService(m) => m.reply_to.as_ref(),
        enums::Message::MessageEmpty(_) => None,
    };
    match reply {
        Some(enums::MessageReplyHeader::MessageReplyHeader(h)) => Some(h),
        _ => None,
    }
}

/// The thread of a regular message right in a forum topic: the topic
/// pyrofork looks up for it (its `thread_id`).
fn topic_thread(raw: &enums::Message, message: &Message) -> Option<i32> {
    let enums::Message::Message(m) = raw else {
        return None;
    };
    match &m.reply_to {
        Some(enums::MessageReplyHeader::MessageReplyHeader(h)) if h.forum_topic => {
            message.message_thread_id
        }
        _ => None,
    }
}

fn topic_id(topic: &enums::ForumTopic) -> i32 {
    match topic {
        enums::ForumTopic::ForumTopic(t) => t.id,
        enums::ForumTopic::ForumTopicDeleted(t) => t.id,
    }
}

fn raw_id(message: &enums::Message) -> i32 {
    match message {
        enums::Message::Message(m) => m.id,
        enums::Message::MessageService(m) => m.id,
        enums::Message::MessageEmpty(m) => m.id,
    }
}

/// pyrofork `keep_chat`: an empty related message is one of `chat`.
pub(crate) fn keep_chat(mut message: Message, chat: Option<Box<Chat>>) -> Message {
    if message.empty && message.chat.is_none() {
        message.chat = chat;
    }
    message
}

/// pyrofork `reply_chat`: the chat of the message `message` replies to.
pub(crate) fn reply_chat(
    message: &Message,
    raw: &enums::Message,
    users: &HashMap<i64, enums::User>,
    chats: &HashMap<i64, enums::Chat>,
) -> Option<Box<Chat>> {
    if let Some(peer) = reply_header(raw).and_then(|h| h.reply_to_peer_id.as_ref()) {
        if Some(peer_id(peer)) != message.chat.as_ref().map(|c| c.id) {
            return Some(Box::new(
                Chat::from_peer(peer, users, chats).unwrap_or_else(|| Chat::minimal(peer)),
            ));
        }
    }
    message.chat.clone()
}

impl Client {
    /// Reads messages by id, or the messages others reply to (pyrofork
    /// `get_messages`). Messages that are deleted, out of reach or (outside
    /// channels) of another chat come back empty, with the chat they were
    /// asked in. Replied messages are read `options.replies` levels deep.
    pub async fn get_messages(
        &self,
        chat: impl Into<PeerRef>,
        ids: MessageIds,
        options: GetMessagesOptions,
    ) -> Result<Vec<Message>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let replies = if options.replies < 0 {
            i32::MAX
        } else {
            options.replies
        };
        self.read_and_parse(peer, ids, replies, options.sleep_threshold)
            .await
    }

    fn read_and_parse(
        &self,
        peer: enums::InputPeer,
        ids: MessageIds,
        replies: i32,
        sleep_threshold: i64,
    ) -> BoxFuture<'_, Result<Vec<Message>, ClientError>> {
        Box::pin(async move {
            let (list, by_id) = match ids {
                MessageIds::Ids(v) => (v, true),
                MessageIds::RepliesTo(v) => (v, false),
            };
            if list.is_empty() {
                return Err(ClientError::InvalidArgument(
                    "no message ids: give message ids or reply-to message ids",
                ));
            }
            let input: Vec<enums::InputMessage> = list
                .into_iter()
                .map(|id| {
                    if by_id {
                        types::InputMessageID { id }.into()
                    } else {
                        types::InputMessageReplyTo { id }.into()
                    }
                })
                .collect();
            let raw = self
                .read_messages(&peer, input, by_id, sleep_threshold)
                .await?;
            self.parse_messages(raw, replies, sleep_threshold).await
        })
    }

    /// pyrofork `utils.read_messages`.
    pub(crate) async fn read_messages(
        &self,
        peer: &enums::InputPeer,
        ids: Vec<enums::InputMessage>,
        by_id: bool,
        sleep_threshold: i64,
    ) -> Result<RawMessages, ClientError> {
        let (mut raw, chat_id) = if let enums::InputPeer::InputPeerChannel(c) = peer {
            let request = functions::channels::GetMessages {
                channel: types::InputChannel {
                    channel_id: c.channel_id,
                    access_hash: c.access_hash,
                }
                .into(),
                id: ids,
            };
            let raw = RawMessages::from(
                self.invoke_with_sleep_threshold(&request, sleep_threshold)
                    .await?,
            );
            (raw, get_channel_id(c.channel_id))
        } else {
            let request = functions::messages::GetMessages { id: ids };
            let mut raw = RawMessages::from(
                self.invoke_with_sleep_threshold(&request, sleep_threshold)
                    .await?,
            );
            if !by_id {
                return Ok(raw);
            }
            let chat_id = match peer {
                enums::InputPeer::InputPeerSelf => self
                    .with_storage(|s| s.user_id())??
                    .ok_or(ClientError::NotConnected)?,
                other => input_peer_id(other).ok_or(ClientError::UnexpectedAnswer(
                    "messages can only be read in chats",
                ))?,
            };
            // Ids are global outside channels: a message of another chat is not this one.
            for message in &mut raw.messages {
                let other = !matches!(message, enums::Message::MessageEmpty(_))
                    && message_peer(message).map(peer_id) != Some(chat_id);
                if other {
                    *message = types::MessageEmpty {
                        id: raw_id(message),
                        peer_id: None,
                    }
                    .into();
                }
            }
            (raw, chat_id)
        };
        if by_id {
            for message in &mut raw.messages {
                if let enums::Message::MessageEmpty(m) = message {
                    if m.peer_id.is_none() {
                        m.peer_id = Some(raw_peer(chat_id));
                    }
                }
            }
        }
        Ok(raw)
    }

    /// pyrofork `utils.parse_messages`: parses, caches, and reads the replied messages.
    pub(crate) async fn parse_messages(
        &self,
        raw: RawMessages,
        replies: i32,
        sleep_threshold: i64,
    ) -> Result<Vec<Message>, ClientError> {
        let users: HashMap<i64, enums::User> = raw
            .users
            .iter()
            .map(|u| match u {
                enums::User::User(x) => (x.id, u.clone()),
                enums::User::UserEmpty(x) => (x.id, u.clone()),
            })
            .collect();
        let chats: HashMap<i64, enums::Chat> = raw
            .chats
            .iter()
            .filter_map(|c| crate::client::raw_chat_id(c).map(|id| (id, c.clone())))
            .collect();
        let mut parsed: Vec<Message> = raw
            .messages
            .iter()
            .map(|m| Message::from_raw(m, &users, &chats))
            .collect();
        // pyrofork: the topics of the answer, none read.
        let topics: HashMap<i32, &enums::ForumTopic> =
            raw.topics.iter().map(|t| (topic_id(t), t)).collect();
        for (raw, message) in raw.messages.iter().zip(parsed.iter_mut()) {
            if let Some(thread) = topic_thread(raw, message) {
                message.topic = topics
                    .get(&thread)
                    .map(|t| Box::new(ForumTopic::from_raw(t)));
            }
            self.forget_edited_topic(raw, message);
            self.complete_message_story(raw, message).await;
            self.name_message_stickers(message).await;
        }
        for message in &parsed {
            self.cache_message(message);
        }
        if replies <= 0 {
            return Ok(parsed);
        }
        // The replied messages, except a topic's first message.
        let with_replies: HashMap<i32, i32> = raw
            .messages
            .iter()
            .filter_map(|m| {
                let h = reply_header(m)?;
                let id = h.reply_to_msg_id?;
                (h.reply_to_top_id.is_some() || !h.forum_topic).then(|| (raw_id(m), id))
            })
            .collect();
        if with_replies.is_empty() {
            return Ok(parsed);
        }
        let Some(chat_id) = parsed.iter().find_map(|m| m.chat.as_ref().map(|c| c.id)) else {
            return Ok(parsed);
        };
        let peer = self.resolve_peer(chat_id).await?;
        let mut asked: Vec<i32> = with_replies.keys().copied().collect();
        asked.sort_unstable();
        let reply_messages = self
            .read_and_parse(
                peer,
                MessageIds::RepliesTo(asked),
                replies - 1,
                sleep_threshold,
            )
            .await?;
        for (message, raw_message) in parsed.iter_mut().zip(raw.messages.iter()) {
            let Some(reply_id) = with_replies.get(&message.id) else {
                continue;
            };
            let reply = reply_messages.iter().find(|r| {
                r.id == *reply_id && r.service != Some(MessageServiceType::ForumTopicCreated)
            });
            if let Some(reply) = reply {
                let chat = reply_chat(message, raw_message, &users, &chats);
                message.reply_to_message = Some(Box::new(keep_chat(reply.clone(), chat)));
            }
        }
        Ok(parsed)
    }

    /// pyrofork `utils.read_related_message`: a message completing the one
    /// being parsed, or `None` if it cannot be read now. A flood wait above
    /// the client's threshold is not waited out: no related message is read
    /// until it is over, so updates are not held up.
    pub(crate) async fn read_related_message(
        &self,
        chat_id: i64,
        ids: MessageIds,
        replies: i32,
    ) -> Option<Message> {
        let threshold = self.config().sleep_threshold;
        self.read_related_message_waiting(chat_id, ids, replies, threshold)
            .await
    }

    /// `read_related_message`, waiting out the flood waits up to
    /// `sleep_threshold` seconds (pyrofork's `sleep_threshold` argument).
    async fn read_related_message_waiting(
        &self,
        chat_id: i64,
        ids: MessageIds,
        replies: i32,
        sleep_threshold: i64,
    ) -> Option<Message> {
        let now = std::time::Instant::now();
        if lock(&self.inner.reads_flood_until).is_some_and(|until| now < until) {
            return None;
        }
        let threshold = self.config().sleep_threshold;
        let options = GetMessagesOptions {
            replies,
            sleep_threshold,
        };
        match self.get_messages(chat_id, ids, options).await {
            Ok(messages) => messages.into_iter().next(),
            Err(e) => {
                let flood = e.rpc().filter(|r| {
                    r.is(pyrorust_errors::RpcErrorKind::FloodWait)
                        || r.is(pyrorust_errors::RpcErrorKind::FloodPremiumWait)
                });
                match flood.and_then(|r| r.value) {
                    Some(seconds) if i64::try_from(seconds).unwrap_or(i64::MAX) > threshold => {
                        *lock(&self.inner.reads_flood_until) =
                            Some(now + std::time::Duration::from_secs(seconds));
                    }
                    _ => tracing::debug!(
                        chat_id,
                        error = %e,
                        "can't read a message related to another one"
                    ),
                }
                None
            }
        }
    }

    /// pyrofork `utils.read_message_topic`: the topic of a message of an
    /// update, read with the message (no flood wait waited out) and kept 5
    /// minutes, or 30 seconds when there is none, unless a "topic edited"
    /// message comes; a message deleted before it is read says nothing.
    pub(crate) async fn read_message_topic(
        &self,
        chat_id: i64,
        message_id: i32,
        thread_id: i32,
    ) -> Option<ForumTopic> {
        let key = (chat_id, thread_id);
        if let Some((until, topic)) = lock(&self.inner.topic_cache).get(&key) {
            if std::time::Instant::now() < *until {
                return topic.clone();
            }
        }
        let message = self
            .read_related_message_waiting(chat_id, MessageIds::Ids(vec![message_id]), 0, 0)
            .await;
        if message.as_ref().is_some_and(|m| m.empty) {
            return None;
        }
        let topic = message.and_then(|m| m.topic).map(|t| *t);
        let keep = if topic.is_some() {
            TOPIC_CACHE_SECONDS
        } else {
            TOPIC_RETRY_SECONDS
        };
        let until = std::time::Instant::now() + std::time::Duration::from_secs(keep);
        lock(&self.inner.topic_cache).insert(key, (until, topic.clone()));
        topic
    }

    /// pyrofork: a "topic edited" message drops the topic kept for its
    /// thread.
    pub(crate) fn forget_edited_topic(&self, raw: &enums::Message, message: &Message) {
        let enums::Message::MessageService(m) = raw else {
            return;
        };
        let in_topic = matches!(
            &m.reply_to,
            Some(enums::MessageReplyHeader::MessageReplyHeader(h)) if h.forum_topic
        );
        if in_topic && matches!(m.action, enums::MessageAction::MessageActionTopicEdit(_)) {
            if let (Some(chat), Some(thread)) = (&message.chat, message.message_thread_id) {
                lock(&self.inner.topic_cache).remove(&(chat.id, thread));
            }
        }
    }

    /// The message that launched a giveaway (pyrofork `GiveawayResult._parse`'s
    /// read_related_message), none when it can't be read.
    async fn giveaway_message(&self, g: &types::MessageMediaGiveawayResults) -> Option<Message> {
        self.read_related_message(
            get_channel_id(g.channel_id),
            MessageIds::Ids(vec![g.launch_msg_id]),
            1,
        )
        .await
    }

    /// The parts of pyrofork's `Message._parse` that read other messages
    /// (with `replies=1`, as for updates): the replied message, the pinned
    /// message of a pin, the message of a to-do or game score service.
    pub(crate) async fn complete_message(
        &self,
        raw: &enums::Message,
        message: Message,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Message {
        self.complete_message_with(raw, message, users, chats, false)
            .await
    }

    /// `complete_message`; with `fetch_topic`, for the messages of updates,
    /// the topic is read too (pyrofork's `fetch_topic`), after the reads of
    /// the media and before the replied message, as pyrofork.
    pub(crate) async fn complete_message_with(
        &self,
        raw: &enums::Message,
        mut message: Message,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
        fetch_topic: bool,
    ) -> Message {
        self.forget_edited_topic(raw, &message);
        self.complete_message_story(raw, &mut message).await;
        self.name_message_media(&mut message).await;
        let Some(chat_id) = message.chat.as_ref().map(|c| c.id) else {
            return message;
        };
        match raw {
            enums::Message::Message(m) => {
                if let Some(enums::MessageMedia::MessageMediaGiveawayResults(g)) = &m.media {
                    // pyrofork GiveawayResult._parse: the giveaway's message.
                    let launch = self.giveaway_message(g).await;
                    if let Some(result) = &mut message.giveaway_result {
                        result.giveaway_message = launch.map(Box::new);
                    }
                }
                if let Some(enums::MessageReplyHeader::MessageReplyHeader(h)) = &m.reply_to {
                    if let Some(enums::MessageMedia::MessageMediaGiveawayResults(g)) =
                        &h.reply_media
                    {
                        // The same, for the replied message of another chat.
                        let launch = self.giveaway_message(g).await;
                        if let Some(result) = message
                            .external_reply
                            .as_mut()
                            .and_then(|e| e.giveaway_result.as_mut())
                        {
                            result.giveaway_message = launch.map(Box::new);
                        }
                    }
                }
                self.name_external_reply(&mut message).await;
                if let Some(thread) = topic_thread(raw, &message).filter(|_| fetch_topic) {
                    message.topic = self
                        .read_message_topic(chat_id, message.id, thread)
                        .await
                        .map(Box::new);
                }
                if let Some(reply_id) = message.reply_to_message_id {
                    let reply = match self.cached_message(chat_id, reply_id) {
                        Some(cached) => Some(cached),
                        None => self
                            .read_related_message(
                                chat_id,
                                MessageIds::RepliesTo(vec![message.id]),
                                0,
                            )
                            .await
                            .map(|r| keep_chat(r, reply_chat(&message, raw, users, chats))),
                    };
                    if let Some(reply) =
                        reply.filter(|r| r.service != Some(MessageServiceType::ForumTopicCreated))
                    {
                        message.reply_to_message = Some(Box::new(reply));
                    }
                } else if let Some(story_id) = message.reply_to_story_id {
                    // pyrofork: get_stories of the poster, none when it fails.
                    let poster = message
                        .reply_to_story_user_id
                        .or(message.reply_to_story_chat_id);
                    if let Some(poster) = poster {
                        // Boxed: reading a story may read a chat, and its pinned message.
                        match Box::pin(self.get_stories(poster, &[story_id])).await {
                            Ok(stories) => {
                                message.reply_to_story = stories.into_iter().next().map(Box::new);
                            }
                            Err(error) => {
                                tracing::debug!(%error, story_id, "the replied story can't be read");
                            }
                        }
                    }
                }
            }
            enums::Message::MessageService(m) => match &m.action {
                enums::MessageAction::MessageActionPinMessage => {
                    let pinned = self
                        .read_related_message(chat_id, MessageIds::RepliesTo(vec![message.id]), 0)
                        .await;
                    let reply_id = reply_header(raw).and_then(|h| h.reply_to_msg_id);
                    message.pinned_message = match (pinned, reply_id) {
                        // Not read now, or deleted since: still the pinned message of this chat.
                        (pinned, Some(id)) if pinned.as_ref().is_none_or(|p| p.empty) => {
                            Some(Box::new(Message {
                                id,
                                chat: message.chat.clone(),
                                empty: pinned.is_some(),
                                ..Message::default()
                            }))
                        }
                        (pinned, _) => pinned.map(Box::new),
                    };
                }
                enums::MessageAction::MessageActionGameScore(_)
                | enums::MessageAction::MessageActionTodoCompletions(_)
                | enums::MessageAction::MessageActionTodoAppendTasks(_) => {
                    let has_reply = m.reply_to.is_some();
                    let game = matches!(m.action, enums::MessageAction::MessageActionGameScore(_));
                    if has_reply || !game {
                        let reply = self
                            .read_related_message(
                                chat_id,
                                MessageIds::RepliesTo(vec![message.id]),
                                0,
                            )
                            .await;
                        message.reply_to_message =
                            reply.map(|r| Box::new(keep_chat(r, message.chat.clone())));
                    }
                }
                // pyrofork: the manager bot of a message the bot receives is itself.
                enums::MessageAction::MessageActionManagedBotCreated(_) if !m.out => {
                    if let Some(created) = &mut message.managed_bot_created {
                        created.manager_bot = self.me();
                    }
                }
                _ => {}
            },
            enums::Message::MessageEmpty(_) => {}
        }
        self.cache_message(&message);
        message
    }

    /// The message of a bot's callback query (pyrofork `CallbackQuery._parse`):
    /// from the cache, else read; when it cannot be read or is gone, an empty
    /// message with its id and chat (the Bot API's InaccessibleMessage).
    pub(crate) async fn callback_message(
        &self,
        query: &types::UpdateBotCallbackQuery,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Message {
        let chat_id = peer_id(&query.peer);
        let message = match self.cached_message(chat_id, query.msg_id) {
            Some(cached) => Some(cached),
            None => {
                self.read_related_message(chat_id, MessageIds::Ids(vec![query.msg_id]), 1)
                    .await
            }
        };
        match message {
            Some(m) if !m.empty => m,
            read => Message {
                id: query.msg_id,
                chat: Some(Box::new(
                    Chat::from_peer(&query.peer, users, chats)
                        .unwrap_or_else(|| Chat::minimal(&query.peer)),
                )),
                empty: read.is_some(),
                ..Message::default()
            },
        }
    }

    /// Caches a parsed message (pyrofork caches every parsed message but polls).
    pub(crate) fn cache_message(&self, message: &Message) {
        if message.empty || message.media == Some(MessageMediaType::Poll) {
            return;
        }
        if let Some(chat) = &message.chat {
            lock(&self.inner.message_cache).insert((chat.id, message.id), message.clone());
        }
    }
}
