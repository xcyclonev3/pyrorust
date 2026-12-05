//! pyromod's listeners (pyrofork `types/pyromod`, `enums.ListenerTypes`).

use std::sync::{Arc, Mutex};

use tokio::sync::oneshot;

use crate::client::lock;
use crate::dispatcher::HandlerError;
use crate::filters::Filter;
use crate::types::{CallbackQuery, Message};
use crate::{Client, ClientError, PeerRef};

/// What a listener listens for (pyrofork `ListenerTypes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListenerType {
    /// A message.
    Message,
    /// A callback query.
    CallbackQuery,
}

/// What listeners and updates are matched on (pyrofork `Identifier`): a
/// field that is `None` in the pattern matches anything; any other must
/// share a value with the same field of the matched identifier.
///
/// pyrofork's fields are one value or a list of them; here they are lists.
/// An update's chats and users have their id and username (without `@`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Identifier {
    /// Inline message ids.
    pub inline_message_id: Option<Vec<String>>,
    /// Chats: ids or usernames.
    pub chat_id: Option<Vec<PeerRef>>,
    /// Message ids.
    pub message_id: Option<Vec<i32>>,
    /// Users: ids or usernames.
    pub from_user_id: Option<Vec<PeerRef>>,
}

fn shares<T: PartialEq>(pattern: Option<&Vec<T>>, value: Option<&Vec<T>>) -> bool {
    match pattern {
        None => true,
        Some(pattern) => value.is_some_and(|value| value.iter().any(|v| pattern.contains(v))),
    }
}

impl Identifier {
    /// Whether `update` matches this pattern (pyrofork `Identifier.matches`).
    pub fn matches(&self, update: &Identifier) -> bool {
        shares(
            self.inline_message_id.as_ref(),
            update.inline_message_id.as_ref(),
        ) && shares(self.chat_id.as_ref(), update.chat_id.as_ref())
            && shares(self.message_id.as_ref(), update.message_id.as_ref())
            && shares(self.from_user_id.as_ref(), update.from_user_id.as_ref())
    }

    /// How many of its fields are set (pyrofork `count_populated`).
    pub fn count_populated(&self) -> usize {
        [
            self.inline_message_id.is_some(),
            self.chat_id.is_some(),
            self.message_id.is_some(),
            self.from_user_id.is_some(),
        ]
        .into_iter()
        .filter(|set| *set)
        .count()
    }

    /// A chat and a user: their id and username.
    fn peers(id: Option<i64>, username: Option<&str>) -> Vec<PeerRef> {
        id.map(PeerRef::Id)
            .into_iter()
            .chain(username.map(|u| PeerRef::Name(u.to_string())))
            .collect()
    }

    /// The identifier of a message (pyrofork `MessageHandler`'s).
    pub fn from_message(message: &Message) -> Identifier {
        let chat = message.chat.as_deref();
        let user = message.from_user.as_ref();
        Identifier {
            inline_message_id: None,
            chat_id: Some(Identifier::peers(
                chat.map(|c| c.id),
                chat.and_then(|c| c.username.as_deref()),
            )),
            message_id: Some(vec![message.id]),
            from_user_id: Some(Identifier::peers(
                user.map(|u| u.id),
                user.and_then(|u| u.username.as_deref()),
            )),
        }
    }

    /// The identifier of a callback query (pyrofork
    /// `CallbackQueryHandler.compose_data_identifier`).
    pub fn from_callback_query(query: &CallbackQuery) -> Identifier {
        let message = query.message.as_deref();
        let user = query.from_user.as_ref();
        Identifier {
            inline_message_id: query.inline_message_id.clone().map(|id| vec![id]),
            chat_id: message
                .and_then(|m| m.chat.as_deref())
                .map(|c| Identifier::peers(Some(c.id), c.username.as_deref())),
            message_id: message.map(|m| vec![m.id]),
            from_user_id: Some(Identifier::peers(
                user.map(|u| u.id),
                user.and_then(|u| u.username.as_deref()),
            )),
        }
    }
}

/// The alert a listener of callback queries shows to a press its filter
/// refuses (pyrofork's `unallowed_click_alert`, `bool` or `str`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ClickAlert {
    /// No alert (pyrofork `False`).
    Off,
    /// The client's [`PyromodConfig::unallowed_click_alert_text`](crate::PyromodConfig::unallowed_click_alert_text)
    /// (pyrofork `True`).
    #[default]
    Default,
    /// This text (an empty one is no alert, as in pyrofork).
    Text(String),
}

/// What every listener has, whatever it listens for (pyrofork `Listener`'s
/// fields but the filter, future and callback).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenerInfo {
    /// What it listens for.
    pub listener_type: ListenerType,
    /// The alert to presses its filter refuses.
    pub unallowed_click_alert: ClickAlert,
    /// What it listens to.
    pub identifier: Identifier,
}

type BoxFuture<T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send>>;
pub(crate) type ListenerCallback<T> =
    Arc<dyn Fn(Client, T) -> BoxFuture<Result<(), HandlerError>> + Send + Sync>;
pub(crate) type ListenerFuture<T> = oneshot::Sender<Result<T, ClientError>>;

/// A listener (pyrofork `Listener`): of messages (`Listener<Message>`) or
/// of callback queries (`Listener<CallbackQuery>`). Clones are the same
/// listener; two listeners are equal when they are the same.
pub struct Listener<T> {
    pub(crate) id: u64,
    pub(crate) info: Arc<ListenerInfo>,
    pub(crate) filter: Option<Filter<T>>,
    /// The waiting `listen` (pyrofork `future`): taken when it is answered.
    pub(crate) future: Option<Arc<Mutex<Option<ListenerFuture<T>>>>>,
    /// pyrofork `callback` (`register_next_step_handler`).
    pub(crate) callback: Option<ListenerCallback<T>>,
}

impl<T> Clone for Listener<T> {
    fn clone(&self) -> Self {
        Listener {
            id: self.id,
            info: self.info.clone(),
            filter: self.filter.clone(),
            future: self.future.clone(),
            callback: self.callback.clone(),
        }
    }
}

impl<T> PartialEq for Listener<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl<T> Eq for Listener<T> {}

impl<T> std::fmt::Debug for Listener<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Listener")
            .field("info", &self.info)
            .field("filter", &self.filter.is_some())
            .field("future", &self.future.is_some())
            .field("callback", &self.callback.is_some())
            .finish()
    }
}

impl<T> Listener<T> {
    /// What it listens for.
    pub fn listener_type(&self) -> ListenerType {
        self.info.listener_type
    }

    /// What it listens to.
    pub fn identifier(&self) -> &Identifier {
        &self.info.identifier
    }

    /// The alert to presses its filter refuses.
    pub fn unallowed_click_alert(&self) -> &ClickAlert {
        &self.info.unallowed_click_alert
    }

    /// Its type, identifier and alert.
    pub fn info(&self) -> &ListenerInfo {
        &self.info
    }

    /// Its filter.
    pub fn filter(&self) -> Option<&Filter<T>> {
        self.filter.as_ref()
    }

    /// Whether a `listen` waits for it (pyrofork: it has a future).
    pub fn has_future(&self) -> bool {
        self.future.is_some()
    }

    /// Whether a `listen` still waits for its answer (pyrofork: its future
    /// isn't done).
    pub fn is_waiting(&self) -> bool {
        self.future
            .as_ref()
            .is_some_and(|f| lock(f).as_ref().is_some_and(|sender| !sender.is_closed()))
    }

    /// Whether it calls a callback (`register_next_step_handler`).
    pub fn has_callback(&self) -> bool {
        self.callback.is_some()
    }

    /// Whether the update passes its filter.
    pub(crate) fn passes(&self, update: &T) -> bool {
        self.filter.as_ref().is_none_or(|f| f.check(update))
    }

    /// Answers the waiting `listen`, if it still waits: whether it did.
    pub(crate) fn answer(&self, result: Result<T, ClientError>) -> bool {
        let Some(future) = &self.future else {
            return false;
        };
        let Some(sender) = lock(future).take() else {
            return false;
        };
        sender.send(result).is_ok()
    }
}

pub(crate) mod sealed {
    use std::sync::Mutex;

    use super::Listener;
    use crate::types::{CallbackQuery, Message};
    use crate::Client;

    /// The client's listeners of a type.
    pub trait Sealed: Sized {
        fn listeners(client: &Client) -> &Mutex<Vec<Listener<Self>>>;
    }

    impl Sealed for Message {
        fn listeners(client: &Client) -> &Mutex<Vec<Listener<Self>>> {
            &client.inner.pyromod.message_listeners
        }
    }

    impl Sealed for CallbackQuery {
        fn listeners(client: &Client) -> &Mutex<Vec<Listener<Self>>> {
            &client.inner.pyromod.callback_query_listeners
        }
    }
}

/// What listeners listen for: [`Message`] and [`CallbackQuery`].
pub trait Listenable: sealed::Sealed + Clone + Send + Sync + 'static {
    /// Its listener type.
    const LISTENER_TYPE: ListenerType;
}

impl Listenable for Message {
    const LISTENER_TYPE: ListenerType = ListenerType::Message;
}

impl Listenable for CallbackQuery {
    const LISTENER_TYPE: ListenerType = ListenerType::CallbackQuery;
}
