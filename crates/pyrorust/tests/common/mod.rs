//! Helpers shared by the client's integration tests.

#![allow(dead_code, clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::io::Read;

use pyrorust_tl::{enums, types, Deserializable};

/// A unix time used by the tests' messages and updates.
pub const DATE: i32 = 1_700_000_000;

/// A combinator serialised by pyrofork (crates/pyrorust-tl/tests/vectors).
pub fn golden(name: &str) -> Vec<u8> {
    let gz = include_bytes!("../../../pyrorust-tl/tests/vectors/pyrofork_combinators.txt.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(&gz[..])
        .read_to_string(&mut text)
        .unwrap();
    let prefix = format!("{name} ");
    let line = text.lines().find(|l| l.starts_with(&prefix)).unwrap();
    hex::decode(&line[prefix.len()..]).unwrap()
}

/// A user with an access hash of `id * 7`.
pub fn raw_user(id: i64, first_name: &str, username: Option<&str>, bot: bool) -> enums::User {
    let enums::User::User(mut u) = enums::User::from_bytes(&golden("types.user unset")).unwrap()
    else {
        panic!("not a user")
    };
    u.id = id;
    u.access_hash = Some(id * 7);
    u.first_name = Some(first_name.into());
    u.username = username.map(Into::into);
    u.bot = bot;
    // `bot` and `bot_info_version` share flags.14: bots always carry both.
    u.bot_info_version = bot.then_some(1);
    enums::User::User(u)
}

/// A private chat peer.
pub fn peer_user(id: i64) -> enums::Peer {
    types::PeerUser { user_id: id }.into()
}

/// A text message in `chat`.
pub fn raw_message(id: i32, chat: enums::Peer, text: &str, out: bool) -> enums::Message {
    let enums::Message::Message(mut m) =
        enums::Message::from_bytes(&golden("types.message unset")).unwrap()
    else {
        panic!("not a message")
    };
    m.id = id;
    m.peer_id = chat;
    m.message = text.into();
    m.out = out;
    m.date = DATE;
    enums::Message::Message(m)
}
