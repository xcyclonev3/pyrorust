//! MTProto 2.0: auth key generation, message encryption, containers and transports.
//!
//! Port of pyrofork's `pyrogram/crypto/mtproto.py`, `pyrogram/session/auth.py`,
//! `pyrogram/session/internals` and `pyrogram/connection`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod connection;
pub mod dc;
pub mod encryption;
pub mod message;
pub mod transport;
