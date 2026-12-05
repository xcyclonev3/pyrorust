//! The invite link methods (pyrofork create_chat_invite_link,
//! edit_chat_invite_link, revoke_chat_invite_link, export_chat_invite_link,
//! get_chat_invite_link, delete_chat_invite_link,
//! delete_chat_admin_invite_links, get_chat_admin_invite_links(_count),
//! get_chat_admins_with_invite_links, get_chat_invite_link_joiners(_count),
//! get_chat_join_requests and the approve / decline methods), compared byte
//! for byte with every request pyrofork makes and with what it returns
//! (tests/vectors/gen_invite_link_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{ChatInviteLink, ChatJoinRequest, ChatJoiner};
use pyrorust::{ClientError, CreateChatInviteLinkOptions, EditChatInviteLinkOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_000_000_000_400;
const LINK: &str = "https://t.me/+abc";
const DATE: i32 = 1_700_000_000;

/// The requests of these methods, answered from the vectors.
const REQUESTS: [u32; 10] = [
    functions::messages::ExportChatInvite::CONSTRUCTOR_ID,
    functions::messages::EditExportedChatInvite::CONSTRUCTOR_ID,
    functions::messages::GetExportedChatInvite::CONSTRUCTOR_ID,
    functions::messages::GetExportedChatInvites::CONSTRUCTOR_ID,
    functions::messages::DeleteExportedChatInvite::CONSTRUCTOR_ID,
    functions::messages::DeleteRevokedExportedChatInvites::CONSTRUCTOR_ID,
    functions::messages::GetAdminsWithInvites::CONSTRUCTOR_ID,
    functions::messages::GetChatInviteImporters::CONSTRUCTOR_ID,
    functions::messages::HideChatJoinRequest::CONSTRUCTOR_ID,
    functions::messages::HideAllChatJoinRequests::CONSTRUCTOR_ID,
];

/// pyrofork sends `resolve_peer`'s InputPeerUser where the schema wants an
/// InputUser; pyrorust sends that. Same fields (a user of the generator has
/// access hash 7 * id), other constructor id.
fn normalise(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    let mut out = body.to_vec();
    for i in 0..(body.len() + 1).saturating_sub(20) {
        let long = |at: usize| i64::from_le_bytes(body[at..at + 8].try_into().unwrap());
        if body[i..].starts_with(&INPUT_PEER_USER) && long(i + 12) == 7 * long(i + 4) {
            out[i..i + 4].copy_from_slice(&INPUT_USER);
        }
    }
    out
}

fn link(i: &ChatInviteLink) -> Value {
    json!([
        i.invite_link,
        i.date,
        i.is_primary,
        i.is_revoked,
        i.creator.as_ref().map(|u| u.id),
        i.creator.as_ref().and_then(|u| u.first_name.clone()),
        i.name,
        i.creates_join_request,
        i.start_date,
        i.expire_date,
        i.member_limit,
        i.member_count,
        i.pending_join_request_count,
        i.subscription_expired,
        i.subscription_period,
        i.subscription_price
    ])
}

fn joiner(j: &ChatJoiner) -> Value {
    json!([
        j.user.id,
        j.user.first_name,
        j.date,
        j.bio,
        j.pending,
        j.approved_by.as_ref().map(|u| u.id)
    ])
}

fn supergroup() -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = 400;
    c.access_hash = Some(4);
    c.megagroup = true;
    c.title = "Super".into();
    enums::Chat::Channel(c)
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<Vec<u8>>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if !REQUESTS.contains(&id) {
            return None;
        }
        Some(vec![match answers.lock().unwrap().pop_front() {
            Some(answer) => Reply::Result(answer),
            // A request pyrofork doesn't make fails instead of waiting.
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("invite-links-golden");
    let client = started(&server, &dir).await;
    // resolve_peer's peers in the generator: users (access hash 7 * id) and
    // the supergroup (access hash 4).
    client
        .fetch_peers(
            &[
                raw_user(7, "Alice", None, false),
                raw_user(8, "Bob", None, false),
            ],
            &[supergroup()],
        )
        .unwrap();
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("vectors/pyrofork_invite_links.json")).unwrap();
    let one = |r: Result<ChatInviteLink, ClientError>| json!({"link": link(&r.unwrap())});
    let links = |r: Result<Vec<ChatInviteLink>, ClientError>| json!({"links": r.unwrap().iter().map(link).collect::<Vec<_>>()});
    let joiners = |r: Result<Vec<ChatJoiner>, ClientError>| json!({"joiners": r.unwrap().iter().map(joiner).collect::<Vec<_>>()});
    let value = |r: Result<bool, ClientError>| json!({"value": r.unwrap()});
    let count = |r: Result<i32, ClientError>| json!({"value": r.unwrap()});
    for case in &cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| hex::decode(a.as_str().unwrap()).unwrap())
            .collect();
        let before = server.requests().len();
        let got = match name {
            "create" => one(client
                .create_chat_invite_link(SUPERGROUP, CreateChatInviteLinkOptions::default())
                .await),
            "create full" => one(client
                .create_chat_invite_link(
                    SUPERGROUP,
                    CreateChatInviteLinkOptions {
                        name: Some("Friends".into()),
                        expire_date: Some(DATE + 60),
                        member_limit: Some(5),
                        creates_join_request: true,
                        subscription_period: Some(2_592_000),
                        subscription_price: Some(50),
                    },
                )
                .await),
            "create period only" | "create free subscription" => one(client
                .create_chat_invite_link(
                    SUPERGROUP,
                    CreateChatInviteLinkOptions {
                        subscription_period: Some(2_592_000),
                        subscription_price: (name == "create free subscription").then_some(0),
                        ..CreateChatInviteLinkOptions::default()
                    },
                )
                .await),
            "create price only" => one(client
                .create_chat_invite_link(
                    SUPERGROUP,
                    CreateChatInviteLinkOptions {
                        subscription_period: Some(0),
                        subscription_price: Some(50),
                        ..CreateChatInviteLinkOptions::default()
                    },
                )
                .await),
            "edit" => one(client
                .edit_chat_invite_link(
                    SUPERGROUP,
                    LINK,
                    EditChatInviteLinkOptions {
                        name: Some("New".into()),
                        expire_date: Some(DATE + 60),
                        member_limit: Some(3),
                        creates_join_request: Some(false),
                    },
                )
                .await),
            "edit nothing" => one(client
                .edit_chat_invite_link(SUPERGROUP, LINK, EditChatInviteLinkOptions::default())
                .await),
            "revoke" | "revoke primary" => {
                one(client.revoke_chat_invite_link(SUPERGROUP, LINK).await)
            }
            "export" => json!({"value": client.export_chat_invite_link(SUPERGROUP).await.unwrap()}),
            "get" => one(client.get_chat_invite_link(SUPERGROUP, LINK).await),
            "delete" => value(client.delete_chat_invite_link(SUPERGROUP, LINK).await),
            "delete admin links" => {
                value(client.delete_chat_admin_invite_links(SUPERGROUP, 8).await)
            }
            "admin links" => links(
                client
                    .get_chat_admin_invite_links(SUPERGROUP, 8, false, 0)
                    .await,
            ),
            "admin links revoked limit" => links(
                client
                    .get_chat_admin_invite_links(SUPERGROUP, 8, true, 1)
                    .await,
            ),
            "admin links count" => count(
                client
                    .get_chat_admin_invite_links_count(SUPERGROUP, 8, false)
                    .await,
            ),
            "admin links count revoked" => count(
                client
                    .get_chat_admin_invite_links_count(SUPERGROUP, 8, true)
                    .await,
            ),
            "admins" => {
                let admins = client
                    .get_chat_admins_with_invite_links(SUPERGROUP)
                    .await
                    .unwrap();
                json!({"admins": admins.iter().map(|a| json!([
                    a.admin.id,
                    a.chat_invite_links_count,
                    a.revoked_chat_invite_links_count
                ])).collect::<Vec<_>>()})
            }
            "joiners" => joiners(
                client
                    .get_chat_invite_link_joiners(SUPERGROUP, LINK, 0)
                    .await,
            ),
            "joiners limit" => joiners(
                client
                    .get_chat_invite_link_joiners(SUPERGROUP, LINK, 1)
                    .await,
            ),
            "joiners count" => count(
                client
                    .get_chat_invite_link_joiners_count(SUPERGROUP, LINK)
                    .await,
            ),
            "join requests" => joiners(client.get_chat_join_requests(SUPERGROUP, 0, "").await),
            "join requests query" => {
                joiners(client.get_chat_join_requests(SUPERGROUP, 2, "al").await)
            }
            "approve" => value(client.approve_chat_join_request(SUPERGROUP, 7).await),
            "decline" => value(client.decline_chat_join_request(SUPERGROUP, 7).await),
            "approve all" => value(
                client
                    .approve_all_chat_join_requests(SUPERGROUP, None)
                    .await,
            ),
            "decline all link" => value(
                client
                    .decline_all_chat_join_requests(SUPERGROUP, Some(LINK))
                    .await,
            ),
            other => panic!("no Rust call for {other}"),
        };
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(got, want, "{name}");
        let sent: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| hex::encode(&r.body))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(normalise(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(sent, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
    assert_eq!(cases.len(), 27);

    // The bound ChatJoinRequest methods make approve / decline's requests.
    let request = ChatJoinRequest::from_raw(
        &types::UpdateBotChatInviteRequester {
            peer: types::PeerChannel { channel_id: 400 }.into(),
            date: DATE,
            user_id: 7,
            about: String::new(),
            invite: enums::ExportedChatInvite::ChatInvitePublicJoinRequests,
            qts: 1,
            query_id: None,
        },
        &Default::default(),
        &[(400, supergroup())].into_iter().collect(),
    );
    for (name, approve) in [("approve", true), ("decline", false)] {
        let case = cases.iter().find(|c| c["case"] == name).unwrap();
        *queue.lock().unwrap() =
            [hex::decode(case["answers"][0].as_str().unwrap()).unwrap()].into();
        let before = server.requests().len();
        let done = if approve {
            request.approve(&client).await
        } else {
            request.decline(&client).await
        };
        assert!(done.unwrap(), "bound {name}");
        let sent = &server.requests()[before..];
        assert_eq!(sent.len(), 1, "bound {name}");
        assert_eq!(
            hex::encode(&sent[0].body),
            hex::encode(normalise(
                &hex::decode(case["requests"][0].as_str().unwrap()).unwrap()
            )),
            "bound {name}"
        );
    }
    client.stop().await;
}

/// pyrofork `InviteLinkImporter._parse` (no method of pyrofork uses it).
#[test]
fn invite_link_importers_match_pyrofork() {
    use pyrorust_tl::Deserializable;
    let v: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_invite_link_importers.json")).unwrap();
    let answer = pyrorust_tl::enums::messages::ChatInviteImporters::from_bytes(
        &hex::decode(v["answer"].as_str().unwrap()).unwrap(),
    )
    .unwrap();
    let got: Vec<Value> = pyrorust::types::InviteLinkImporter::from_importers(&answer)
        .iter()
        .map(|i| json!([i.date, i.user.id, i.user.first_name]))
        .collect();
    assert_eq!(json!(got), v["importers"]);
}
