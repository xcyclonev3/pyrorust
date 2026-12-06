//! MTProto 2.0: auth key generation, message encryption, containers and transports.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod auth;
pub mod connection;
pub mod dc;
pub mod encryption;
pub mod message;
#[cfg(feature = "testing")]
pub mod testing;
pub mod transport;
