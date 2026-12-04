//! Generated Telegram API (TL) types and functions.
//!
//! The schema in `tl/` (copied from pyrofork, layer [`LAYER`]) is turned
//! into Rust by `build.rs` with pyrorust-tl-gen:
//!
//! - [`types`]: one struct per constructor (`types::InputPeerUser`),
//! - [`enums`]: one enum per boxed type (`enums::InputPeer`), a variant per constructor,
//! - [`functions`]: one struct per RPC function, implementing [`RemoteCall`].
//!
//! [`core`] holds what pyrofork writes by hand in `pyrogram/raw/core`
//! (`message`, `msg_container`, `gzip_packed`, `rpc_result`, `future_salts`).
//!
//! Deserialisation never panics on malformed input: truncated data, unknown
//! constructors, negative lengths and excessive nesting are [`DeserializeError`]s.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod core;
mod deserialize;
mod serialize;

pub use deserialize::{Deserializable, DeserializeError, Reader, MAX_DEPTH};
pub use serialize::Serializable;

/// A TL object with a constructor id.
pub trait Identifiable {
    /// The constructor (or function) id.
    const CONSTRUCTOR_ID: u32;
}

/// A TL function: serialisable as a request, with the type of its result.
pub trait RemoteCall: Serializable {
    /// What the server answers with.
    type Return: Deserializable + Peers;
}

impl<R: RemoteCall + ?Sized> RemoteCall for &R {
    type Return = R::Return;
}

/// The users and chats a value carries: its `users` and `chats` fields, and
/// those of an `updates` field of type `Updates` (pyrofork's `invoke` caches
/// them after every request). Vectors and primitives carry none, as in
/// pyrofork (`users.getUsers` results are cached by the methods using them).
pub trait Peers {
    /// Appends the users and chats of `self`.
    fn collect_peers<'a>(
        &'a self,
        users: &mut Vec<&'a enums::User>,
        chats: &mut Vec<&'a enums::Chat>,
    ) {
        let _ = (users, chats);
    }
}

impl Peers for bool {}
impl Peers for i32 {}
impl Peers for i64 {}
impl Peers for f64 {}
impl Peers for String {}
impl Peers for [u8; 16] {}
impl Peers for [u8; 32] {}
impl<T> Peers for Vec<T> {}
impl Peers for core::FutureSalts {}

#[allow(
    clippy::all,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    non_camel_case_types,
    non_snake_case,
    unused_imports
)]
mod generated {
    include!(concat!(env!("OUT_DIR"), "/generated.rs"));
}

pub use generated::{enums, functions, name_for_id, roundtrip_any, types, LAYER};
