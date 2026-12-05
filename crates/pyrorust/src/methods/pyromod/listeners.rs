//! pyromod's listeners: `listen`, `ask`, `register_next_step_handler`,
//! stopping and finding them (pyrofork `methods/pyromod`), and the
//! listener part of pyrofork's message and callback query handlers.
//!
//! A listener waits for the next message or callback query its identifier
//! and filter match. Only updates a handler of the same kind sees reach the
//! listeners, as in pyrofork: the most specific listener that matches gets
//! the update instead of the handler's callback, and the later groups don't
//! see it.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::oneshot;

use crate::client::lock;
use crate::dispatcher::HandlerError;
use crate::filters::Filter;
use crate::methods::bots::AnswerCallbackOptions;
use crate::types::pyromod::{ListenerCallback, ListenerFuture};
use crate::types::{
    CallbackQuery, Chat, ClickAlert, Identifier, Listenable, Listener, ListenerInfo, Message, User,
};
use crate::{Client, ClientError, PeerRef, SendOptions};

type BoxFuture<T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send>>;

/// pyrofork's `PyromodConfig.unallowed_click_alert_text`.
pub const UNALLOWED_CLICK_ALERT_TEXT: &str = "[pyromod] You're not expected to click this button.";

/// Called when a `listen` times out, with its identifier, its listener and
/// the timeout; `listen` then returns `Ok(None)`.
pub type TimeoutHandler =
    Arc<dyn Fn(Identifier, ListenerInfo, Duration) -> BoxFuture<()> + Send + Sync>;
/// Called when a waiting `listen` is stopped (with no identifier, as in
/// pyrofork, and its listener); the `listen` then goes on waiting.
pub type StoppedHandler =
    Arc<dyn Fn(Option<Identifier>, ListenerInfo) -> BoxFuture<()> + Send + Sync>;

/// How the listeners of a client end (pyrofork's global `PyromodConfig`).
#[derive(Clone)]
pub struct PyromodConfig {
    /// Called when a `listen` times out.
    pub timeout_handler: Option<TimeoutHandler>,
    /// Called when a waiting `listen` is stopped.
    pub stopped_handler: Option<StoppedHandler>,
    /// Without handler, a timeout is [`ClientError::ListenerTimeout`] and a
    /// stop [`ClientError::ListenerStopped`]; when `false`, a timeout is
    /// `Ok(None)` and a stopped `listen` goes on waiting.
    pub throw_exceptions: bool,
    /// Whether listeners of callback queries answer the presses their
    /// filter refuses with their alert.
    pub unallowed_click_alert: bool,
    /// The alert of [`ClickAlert::Default`].
    pub unallowed_click_alert_text: String,
}

impl Default for PyromodConfig {
    fn default() -> Self {
        PyromodConfig {
            timeout_handler: None,
            stopped_handler: None,
            throw_exceptions: true,
            unallowed_click_alert: true,
            unallowed_click_alert_text: UNALLOWED_CLICK_ALERT_TEXT.to_string(),
        }
    }
}

impl std::fmt::Debug for PyromodConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PyromodConfig")
            .field("timeout_handler", &self.timeout_handler.is_some())
            .field("stopped_handler", &self.stopped_handler.is_some())
            .field("throw_exceptions", &self.throw_exceptions)
            .field("unallowed_click_alert", &self.unallowed_click_alert)
            .field(
                "unallowed_click_alert_text",
                &self.unallowed_click_alert_text,
            )
            .finish()
    }
}

/// What a listener listens to, and how long it waits (the arguments of
/// pyrofork's `listen` but the filter and listener type).
#[derive(Debug, Clone, Default)]
pub struct ListenOptions {
    /// The chats, users (pyrofork `user_id`), messages and inline messages
    /// to listen to; a field left `None` matches any.
    pub identifier: Identifier,
    /// How long to wait (`None`: as long as it takes; `listen` and `ask`).
    pub timeout: Option<Duration>,
    /// The alert to presses the filter refuses (callback queries).
    pub unallowed_click_alert: ClickAlert,
}

/// The answer to [`Client::ask`] and the question (pyrofork sets the
/// question as the answer's `sent_message`).
#[derive(Debug, Clone, PartialEq)]
pub struct Asked<T> {
    /// The answer.
    pub response: T,
    /// The question, unless the text was empty.
    pub sent_message: Option<Message>,
}

/// Removes the listener of a `listen` when it ends, however it ends
/// (pyrofork's done callback).
struct ListenerGuard<'a, T: Listenable> {
    client: &'a Client,
    listener: &'a Listener<T>,
}

impl<T: Listenable> Drop for ListenerGuard<'_, T> {
    fn drop(&mut self) {
        self.client.remove_listener(self.listener);
    }
}

impl Client {
    /// The client's pyromod configuration.
    pub fn pyromod_config(&self) -> PyromodConfig {
        self.inner
            .pyromod
            .config
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Sets the client's pyromod configuration (pyrofork sets the fields of
    /// its global `PyromodConfig`).
    pub fn set_pyromod_config(&self, config: PyromodConfig) {
        *self
            .inner
            .pyromod
            .config
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = config;
    }

    fn new_listener<T: Listenable>(
        &self,
        filter: Option<Filter<T>>,
        options: ListenOptions,
        future: Option<ListenerFuture<T>>,
        callback: Option<ListenerCallback<T>>,
    ) -> Listener<T> {
        Listener {
            id: self
                .inner
                .pyromod
                .next_listener
                .fetch_add(1, Ordering::Relaxed),
            info: Arc::new(ListenerInfo {
                listener_type: T::LISTENER_TYPE,
                unallowed_click_alert: options.unallowed_click_alert,
                identifier: options.identifier,
            }),
            filter,
            future: future.map(|f| Arc::new(std::sync::Mutex::new(Some(f)))),
            callback,
        }
    }

    /// The next message (`T` = [`Message`]) or callback query (`T` =
    /// [`CallbackQuery`]) that matches the identifier of `options` and
    /// passes `filter` (pyrofork `listen`). After the timeout: the
    /// configuration's timeout handler and `Ok(None)`, or
    /// [`ClientError::ListenerTimeout`] (see [`PyromodConfig`]); stopped:
    /// [`ClientError::ListenerStopped`].
    pub async fn listen<T: Listenable>(
        &self,
        filter: Option<Filter<T>>,
        options: ListenOptions,
    ) -> Result<Option<T>, ClientError> {
        let timeout = options.timeout;
        let (tx, rx) = oneshot::channel();
        let listener = self.new_listener(filter, options, Some(tx), None);
        lock(T::listeners(self)).push(listener.clone());
        let guard = ListenerGuard {
            client: self,
            listener: &listener,
        };
        let answer = async {
            match rx.await {
                Ok(answer) => answer.map(Some),
                Err(_) => std::future::pending().await,
            }
        };
        let Some(timeout) = timeout else {
            return answer.await;
        };
        if let Ok(answer) = tokio::time::timeout(timeout, answer).await {
            return answer;
        }
        drop(guard);
        let config = self.pyromod_config();
        if let Some(handler) = config.timeout_handler {
            handler(
                listener.identifier().clone(),
                listener.info().clone(),
                timeout,
            )
            .await;
            Ok(None)
        } else if config.throw_exceptions {
            Err(ClientError::ListenerTimeout(timeout))
        } else {
            Ok(None)
        }
    }

    /// Sends `text` to `chat` (unless it is empty), then listens as
    /// [`Client::listen`] (pyrofork `ask`). The listener listens to `chat`,
    /// or to the chats of `options` when it has some (pyrofork's list of
    /// chats, of which the first is asked).
    pub async fn ask<T: Listenable>(
        &self,
        chat: impl Into<PeerRef>,
        text: &str,
        filter: Option<Filter<T>>,
        mut options: ListenOptions,
        send: SendOptions,
    ) -> Result<Option<Asked<T>>, ClientError> {
        let chat = chat.into();
        let sent_message = if text.is_empty() {
            None
        } else {
            Some(self.send_message(chat.clone(), text, send).await?)
        };
        if options.identifier.chat_id.is_none() {
            options.identifier.chat_id = Some(vec![chat]);
        }
        Ok(self.listen(filter, options).await?.map(|response| Asked {
            response,
            sent_message,
        }))
    }

    /// Calls `callback` with the next update that matches the identifier of
    /// `options` and passes `filter`, instead of the handler that gets it
    /// (pyrofork `register_next_step_handler`; the timeout is unused).
    pub fn register_next_step_handler<T, F, Fut>(
        &self,
        callback: F,
        filter: Option<Filter<T>>,
        options: ListenOptions,
    ) -> Listener<T>
    where
        T: Listenable,
        F: Fn(Client, T) -> Fut + Send + Sync + 'static,
        Fut: std::future::Future<Output = Result<(), HandlerError>> + Send + 'static,
    {
        let callback: ListenerCallback<T> = Arc::new(move |c, u| Box::pin(callback(c, u)));
        let listener = self.new_listener(filter, options, None, Some(callback));
        lock(T::listeners(self)).push(listener.clone());
        listener
    }

    /// Removes a listener (pyrofork `remove_listener`): whoever waits for it
    /// goes on waiting.
    pub fn remove_listener<T: Listenable>(&self, listener: &Listener<T>) {
        let mut listeners = lock(T::listeners(self));
        if let Some(at) = listeners.iter().position(|l| l == listener) {
            listeners.remove(at);
        }
    }

    /// Removes a listener and, if a `listen` waits for it, calls the stopped
    /// handler or ends the `listen` with [`ClientError::ListenerStopped`]
    /// (pyrofork `stop_listener`; see [`PyromodConfig`]).
    pub async fn stop_listener<T: Listenable>(&self, listener: &Listener<T>) {
        self.remove_listener(listener);
        if !listener.is_waiting() {
            return;
        }
        let config = self.pyromod_config();
        if let Some(handler) = config.stopped_handler {
            handler(None, listener.info().clone()).await;
        } else if config.throw_exceptions {
            listener.answer(Err(ClientError::ListenerStopped));
        }
    }

    /// Stops the listeners `pattern` matches (pyrofork `stop_listening`).
    pub async fn stop_listening<T: Listenable>(&self, pattern: &Identifier) {
        for listener in self.get_many_listeners_matching_with_identifier_pattern::<T>(pattern) {
            self.stop_listener(&listener).await;
        }
    }

    /// The most specific listener (the first of them) that matches the
    /// identifier of an update (pyrofork `get_listener_matching_with_data`).
    pub fn get_listener_matching_with_data<T: Listenable>(
        &self,
        data: &Identifier,
    ) -> Option<Listener<T>> {
        most_specific(self.get_many_listeners_matching_with_data(data))
    }

    /// The most specific listener (the first of them) `pattern` matches
    /// (pyrofork `get_listener_matching_with_identifier_pattern`).
    pub fn get_listener_matching_with_identifier_pattern<T: Listenable>(
        &self,
        pattern: &Identifier,
    ) -> Option<Listener<T>> {
        most_specific(self.get_many_listeners_matching_with_identifier_pattern(pattern))
    }

    /// The listeners that match the identifier of an update, in the order
    /// they were added (pyrofork `get_many_listeners_matching_with_data`).
    pub fn get_many_listeners_matching_with_data<T: Listenable>(
        &self,
        data: &Identifier,
    ) -> Vec<Listener<T>> {
        lock(T::listeners(self))
            .iter()
            .filter(|l| l.identifier().matches(data))
            .cloned()
            .collect()
    }

    /// The listeners `pattern` matches, in the order they were added
    /// (pyrofork `get_many_listeners_matching_with_identifier_pattern`).
    pub fn get_many_listeners_matching_with_identifier_pattern<T: Listenable>(
        &self,
        pattern: &Identifier,
    ) -> Vec<Listener<T>> {
        lock(T::listeners(self))
            .iter()
            .filter(|l| pattern.matches(l.identifier()))
            .cloned()
            .collect()
    }

    /// The listener of an update, and whether its filter passes (pyrofork's
    /// `check_if_has_matching_listener`).
    pub(crate) fn listener_of<T: Listenable>(
        &self,
        data: &Identifier,
        update: &T,
    ) -> Option<(Listener<T>, bool)> {
        let listener = self.get_listener_matching_with_data::<T>(data)?;
        let passes = listener.passes(update);
        Some((listener, passes))
    }

    /// The alert of a listener to a press its filter refuses, if any
    /// (pyrofork `CallbackQueryHandler.check`).
    pub(crate) fn unallowed_click_alert(
        &self,
        listener: &Listener<CallbackQuery>,
    ) -> Option<String> {
        let config = self.pyromod_config();
        if !config.unallowed_click_alert {
            return None;
        }
        match listener.unallowed_click_alert() {
            ClickAlert::Off => None,
            ClickAlert::Default => Some(config.unallowed_click_alert_text),
            ClickAlert::Text(text) => Some(text.clone()).filter(|t| !t.is_empty()),
        }
    }

    /// Answers a press with the alert of the listener that refused it; the
    /// next handler of the group gets it (pyrofork: the handler doesn't match).
    pub(crate) async fn answer_unallowed_click(
        &self,
        query_id: i64,
        alert: String,
    ) -> Result<(), HandlerError> {
        let options = AnswerCallbackOptions {
            text: Some(alert),
            ..AnswerCallbackOptions::default()
        };
        if let Err(e) = self.answer_callback_query(query_id, options).await {
            tracing::warn!(error = %e, "the alert of a listener could not be shown");
        }
        Err(HandlerError::ContinuePropagation)
    }

    /// Gives the update to the listener that matched it (pyrofork
    /// `resolve_future_or_callback`): later groups don't see it.
    pub(crate) async fn resolve_listener<T: Listenable>(
        &self,
        listener: Listener<T>,
        update: T,
    ) -> Result<(), HandlerError> {
        self.remove_listener(&listener);
        if listener.is_waiting() && listener.answer(Ok(update.clone())) {
            return Err(HandlerError::StopPropagation);
        }
        let Some(callback) = &listener.callback else {
            return Err(HandlerError::other(ClientError::InvalidArgument(
                "Listener must have either a future or a callback",
            )));
        };
        callback(self.clone(), update).await?;
        Err(HandlerError::StopPropagation)
    }
}

/// The first listener with the most identifier fields set (Python's `max`).
fn most_specific<T>(listeners: Vec<Listener<T>>) -> Option<Listener<T>> {
    let mut best: Option<Listener<T>> = None;
    for listener in listeners {
        let count = listener.identifier().count_populated();
        if best
            .as_ref()
            .is_none_or(|b| count > b.identifier().count_populated())
        {
            best = Some(listener);
        }
    }
    best
}

impl Message {
    /// The next press of a button of this message (pyrofork
    /// `Message.wait_for_click`): by one of `from_user_id` when given,
    /// passing `filter`; the presses the filter refuses get `alert`.
    pub async fn wait_for_click(
        &self,
        client: &Client,
        from_user_id: Option<Vec<PeerRef>>,
        timeout: Option<Duration>,
        filter: Option<Filter<CallbackQuery>>,
        alert: ClickAlert,
    ) -> Result<Option<CallbackQuery>, ClientError> {
        let chat = self
            .chat
            .as_ref()
            .ok_or(ClientError::InvalidArgument("The message has no chat."))?;
        let options = ListenOptions {
            identifier: Identifier {
                chat_id: Some(vec![PeerRef::Id(chat.id)]),
                message_id: Some(vec![self.id]),
                from_user_id,
                inline_message_id: None,
            },
            timeout,
            unallowed_click_alert: alert,
        };
        client.listen(filter, options).await
    }
}

impl Chat {
    /// [`Client::listen`] to this chat (pyrofork `Chat.listen`).
    pub async fn listen<T: Listenable>(
        &self,
        client: &Client,
        filter: Option<Filter<T>>,
        mut options: ListenOptions,
    ) -> Result<Option<T>, ClientError> {
        options.identifier.chat_id = Some(vec![PeerRef::Id(self.id)]);
        client.listen(filter, options).await
    }

    /// [`Client::ask`] this chat (pyrofork `Chat.ask`).
    pub async fn ask<T: Listenable>(
        &self,
        client: &Client,
        text: &str,
        filter: Option<Filter<T>>,
        mut options: ListenOptions,
        send: SendOptions,
    ) -> Result<Option<Asked<T>>, ClientError> {
        options.identifier.chat_id = None;
        client.ask(self.id, text, filter, options, send).await
    }

    /// [`Client::stop_listening`] in this chat (pyrofork
    /// `Chat.stop_listening`).
    pub async fn stop_listening<T: Listenable>(&self, client: &Client, pattern: &Identifier) {
        let pattern = Identifier {
            chat_id: Some(vec![PeerRef::Id(self.id)]),
            ..pattern.clone()
        };
        client.stop_listening::<T>(&pattern).await;
    }
}

impl User {
    /// [`Client::listen`] to this user (pyrofork `User.listen`).
    pub async fn listen<T: Listenable>(
        &self,
        client: &Client,
        filter: Option<Filter<T>>,
        mut options: ListenOptions,
    ) -> Result<Option<T>, ClientError> {
        options.identifier.from_user_id = Some(vec![PeerRef::Id(self.id)]);
        client.listen(filter, options).await
    }

    /// [`Client::ask`] this user, in the chat with them (pyrofork
    /// `User.ask`).
    pub async fn ask<T: Listenable>(
        &self,
        client: &Client,
        text: &str,
        filter: Option<Filter<T>>,
        mut options: ListenOptions,
        send: SendOptions,
    ) -> Result<Option<Asked<T>>, ClientError> {
        options.identifier.chat_id = None;
        options.identifier.from_user_id = Some(vec![PeerRef::Id(self.id)]);
        client.ask(self.id, text, filter, options, send).await
    }

    /// [`Client::stop_listening`] of this user (pyrofork
    /// `User.stop_listening`).
    pub async fn stop_listening<T: Listenable>(&self, client: &Client, pattern: &Identifier) {
        let pattern = Identifier {
            from_user_id: Some(vec![PeerRef::Id(self.id)]),
            ..pattern.clone()
        };
        client.stop_listening::<T>(&pattern).await;
    }
}
