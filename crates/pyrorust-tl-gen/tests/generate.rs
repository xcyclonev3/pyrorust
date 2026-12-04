//! Generator tests on a small schema; the full schema is compiled by pyrorust-tl.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use pyrorust_tl_gen::{generate, GenError};
use pyrorust_tl_parser::parse_tl_file;

const SCHEMA: &str = "
inputPeerEmpty#7f3b18ea = InputPeer;
inputPeerUser#dde8a54c user_id:long access_hash:long = InputPeer;
user#1 flags:# self:flags.10?true type:flags.0?string id:long = User;
messages.messages#2 messages:Vector<long> = messages.Messages;
---functions---
users.getUsers#d91a548 id:Vector<InputPeer> = Vector<User>;
invokeWithLayer#da9b0d0d {X:Type} layer:int query:!X = X;
";

fn code() -> String {
    let defs: Vec<_> = parse_tl_file(SCHEMA).map(|d| d.unwrap()).collect();
    generate(&defs, 234).expect("generated")
}

#[test]
fn generates_structs_enums_and_functions() {
    let code = code();
    for needle in [
        "pub struct InputPeerUser {",
        "pub user_id: i64,",
        "pub enum InputPeer {",
        "InputPeerEmpty,",
        "InputPeerUser(::std::boxed::Box<crate::types::InputPeerUser>),",
        "pub mod messages {",
        "pub messages: ::std::vec::Vec<i64>,",
        "pub struct GetUsers {",
        "type Return = ::std::vec::Vec<crate::enums::User>;",
        "pub struct InvokeWithLayer<X> {",
        "pub query: X,",
        "type Return = X::Return;",
        "pub const LAYER: i32 = 234;",
        "const CONSTRUCTOR_ID: u32 = 0xdde8a54c;",
    ] {
        assert!(code.contains(needle), "missing {needle:?}");
    }
}

#[test]
fn escapes_rust_keywords_in_field_names() {
    let code = code();
    assert!(code.contains("pub is_self: bool,"), "self -> is_self");
    assert!(code.contains("pub r#type: ::std::option::Option<::std::string::String>,"));
}

#[test]
fn rejects_unsupported_bare_types() {
    let defs: Vec<_> = parse_tl_file("a#1 x:someBare = A;")
        .map(|d| d.unwrap())
        .collect();
    assert!(matches!(
        generate(&defs, 1),
        Err(GenError::Unsupported { .. })
    ));
}

#[test]
fn rejects_duplicate_rust_names() {
    let defs: Vec<_> = parse_tl_file("foo_bar#1 = A;\nfooBar#2 = A;")
        .map(|d| d.unwrap())
        .collect();
    assert!(matches!(
        generate(&defs, 1),
        Err(GenError::DuplicateName { .. })
    ));
}

#[test]
fn peers_come_from_users_chats_and_nested_updates() {
    let schema = "
user#1 id:long = User;
chat#2 id:long = Chat;
updates#3 users:Vector<User> chats:Vector<Chat> = Updates;
updatesTooLong#4 = Updates;
ok#5 updates:Updates = JoinResult;
maybe#6 flags:# users:flags.0?Vector<User> = Maybe;
other#7 ids:Vector<long> = Other;
";
    let defs: Vec<_> = parse_tl_file(schema).map(|d| d.unwrap()).collect();
    let code = generate(&defs, 1).unwrap();
    for needle in [
        "impl crate::Peers for Updates {",
        "        users.extend(self.users.iter());\n        chats.extend(self.chats.iter());",
        "        crate::Peers::collect_peers(&self.updates, users, chats);",
        "        if let ::std::option::Option::Some(v) = &self.users {",
        "            Self::Updates(x) => crate::Peers::collect_peers(x.as_ref(), users, chats),",
        "impl crate::Peers for Other {}",
    ] {
        assert!(code.contains(needle), "missing {needle:?}");
    }
}
