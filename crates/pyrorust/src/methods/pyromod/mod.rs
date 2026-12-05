//! pyromod: waiting for the next message or button press of a chat, and
//! listeners (pyrofork `methods/pyromod` and `handlers/conversation_handler.py`).

use std::sync::atomic::AtomicU64;
use std::sync::{Mutex, RwLock};

use crate::types::{CallbackQuery, Listener, Message};

mod conversation;
mod listeners;

pub use conversation::AskOptions;
pub use listeners::{
    Asked, ListenOptions, PyromodConfig, StoppedHandler, TimeoutHandler, UNALLOWED_CLICK_ALERT_TEXT,
};

/// The pyromod state of a client: the conversations waiting for an update,
/// the listeners and their configuration.
#[derive(Debug, Default)]
pub(crate) struct Pyromod {
    conversations: conversation::Conversations,
    pub(crate) message_listeners: Mutex<Vec<Listener<Message>>>,
    pub(crate) callback_query_listeners: Mutex<Vec<Listener<CallbackQuery>>>,
    next_listener: AtomicU64,
    config: RwLock<PyromodConfig>,
}
