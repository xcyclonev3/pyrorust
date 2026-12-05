//! pyromod: waiting for the next message or button press of a chat
//! (pyrofork `methods/pyromod` and `handlers/conversation_handler.py`).

mod conversation;

pub use conversation::AskOptions;

/// The pyromod state of a client: the conversations waiting for an update.
#[derive(Debug, Default)]
pub(crate) struct Pyromod {
    conversations: conversation::Conversations,
}
