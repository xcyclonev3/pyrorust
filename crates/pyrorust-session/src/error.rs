//! Errors of requests.

use pyrorust_errors::{RpcError, RpcErrorKind};
use pyrorust_tl::DeserializeError;

/// Why a request failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum InvocationError {
    /// Telegram answered with an error.
    #[error(transparent)]
    Rpc(#[from] RpcError),
    /// No answer within the request timeout.
    #[error("request timed out")]
    Timeout,
    /// The connection broke before the answer arrived; the request may be retried.
    #[error("connection lost")]
    ConnectionLost,
    /// Connecting failed.
    #[error("connection failed: {0}")]
    Connection(String),
    /// The session is stopped.
    #[error("session stopped")]
    Stopped,
    /// The server rejected the message (bad_msg_notification) too many times.
    #[error("bad message notification {code}: {description}")]
    BadMessage {
        /// The error code (16, 17, 18, 19, 20, 32-35, 48, 64).
        code: i32,
        /// What it means.
        description: &'static str,
    },
    /// The answer could not be read as the request's result type.
    #[error("malformed answer: {0}")]
    Deserialize(#[from] DeserializeError),
    /// The server says the authorization key does not exist (transport error -404).
    #[error("auth key not found: delete the session and log in again")]
    AuthKeyNotFound,
    /// The request gate refused the request; it was not sent and is never retried.
    #[error("request {name} blocked: {reason}")]
    Blocked {
        /// The TL name of the request inside its wrappers.
        name: &'static str,
        /// The reason the gate gave.
        reason: String,
    },
}

impl InvocationError {
    /// Whether retrying may help.
    pub fn is_retryable(&self) -> bool {
        match self {
            InvocationError::Timeout
            | InvocationError::ConnectionLost
            | InvocationError::Connection(_) => true,
            InvocationError::Rpc(e) => matches!(e.code, 500 | 503),
            _ => false,
        }
    }

    /// The flood wait in seconds, for FLOOD_WAIT_X / FLOOD_PREMIUM_WAIT_X.
    pub fn flood_wait(&self) -> Option<u64> {
        match self {
            InvocationError::Rpc(e)
                if e.is(RpcErrorKind::FloodWait) || e.is(RpcErrorKind::FloodPremiumWait) =>
            {
                e.value
            }
            _ => None,
        }
    }
}

/// The description of a `bad_msg_notification` error code.
pub fn bad_msg_description(code: i32) -> &'static str {
    match code {
        16 => "The msg_id is too low, the client time has to be synchronized.",
        17 => "The msg_id is too high, the client time has to be synchronized.",
        18 => "Incorrect two lower order of the msg_id bits, the server expects the client message msg_id to be divisible by 4.",
        19 => "The container msg_id is the same as the msg_id of a previously received message.",
        20 => "The message is too old, it cannot be verified by the server.",
        32 => "The msg_seqno is too low.",
        33 => "The msg_seqno is too high.",
        34 => "An even msg_seqno was expected, but an odd one was received.",
        35 => "An odd msg_seqno was expected, but an even one was received.",
        48 => "Incorrect server salt.",
        64 => "Invalid container.",
        _ => "Unknown error code",
    }
}
