//! `wait_for_message`, `wait_for_callback_query` and `Message::ask`
//! (pyrofork `methods/pyromod/wait_for_*.py`, `ConversationHandler`).
//!
//! A chat has at most one waiter: the newest replaces the one before, which
//! then only ends with its timeout, as in pyrofork. The dispatcher offers
//! every new message and callback query to the waiter of its chat before
//! the handlers of group 0; one the waiter takes is handled for group 0
//! (pyrofork's conversation handler is the first handler of group 0).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use tokio::sync::oneshot;

use crate::client::lock;
use crate::dispatcher::Update;
use crate::filters::Filter;
use crate::types::{CallbackQuery, ChatType, Message};
use crate::{Client, ClientError, PeerRef, SendOptions};

/// What a chat waits for.
enum Waiting {
    Message(Option<Filter>, oneshot::Sender<Message>),
    CallbackQuery(
        Option<Filter<CallbackQuery>>,
        oneshot::Sender<CallbackQuery>,
    ),
}

struct Waiter {
    id: u64,
    waiting: Waiting,
}

/// The waiter of each chat (pyrofork `ConversationHandler.waiters`).
#[derive(Default)]
pub(super) struct Conversations {
    waiters: Mutex<HashMap<i64, Waiter>>,
    next_id: AtomicU64,
}

impl std::fmt::Debug for Conversations {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Conversations")
            .field("waiters", &lock(&self.waiters).len())
            .finish()
    }
}

/// Removes the waiter when the wait ends, however it ends, if it is still
/// the chat's (pyrofork `delete_waiter`).
struct WaiterGuard<'a> {
    conversations: &'a Conversations,
    chat_id: i64,
    id: u64,
}

impl Drop for WaiterGuard<'_> {
    fn drop(&mut self) {
        let mut waiters = lock(&self.conversations.waiters);
        if waiters.get(&self.chat_id).is_some_and(|w| w.id == self.id) {
            waiters.remove(&self.chat_id);
        }
    }
}

impl Conversations {
    /// pyrofork `ConversationHandler.check`: whether the waiter of the
    /// update's chat took it.
    pub(super) fn take(&self, update: &Update) -> bool {
        let chat_id = match update {
            Update::NewMessage(m) if !m.outgoing => m.chat.as_ref().map(|c| c.id),
            Update::CallbackQuery(q) => q
                .message
                .as_ref()
                .and_then(|m| m.chat.as_ref())
                .map(|c| c.id),
            _ => None,
        };
        let Some(chat_id) = chat_id else {
            return false;
        };
        let mut waiters = lock(&self.waiters);
        let Some(waiter) = waiters.get(&chat_id) else {
            return false;
        };
        let taken = match (&waiter.waiting, update) {
            (Waiting::Message(filter, tx), Update::NewMessage(m)) => {
                !tx.is_closed() && filter.as_ref().is_none_or(|f| f.check(m))
            }
            (Waiting::CallbackQuery(filter, tx), Update::CallbackQuery(q)) => {
                !tx.is_closed() && filter.as_ref().is_none_or(|f| f.check(q))
            }
            _ => false,
        };
        if !taken {
            return false;
        }
        let Some(waiter) = waiters.remove(&chat_id) else {
            return false;
        };
        match (waiter.waiting, update) {
            (Waiting::Message(_, tx), Update::NewMessage(m)) => tx.send(m.clone()).is_ok(),
            (Waiting::CallbackQuery(_, tx), Update::CallbackQuery(q)) => tx.send(q.clone()).is_ok(),
            _ => false,
        }
    }
}

impl Client {
    /// pyrofork's conversation handler, at the place of the first handler
    /// of group 0.
    pub(crate) fn take_conversation_update(&self, update: Option<&Update>) -> bool {
        update.is_some_and(|u| self.inner.pyromod.conversations.take(u))
    }

    /// The id of the chat pyrofork's `wait_for_*` wait in: an id as it is,
    /// anything else read with `get_chat`.
    async fn conversation_chat_id(&self, chat: PeerRef) -> Result<i64, ClientError> {
        match chat {
            PeerRef::Id(id) => Ok(id),
            other => Ok(self.get_chat(other).await?.id),
        }
    }

    async fn wait_for<T>(
        &self,
        chat: PeerRef,
        waiting: impl FnOnce(oneshot::Sender<T>) -> Waiting,
        timeout: Option<Duration>,
    ) -> Result<T, ClientError> {
        let chat_id = self.conversation_chat_id(chat).await?;
        let conversations = &self.inner.pyromod.conversations;
        let (tx, rx) = oneshot::channel();
        let id = conversations.next_id.fetch_add(1, Ordering::Relaxed);
        let waiting = waiting(tx);
        lock(&conversations.waiters).insert(chat_id, Waiter { id, waiting });
        let _waiting = WaiterGuard {
            conversations,
            chat_id,
            id,
        };
        let update = async {
            match rx.await {
                Ok(update) => update,
                // Replaced by a newer waiter: only the timeout ends it.
                Err(_) => std::future::pending().await,
            }
        };
        match timeout {
            Some(timeout) => tokio::time::timeout(timeout, update)
                .await
                .map_err(|_| ClientError::Timeout),
            None => Ok(update.await),
        }
    }

    /// The next new message of a chat that passes `filter` (not one this
    /// account sent), or [`ClientError::Timeout`] after `timeout` (pyrofork
    /// `wait_for_message`). It replaces the chat's waiter, if any; the
    /// handlers of group 0 don't see the message it takes.
    pub async fn wait_for_message(
        &self,
        chat: impl Into<PeerRef>,
        filter: Option<Filter>,
        timeout: Option<Duration>,
    ) -> Result<Message, ClientError> {
        self.wait_for(chat.into(), |tx| Waiting::Message(filter, tx), timeout)
            .await
    }

    /// The next press of a button of a message of a chat that passes
    /// `filter`, or [`ClientError::Timeout`] after `timeout` (pyrofork
    /// `wait_for_callback_query`). It replaces the chat's waiter, if any;
    /// the handlers of group 0 don't see the query it takes.
    pub async fn wait_for_callback_query(
        &self,
        chat: impl Into<PeerRef>,
        filter: Option<Filter<CallbackQuery>>,
        timeout: Option<Duration>,
    ) -> Result<CallbackQuery, ClientError> {
        self.wait_for(
            chat.into(),
            |tx| Waiting::CallbackQuery(filter, tx),
            timeout,
        )
        .await
    }
}

/// Options of [`Message::ask`].
#[derive(Debug, Clone, Default)]
pub struct AskOptions {
    /// Send the question as a reply to the message (`None`: in every chat
    /// but private chats with users, as pyrofork). Ignored when
    /// `send.reply_to_message_id` is given.
    pub quote: Option<bool>,
    /// How the question is sent.
    pub send: SendOptions,
    /// Only an answer that passes it.
    pub filter: Option<Filter>,
    /// How long to wait for the answer (`None`: as long as it takes).
    pub timeout: Option<Duration>,
}

impl Message {
    /// Sends `text` to the message's chat and waits for the next message of
    /// the chat (pyrofork `Message.ask`): the answer, with the question in
    /// its `request`.
    pub async fn ask(
        &self,
        client: &Client,
        text: &str,
        options: AskOptions,
    ) -> Result<Message, ClientError> {
        let chat = self
            .chat
            .as_ref()
            .ok_or(ClientError::InvalidArgument("The message has no chat."))?;
        let mut send = options.send;
        let quote = options.quote.unwrap_or(chat.kind != ChatType::Private);
        if send.reply_to_message_id.is_none() && quote {
            send.reply_to_message_id = Some(self.id);
        }
        let request = client.send_message(chat.id, text, send).await?;
        let mut answer = client
            .wait_for_message(chat.id, options.filter, options.timeout)
            .await?;
        answer.request = Some(Box::new(request));
        Ok(answer)
    }
}
