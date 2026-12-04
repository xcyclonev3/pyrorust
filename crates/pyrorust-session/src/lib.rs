//! MTProto session lifecycle: invoke, retries, flood waits, reconnects and DC migration.
//!
//! Port of pyrofork's `pyrogram/session/session.py`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod error;
pub mod retry;

pub use error::{bad_msg_description, InvocationError};
pub use retry::RetryPolicy;
