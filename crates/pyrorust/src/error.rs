//! Client errors.

use pyrorust_errors::RpcError;
use pyrorust_session::InvocationError;
use pyrorust_storage::StorageError;

use crate::parser::ParseError;
use crate::types::User;

/// Why a client operation failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ClientError {
    /// A request failed (RPC error, timeout, lost connection, ...).
    #[error(transparent)]
    Invocation(#[from] InvocationError),
    /// The session storage failed.
    #[error(transparent)]
    Storage(#[from] StorageError),
    /// The text could not be parsed.
    #[error(transparent)]
    Parse(#[from] ParseError),
    /// The auth key could not be created.
    #[error("auth key creation failed: {0}")]
    Auth(String),
    /// The client is not connected (call `start` or `connect` first).
    #[error("client is not connected")]
    NotConnected,
    /// The client is already connected.
    #[error("client is already connected")]
    AlreadyConnected,
    /// The client is already initialized: `initialize` was called twice, or
    /// `disconnect` before `terminate` (pyrofork's "Client is already
    /// initialized" / "Can't disconnect an initialized client").
    #[error("client is already initialized")]
    AlreadyInitialized,
    /// The client is not initialized: `terminate` without `initialize`
    /// (pyrofork's "Client is already terminated").
    #[error("client is not initialized")]
    NotInitialized,
    /// The peer is not in the cache and could not be resolved.
    #[error("peer not found: {0}")]
    PeerNotFound(String),
    /// The session is not logged in, or a login needs an answer that was not given.
    #[error("login required: {0}")]
    LoginRequired(&'static str),
    /// A method was called with arguments it cannot use (pyrofork's `ValueError`).
    #[error("invalid argument: {0}")]
    InvalidArgument(&'static str),
    /// A local file could not be read or written.
    #[error("I/O error: {0}")]
    Io(String),
    /// A transfer's progress callback stopped it (pyrofork `StopTransmission`).
    #[error("transmission stopped")]
    TransmissionStopped,
    /// Nothing came in time (pyrofork's `asyncio.TimeoutError` of
    /// `wait_for_message` and `wait_for_callback_query`).
    #[error("timed out")]
    Timeout,
    /// A pyromod listener got nothing in time (pyrofork `ListenerTimeout`).
    #[error("the listener timed out after {0:?}")]
    ListenerTimeout(std::time::Duration),
    /// A pyromod listener was stopped (pyrofork `ListenerStopped`).
    #[error("the listener was stopped")]
    ListenerStopped,
    /// Telegram answered with something this version does not handle.
    #[error("unexpected answer: {0}")]
    UnexpectedAnswer(&'static str),
    /// join_chat: a guard bot of the chat must approve the join in its Web
    /// App first (pyrofork `GuardBotApprovalRequired`).
    #[error("the guard bot {bot_id} must approve the join request {query_id} in its Web App")]
    GuardBotApprovalRequired {
        /// The guard bot's id.
        bot_id: i64,
        /// The join request's id.
        query_id: i64,
        /// The guard bot, if Telegram sent it.
        bot: Option<Box<User>>,
    },
}

impl ClientError {
    /// The RPC error, if this is one.
    pub fn rpc(&self) -> Option<&RpcError> {
        match self {
            ClientError::Invocation(InvocationError::Rpc(e)) => Some(e),
            _ => None,
        }
    }
}
