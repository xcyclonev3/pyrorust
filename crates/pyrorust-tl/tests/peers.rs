//! Peers carried by results (what the client caches after each request,
//! like pyrofork's `invoke`).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use pyrorust_tl::{enums, types, Deserializable, Peers};

fn user(id: i64) -> enums::User {
    let enums::User::User(mut u) =
        enums::User::from_bytes(&common::golden("types.user", "unset")).unwrap()
    else {
        panic!("not a user")
    };
    u.id = id;
    enums::User::User(u)
}

fn chat(id: i64) -> enums::Chat {
    let enums::Chat::Chat(mut c) =
        enums::Chat::from_bytes(&common::golden("types.chat", "unset")).unwrap()
    else {
        panic!("not a chat")
    };
    c.id = id;
    enums::Chat::Chat(c)
}

fn ids<T: Peers>(value: &T) -> (Vec<i64>, Vec<i64>) {
    let (mut users, mut chats) = (Vec::new(), Vec::new());
    value.collect_peers(&mut users, &mut chats);
    (
        users
            .iter()
            .map(|u| match u {
                enums::User::User(u) => u.id,
                enums::User::UserEmpty(u) => u.id,
            })
            .collect(),
        chats
            .iter()
            .map(|c| match c {
                enums::Chat::Chat(c) => c.id,
                _ => 0,
            })
            .collect(),
    )
}

fn updates(users: Vec<enums::User>, chats: Vec<enums::Chat>) -> enums::Updates {
    types::Updates {
        updates: vec![],
        users,
        chats,
        date: 0,
        seq: 0,
    }
    .into()
}

#[test]
fn top_level_users_and_chats() {
    assert_eq!(
        ids(&updates(vec![user(1), user(2)], vec![chat(3)])),
        (vec![1, 2], vec![3])
    );
    let resolved: enums::contacts::ResolvedPeer = types::contacts::ResolvedPeer {
        peer: types::PeerUser { user_id: 1 }.into(),
        chats: vec![],
        users: vec![user(1)],
    }
    .into();
    assert_eq!(ids(&resolved), (vec![1], vec![]));
}

#[test]
fn nested_updates() {
    let joined: enums::messages::ChatInviteJoinResult = types::messages::ChatInviteJoinResultOk {
        updates: updates(vec![user(4)], vec![chat(5)]),
    }
    .into();
    assert_eq!(ids(&joined), (vec![4], vec![5]));
}

#[test]
fn constructors_without_peers_and_vectors_carry_none() {
    assert_eq!(ids(&enums::Updates::UpdatesTooLong), (vec![], vec![]));
    // pyrofork's getattr(r, "users", []) on a list: nothing (get_me caches by hand).
    assert_eq!(ids(&vec![user(1)]), (vec![], vec![]));
    assert_eq!(ids(&true), (vec![], vec![]));
}
