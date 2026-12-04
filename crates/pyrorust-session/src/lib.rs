//! MTProto session lifecycle: invoke, retries, flood waits, reconnects and DC migration.
//!
//! Port of pyrofork's `pyrogram/session/session.py`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod auth;
mod error;
pub mod retry;
mod session;
#[cfg(feature = "testing")]
pub mod testing;

pub use auth::{create_auth_key, create_auth_key_with_keys};
pub use error::{bad_msg_description, InvocationError};
pub use retry::RetryPolicy;
pub use session::{InitParams, Session, SessionConfig};
