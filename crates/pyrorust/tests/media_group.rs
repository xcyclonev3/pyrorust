//! Media groups (pyrofork `get_media_group`, `copy_media_group`,
//! `forward_media_group`): the requests compared byte for byte with
//! pyrofork's (tests/vectors/gen_media_group_vectors.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use pyrorust::parser::ParseMode;
use pyrorust::{
    Client, ClientError, CopyMediaGroupOptions, ForwardOptions, GroupCaptions, GroupSpoilers,
    PeerRef,
};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_storage::{PeerKind, PeerRecord};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

use common::{input_channel, input_users, peer_user, raw_message, responder, started, updates};
use common::{WorkDir, USER_ID};

const CHANNEL: i64 = -1_000_000_001_234;

/// The requests compared with pyrofork's.
const COMPARED: [u32; 4] = [
    functions::messages::GetMessages::CONSTRUCTOR_ID,
    functions::channels::GetMessages::CONSTRUCTOR_ID,
    functions::messages::SendMultiMedia::CONSTRUCTOR_ID,
    functions::messages::ForwardMessages::CONSTRUCTOR_ID,
];

fn new_messages(count: usize) -> Vec<Reply> {
    let list = (0..count)
        .map(|i| {
            types::UpdateNewMessage {
                message: raw_message(100 + i as i32, peer_user(USER_ID), "", true),
                pts: 2 + i as i32,
                pts_count: 1,
            }
            .into()
        })
        .collect();
    vec![Reply::Result(updates(list, vec![]).to_bytes())]
}

fn serve(private: Vec<u8>, channel: Vec<u8>) -> pyrorust_session::testing::Responder {
    responder(move |r: &ReceivedRequest| match r.constructor_id() {
        functions::messages::GetMessages::CONSTRUCTOR_ID => {
            Some(vec![Reply::Result(private.clone())])
        }
        functions::channels::GetMessages::CONSTRUCTOR_ID => {
            Some(vec![Reply::Result(channel.clone())])
        }
        functions::users::GetUsers::CONSTRUCTOR_ID => {
            let q = functions::users::GetUsers::from_bytes(&r.body).unwrap();
            (q.id != [enums::InputUser::InputUserSelf])
                .then(|| vec![Reply::Result(Vec::<enums::User>::new().to_bytes())])
        }
        functions::messages::SendMultiMedia::CONSTRUCTOR_ID => {
            let q = functions::messages::SendMultiMedia::from_bytes(&r.body).unwrap();
            Some(new_messages(q.multi_media.len()))
        }
        functions::messages::ForwardMessages::CONSTRUCTOR_ID => {
            let q = functions::messages::ForwardMessages::from_bytes(&r.body).unwrap();
            Some(new_messages(q.id.len()))
        }
        _ => None,
    })
}

fn compared(server: &FakeServer) -> Vec<ReceivedRequest> {
    server
        .requests()
        .into_iter()
        .filter(|r| COMPARED.contains(&r.constructor_id()))
        .collect()
}

/// Random ids 0; pyrofork's requests with inputUser / inputChannel (D57)
/// and without an empty quote (D50).
fn normalized(body: &[u8], pyrofork: bool) -> Vec<u8> {
    let body = if pyrofork {
        input_channel(&input_users(body))
    } else {
        body.to_vec()
    };
    match u32::from_le_bytes(body[..4].try_into().unwrap()) {
        functions::messages::SendMultiMedia::CONSTRUCTOR_ID => {
            let mut q = functions::messages::SendMultiMedia::from_bytes(&body).unwrap();
            for single in &mut q.multi_media {
                let enums::InputSingleMedia::InputSingleMedia(s) = single;
                s.random_id = 0;
            }
            if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = &mut q.reply_to {
                if r.quote_text.as_deref() == Some("") {
                    r.quote_text = None;
                }
            }
            q.to_bytes()
        }
        functions::messages::ForwardMessages::CONSTRUCTOR_ID => {
            let mut q = functions::messages::ForwardMessages::from_bytes(&body).unwrap();
            q.random_id = vec![0; q.random_id.len()];
            q.to_bytes()
        }
        _ => body,
    }
}

async fn known_peers(client: &Client) {
    let peer = |id, access_hash, kind| PeerRecord {
        id,
        access_hash,
        kind,
        username: None,
        phone_number: None,
    };
    client
        .with_storage(|s| {
            s.update_peers(&[
                peer(777, 5439, PeerKind::User),
                peer(CHANNEL, 8638, PeerKind::Channel),
            ])
        })
        .unwrap()
        .unwrap();
}

async fn setup(test: &str) -> (FakeServer, WorkDir, Client, serde_json::Value) {
    let v: serde_json::Value =
        serde_json::from_str(include_str!("vectors/pyrofork_media_group.json")).unwrap();
    let answer = |chat: &str| hex::decode(v["answers"][chat].as_str().unwrap()).unwrap();
    let server = FakeServer::start(
        TransportKind::Abridged,
        serve(answer("private"), answer("channel")),
    )
    .await
    .unwrap();
    let dir = WorkDir::new(test);
    let client = started(&server, &dir).await;
    known_peers(&client).await;
    (server, dir, client, v)
}

#[tokio::test]
async fn media_groups_match_pyrofork() {
    let (server, _dir, client, v) = setup("media-group-golden").await;
    let copy = CopyMediaGroupOptions::default;
    let mut checked = 0;
    for case in v["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let before = compared(&server).len();
        let messages = match name {
            "get_private" => client.get_media_group(777, 20).await,
            "get_channel" => client.get_media_group(CHANNEL, 5).await,
            "copy_kept" => client.copy_media_group(PeerRef::Me, 777, 19, copy()).await,
            "copy_first_caption" => {
                let o = CopyMediaGroupOptions {
                    captions: Some(GroupCaptions::First("<b>x</b> **y**".into())),
                    parse_mode: Some(ParseMode::Html),
                    has_spoilers: Some(GroupSpoilers::All(true)),
                    reply_to_message_id: Some(42),
                    quote_text: Some("<i>q</i>".into()),
                    quote_offset: Some(2),
                    schedule_date: Some(common::DATE + 60),
                    protect_content: true,
                    allow_paid_broadcast: true,
                    message_effect_id: Some(5),
                    message_thread_id: Some(7),
                    disable_notification: true,
                    invert_media: Some(false),
                    send_as: Some(PeerRef::Me),
                    ..copy()
                };
                client.copy_media_group(PeerRef::Me, 777, 20, o).await
            }
            "copy_each_caption" => {
                let o = CopyMediaGroupOptions {
                    captions: Some(GroupCaptions::Each(vec![None, Some("**new**".into())])),
                    has_spoilers: Some(GroupSpoilers::Each(vec![false])),
                    reply_to_chat_id: Some(PeerRef::Id(777)),
                    reply_to_message_id: Some(3),
                    ..copy()
                };
                client.copy_media_group(777, 777, 21, o).await
            }
            "copy_story_reply" => {
                let o = CopyMediaGroupOptions {
                    reply_to_story_id: Some(8),
                    invert_media: Some(true),
                    ..copy()
                };
                client.copy_media_group(777, CHANNEL, 4, o).await
            }
            "copy_documents" => client.copy_media_group(PeerRef::Me, 777, 23, copy()).await,
            "forward" => {
                let o = ForwardOptions {
                    message_thread_id: Some(7),
                    disable_notification: true,
                    schedule_date: Some(common::DATE + 60),
                    drop_author: true,
                    remove_caption: true,
                    protect_content: true,
                    ..ForwardOptions::default()
                };
                client.forward_media_group(PeerRef::Me, 777, 19, o).await
            }
            "forward_channel" => {
                client
                    .forward_media_group(777, CHANNEL, 4, ForwardOptions::default())
                    .await
            }
            other => panic!("no Rust call for {other}"),
        }
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        if let Some(ids) = case.get("ids") {
            let ids: Vec<i64> = serde_json::from_value(ids.clone()).unwrap();
            let got: Vec<i64> = messages.iter().map(|m| i64::from(m.id)).collect();
            assert_eq!(got, ids, "{name}: messages");
        }
        let got: Vec<Vec<u8>> = compared(&server)[before..]
            .iter()
            .map(|r| normalized(&r.body, false))
            .collect();
        let want: Vec<Vec<u8>> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| normalized(&hex::decode(r.as_str().unwrap()).unwrap(), true))
            .collect();
        assert_eq!(got.len(), want.len(), "{name}: requests");
        for (i, (got, want)) in got.iter().zip(&want).enumerate() {
            if got != want {
                let show = |b: &[u8]| match u32::from_le_bytes(b[..4].try_into().unwrap()) {
                    functions::messages::SendMultiMedia::CONSTRUCTOR_ID => format!(
                        "{:?}",
                        functions::messages::SendMultiMedia::from_bytes(b).unwrap()
                    ),
                    functions::messages::ForwardMessages::CONSTRUCTOR_ID => format!(
                        "{:?}",
                        functions::messages::ForwardMessages::from_bytes(b).unwrap()
                    ),
                    _ => hex::encode(b),
                };
                panic!("{name} #{i}:\n got {}\nwant {}", show(got), show(want));
            }
        }
        checked += 1;
    }
    assert_eq!(checked, 9);
    client.stop().await;
}

#[tokio::test]
async fn what_is_not_a_media_group_is_an_error() {
    let (server, _dir, client, _) = setup("media-group-errors").await;
    let invalid = |r: Result<Vec<pyrorust::types::Message>, ClientError>| {
        matches!(r, Err(ClientError::InvalidArgument(_)))
    };
    // Not in a media group, and no message id.
    assert!(invalid(client.get_media_group(777, 18).await));
    assert!(invalid(client.get_media_group(777, 0).await));
    // Animations are not copied (pyrofork's ValueError).
    let copy = client
        .copy_media_group(PeerRef::Me, 777, 30, CopyMediaGroupOptions::default())
        .await;
    assert!(invalid(copy));
    // A group read already is not read again.
    let group = client.get_media_group(777, 22).await.unwrap();
    let before = server.requests().len();
    let o = CopyMediaGroupOptions {
        media_group: Some(group),
        ..CopyMediaGroupOptions::default()
    };
    let sent = client.copy_media_group(PeerRef::Me, 0, 0, o).await.unwrap();
    assert_eq!(sent.len(), 2);
    let after: Vec<u32> = server.requests()[before..]
        .iter()
        .map(ReceivedRequest::constructor_id)
        .filter(|id| COMPARED.contains(id))
        .collect();
    assert_eq!(after, [functions::messages::SendMultiMedia::CONSTRUCTOR_ID]);
    client.stop().await;
}
