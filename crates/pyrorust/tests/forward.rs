//! Forwarding messages against the fake server: pyrofork's forward_messages
//! requests compared byte for byte (tests/vectors/gen_forward_vectors.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use pyrorust::{Client, ForwardOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_storage::{PeerKind, PeerRecord};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

use common::{peer_user, raw_message, responder, sent, started, updates, WorkDir, BOT_ID};

fn serve() -> pyrorust_session::testing::Responder {
    responder(|r: &ReceivedRequest| match r.constructor_id() {
        functions::messages::ForwardMessages::CONSTRUCTOR_ID => {
            let q = functions::messages::ForwardMessages::from_bytes(&r.body).unwrap();
            let list =
                q.id.iter()
                    .enumerate()
                    .map(|(i, _)| {
                        let message = raw_message(200 + i as i32, peer_user(777), "", true);
                        if q.schedule_date.is_some() {
                            types::UpdateNewScheduledMessage { message }.into()
                        } else {
                            types::UpdateNewMessage {
                                message,
                                pts: 2 + i as i32,
                                pts_count: 1,
                            }
                            .into()
                        }
                    })
                    .collect();
            Some(vec![Reply::Result(updates(list, vec![]).to_bytes())])
        }
        _ => None,
    })
}

async fn setup(name: &str) -> (Client, FakeServer, WorkDir) {
    let server = FakeServer::start(TransportKind::Abridged, serve())
        .await
        .unwrap();
    let dir = WorkDir::new(name);
    let client = started(&server, &dir).await;
    client
        .with_storage(|s| {
            s.update_peers(&[PeerRecord {
                id: 777,
                access_hash: 5439,
                kind: PeerKind::User,
                username: None,
                phone_number: None,
            }])
        })
        .unwrap()
        .unwrap();
    (client, server, dir)
}

fn self_peer(peer: &mut enums::InputPeer) {
    if matches!(peer, enums::InputPeer::InputPeerUser(u) if u.user_id == BOT_ID) {
        *peer = enums::InputPeer::InputPeerSelf;
    }
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let (client, server, _dir) = setup("forward-golden").await;
    let v: serde_json::Value =
        serde_json::from_str(include_str!("vectors/pyrofork_forward.json")).unwrap();
    for case in v["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let messages = match name {
            "forward_one" => client
                .forward_messages(777, "me", vec![5], ForwardOptions::default())
                .await
                .unwrap(),
            "forward_many" => {
                let options = ForwardOptions {
                    message_thread_id: Some(7),
                    disable_notification: true,
                    schedule_date: Some(1_700_000_000),
                    protect_content: true,
                    allow_paid_broadcast: true,
                    drop_author: true,
                    remove_caption: true,
                    new_video_start_timestamp: Some(4),
                    from_ephemeral: true,
                };
                let messages = client
                    .forward_messages("me", 777, vec![1, 2, 3], options)
                    .await
                    .unwrap();
                assert!(messages.iter().all(|m| m.scheduled), "{name}");
                messages
            }
            other => panic!("no Rust call for {other}"),
        };
        let mut got = sent::<functions::messages::ForwardMessages>(&server)
            .pop()
            .unwrap();
        let ids: Vec<i32> = (0..got.id.len() as i32).map(|i| 200 + i).collect();
        assert_eq!(
            messages.iter().map(|m| m.id).collect::<Vec<_>>(),
            ids,
            "{name}"
        );
        let mut unique = got.random_id.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), got.random_id.len(), "{name}: random ids");
        got.random_id = vec![0; got.random_id.len()];
        self_peer(&mut got.to_peer);
        self_peer(&mut got.from_peer);
        let want = hex::decode(case["request"].as_str().unwrap()).unwrap();
        let want = functions::messages::ForwardMessages::from_bytes(&want).unwrap();
        assert_eq!(
            got.to_bytes(),
            want.to_bytes(),
            "{name}:\n got  {got:?}\n want {want:?}"
        );
    }
    client.stop().await;
}

#[tokio::test]
async fn no_ids_is_an_error() {
    let (client, server, _dir) = setup("forward-no-ids").await;
    let error = client
        .forward_messages(777, "me", vec![], ForwardOptions::default())
        .await
        .unwrap_err();
    assert!(matches!(error, pyrorust::ClientError::InvalidArgument(_)));
    assert!(sent::<functions::messages::ForwardMessages>(&server).is_empty());
    client.stop().await;
}
