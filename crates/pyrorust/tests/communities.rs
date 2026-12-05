//! The community methods, compared byte for byte with every request
//! pyrofork makes and with what it gives (tests/vectors/gen_community_vectors.py).
//! The fake server gives pyrofork's answers, in order. The client is a
//! user, as the generator's.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::Chat;
use pyrorust::ClientError;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, input_channel, raw_user, responder, started, WorkDir};

const COMMUNITY: i64 = -1_000_000_000_500;
const CHANNEL: i64 = -1_000_000_000_400;
const ME_ID: i64 = 5_000_000_001;
const REQUESTS: [u32; 9] = [
    functions::communities::Create::CONSTRUCTOR_ID,
    functions::communities::TogglePeerLink::CONSTRUCTOR_ID,
    functions::communities::GetJoinedCommunities::CONSTRUCTOR_ID,
    functions::communities::ToggleCommunityCollapsedInDialogs::CONSTRUCTOR_ID,
    functions::communities::GetPeerLinkRequests::CONSTRUCTOR_ID,
    functions::communities::TogglePeerLinkRequestApproval::CONSTRUCTOR_ID,
    functions::communities::ToggleAllPeerLinkRequestApproval::CONSTRUCTOR_ID,
    functions::communities::ToggleParticipantBanned::CONSTRUCTOR_ID,
    functions::communities::GetParticipantJoinedChats::CONSTRUCTOR_ID,
];

fn channel(id: i64, access_hash: i64, title: &str) -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = id;
    c.access_hash = Some(access_hash);
    c.megagroup = true;
    c.title = title.into();
    enums::Chat::Channel(c)
}

/// pyrofork's inputPeerChannel in the InputChannel of the community, after
/// the flags or first (D57).
fn normalise(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_CHANNEL: [u8; 4] = 0x27bc_bbfc_u32.to_le_bytes();
    const INPUT_CHANNEL: [u8; 4] = 0xf35a_ec28_u32.to_le_bytes();
    let mut out = input_channel(body);
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    let flagged = [
        functions::communities::TogglePeerLink::CONSTRUCTOR_ID,
        functions::communities::ToggleCommunityCollapsedInDialogs::CONSTRUCTOR_ID,
        functions::communities::TogglePeerLinkRequestApproval::CONSTRUCTOR_ID,
        functions::communities::ToggleAllPeerLinkRequestApproval::CONSTRUCTOR_ID,
        functions::communities::ToggleParticipantBanned::CONSTRUCTOR_ID,
    ];
    if flagged.contains(&id) && out[8..12] == INPUT_PEER_CHANNEL {
        out[8..12].copy_from_slice(&INPUT_CHANNEL);
    }
    out
}

fn chat(c: &Chat) -> Value {
    json!([
        c.id,
        format!("{:?}", c.kind).to_uppercase(),
        c.title,
        c.is_creator,
        c.is_collapsed,
    ])
}

fn value(r: Result<bool, ClientError>) -> Value {
    json!({"value": r.unwrap()})
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if id == functions::users::GetUsers::CONSTRUCTOR_ID {
            // The user the generator's client is.
            return Some(vec![Reply::Result(
                vec![raw_user(ME_ID, "Me", None, false)].to_bytes(),
            )]);
        }
        if !REQUESTS.contains(&id) {
            return None;
        }
        Some(vec![match answers.lock().unwrap().pop_front() {
            Some(answer) => Reply::Result(hex::decode(answer).unwrap()),
            // A request pyrofork doesn't make fails instead of waiting.
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("communities-golden");
    let client = started(&server, &dir).await;
    assert!(!client.me().unwrap().is_bot);
    client
        .fetch_peers(
            &[raw_user(8, "Bob", None, false)],
            &[channel(500, 5, "Comm"), channel(400, 4, "Super")],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_communities.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 25);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let chats = |c: Vec<Chat>| json!({"chats": c.iter().map(chat).collect::<Vec<_>>()});
        let requests = |limit| {
            let client = &client;
            async move {
                let r = client
                    .get_community_chat_requests(COMMUNITY, limit)
                    .await
                    .unwrap();
                if r.is_empty() {
                    return json!({"chats": []});
                }
                json!({"chat_requests": r.iter().map(|x| json!([
                    chat(&x.chat),
                    x.requested_by.as_ref().map(|u| u.id),
                    x.date,
                    x.is_hidden,
                ])).collect::<Vec<_>>()})
            }
        };
        let got = match name {
            "create" => {
                let c = client
                    .create_community("Comm", CHANNEL, Some("About"), true)
                    .await
                    .unwrap();
                json!({"chat": c.as_ref().map(chat)})
            }
            "create plain" | "create no community" | "create short" | "create combined" => {
                let c = client
                    .create_community("Comm", CHANNEL, None, false)
                    .await
                    .unwrap();
                json!({"chat": c.as_ref().map(chat)})
            }
            "add" | "add shown" => value(
                client
                    .add_chat_to_community(COMMUNITY, CHANNEL, false)
                    .await,
            ),
            "add hidden" => value(client.add_chat_to_community(COMMUNITY, CHANNEL, true).await),
            "remove" => value(client.remove_chat_from_community(COMMUNITY, CHANNEL).await),
            "joined" | "joined slice" => chats(client.get_joined_communities().await.unwrap()),
            "collapse" => value(client.set_community_collapsed(COMMUNITY, true).await),
            "expand" => value(client.set_community_collapsed(COMMUNITY, false).await),
            "requests" | "requests empty" | "requests then empty" => requests(0).await,
            "requests limit" => requests(2).await,
            "requests pages" => requests(150).await,
            "approve" => value(
                client
                    .approve_community_chat_request(COMMUNITY, CHANNEL)
                    .await,
            ),
            "decline" => value(
                client
                    .decline_community_chat_request(COMMUNITY, CHANNEL)
                    .await,
            ),
            "approve all" => value(client.approve_all_community_chat_requests(COMMUNITY).await),
            "decline all" => value(client.decline_all_community_chat_requests(COMMUNITY).await),
            "ban" => value(client.ban_community_member(COMMUNITY, 8).await),
            "unban" => value(client.unban_community_member(COMMUNITY, 8).await),
            "member chats" => {
                let c = client
                    .get_community_member_chats(COMMUNITY, 8)
                    .await
                    .unwrap();
                json!({
                    "owned": c.owned_chats.iter().map(chat).collect::<Vec<_>>(),
                    "joined": c.joined_chats.iter().map(chat).collect::<Vec<_>>(),
                })
            }
            other => panic!("unknown case {other}"),
        };
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(got, want, "{name}");
        let requests: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| hex::encode(normalise(&r.body)))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(normalise(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }

    // Something not a community is refused before anything is sent.
    let before = server.requests().len();
    assert!(matches!(
        client.ban_community_member(8, 8).await,
        Err(ClientError::InvalidArgument(_))
    ));
    assert_eq!(server.requests().len(), before);
}
