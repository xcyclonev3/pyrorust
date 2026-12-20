//! MTProto session lifecycle: invoke, retries, flood waits, reconnects and DC migration.
//!
//! An MTProto session: one connection to a data center, with acks, resends, salts and reconnects.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod auth;
mod error;
mod gate;
pub mod retry;
mod session;
#[cfg(feature = "testing")]
pub mod testing;

pub use auth::{create_auth_key, create_auth_key_with_keys};
pub use error::{bad_msg_description, InvocationError};
pub use gate::{current_internal, internal, GateSlot, Internal, RequestGate, RequestInfo};
pub use retry::{peel, RetryPolicy};
pub use session::{InitParams, Session, SessionConfig};
