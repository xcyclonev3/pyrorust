//! Chat folders (pyrofork get_folders, update_folder, delete_folder,
//! export_folder_link and the Folder methods), compared byte for byte with
//! every request pyrofork makes and with what it gives. The fake server gives pyrofork's
//! answers and errors, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{
    ExportedFolderLink, Folder, FolderColor, FolderUpdate, MessageEntity, MessageEntityType,
};
use pyrorust::{ClientError, PeerRef, UpdateFolderOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_000_000_000_400;
const NEWS: i64 = -1_000_000_000_401;

/// The requests of these methods, answered from the vectors.
const REQUESTS: [u32; 4] = [
    functions::messages::GetDialogFilters::CONSTRUCTOR_ID,
    functions::messages::GetPeerDialogs::CONSTRUCTOR_ID,
    functions::messages::UpdateDialogFilter::CONSTRUCTOR_ID,
    functions::chatlists::ExportChatlistInvite::CONSTRUCTOR_ID,
];

fn color(c: FolderColor) -> &'static str {
    match c {
        FolderColor::NoColor => "NO_COLOR",
        FolderColor::Red => "RED",
        FolderColor::Orange => "ORANGE",
        FolderColor::Violet => "VIOLET",
        FolderColor::Green => "GREEN",
        FolderColor::Cyan => "CYAN",
        FolderColor::Blue => "BLUE",
        FolderColor::Pink => "PINK",
        _ => unreachable!("a variant this test doesn't know"),
    }
}

fn entity(t: MessageEntityType) -> &'static str {
    match t {
        MessageEntityType::Bold => "BOLD",
        MessageEntityType::Italic => "ITALIC",
        other => panic!("{other:?}"),
    }
}

fn folder(f: &Folder) -> Value {
    let ids = |chats: &[pyrorust::types::Chat]| chats.iter().map(|c| c.id).collect::<Vec<_>>();
    json!([
        f.id,
        f.title,
        f.title_entities
            .iter()
            .map(|e| json!([entity(e.kind), e.offset, e.length]))
            .collect::<Vec<_>>(),
        ids(&f.included_chats),
        ids(&f.excluded_chats),
        ids(&f.pinned_chats),
        [
            f.contacts,
            f.non_contacts,
            f.groups,
            f.channels,
            f.bots,
            f.exclude_muted,
            f.exclude_read,
            f.exclude_archived
        ],
        f.emoji,
        color(f.color),
        f.has_my_invites
    ])
}

fn value(r: Result<bool, ClientError>) -> Value {
    json!({"value": r.unwrap()})
}

fn link(r: Result<Option<ExportedFolderLink>, ClientError>) -> Value {
    match r.unwrap() {
        Some(l) => json!({"link": [l.link, l.title]}),
        None => json!({"value": null}),
    }
}

fn channel(id: i64, access_hash: i64, title: &str, megagroup: bool) -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = id;
    c.access_hash = Some(access_hash);
    c.megagroup = megagroup;
    c.broadcast = !megagroup;
    c.title = title.into();
    enums::Chat::Channel(c)
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if !REQUESTS.contains(&id) {
            return None;
        }
        Some(vec![match answers.lock().unwrap().pop_front() {
            Some(answer) => match answer.strip_prefix("error:") {
                Some(error) => {
                    let (code, message) = error.split_once(':').unwrap();
                    Reply::Error(code.parse().unwrap(), message.to_string())
                }
                None => Reply::Result(hex::decode(answer).unwrap()),
            },
            // A request pyrofork doesn't make fails instead of waiting.
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("folders-golden");
    let client = started(&server, &dir).await;
    // resolve_peer's peers in the generator: users (access hash 7 * id) and
    // the two channels.
    client
        .fetch_peers(
            &[
                raw_user(7, "Alice", None, false),
                raw_user(8, "Bob", None, false),
                raw_user(9, "Carol", None, false),
            ],
            &[
                channel(400, 4, "Super", true),
                channel(401, 5, "News", false),
            ],
        )
        .unwrap();
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("vectors/pyrofork_folders.json")).unwrap();
    let work = || async { client.get_folder(2).await.unwrap().unwrap() };
    for case in &cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        if name.contains("export") && want["error"] == "NameError" {
            // pyrofork fails once the link is made (`types` isn't imported
            // in export_folder_link); pyrorust gives the link.
            want = json!({"link": ["https://t.me/addlist/abc", "Work"]});
        }
        let got = match name {
            "none" => {
                assert!(client.get_folders(None).await.unwrap().is_empty());
                json!({"value": null})
            }
            "all" => json!({"folders": client
                .get_folders(None)
                .await
                .unwrap()
                .iter()
                .map(folder)
                .collect::<Vec<_>>()}),
            "ids" | "halves" => {
                let ids: &[i32] = if name == "ids" { &[3] } else { &[2] };
                json!({"folders": client
                    .get_folders(Some(ids))
                    .await
                    .unwrap()
                    .iter()
                    .map(folder)
                    .collect::<Vec<_>>()})
            }
            "one" | "one missing" => {
                match client
                    .get_folder(if name == "one" { 2 } else { 7 })
                    .await
                    .unwrap()
                {
                    Some(f) => json!({"folder": folder(&f)}),
                    None => json!({"value": null}),
                }
            }
            "update" => value(
                client
                    .update_folder(
                        5,
                        "**Work** now",
                        UpdateFolderOptions {
                            included_chats: vec![PeerRef::Id(8), PeerRef::Id(SUPERGROUP)],
                            excluded_chats: vec![PeerRef::Id(9)],
                            pinned_chats: vec![PeerRef::Id(8)],
                            contacts: true,
                            bots: true,
                            exclude_read: true,
                            color: Some(FolderColor::Green),
                            emoji: Some("💼".into()),
                            ..UpdateFolderOptions::default()
                        },
                    )
                    .await,
            ),
            "update entities" => value(
                client
                    .update_folder(
                        5,
                        "Plain",
                        UpdateFolderOptions {
                            title_entities: Some(vec![MessageEntity::new(
                                MessageEntityType::Italic,
                                0,
                                5,
                            )]),
                            channels: true,
                            non_contacts: true,
                            groups: true,
                            exclude_muted: true,
                            exclude_archived: true,
                            ..UpdateFolderOptions::default()
                        },
                    )
                    .await,
            ),
            "update no color" => value(
                client
                    .update_folder(
                        6,
                        "Bare",
                        UpdateFolderOptions {
                            color: Some(FolderColor::NoColor),
                            ..UpdateFolderOptions::default()
                        },
                    )
                    .await,
            ),
            "delete" => value(client.delete_folder(5).await),
            "export" => link(client.export_folder_link(2).await),
            "export missing" => link(client.export_folder_link(7).await),
            "bound include" => value(work().await.include_chat(&client, NEWS).await),
            "bound exclude" => value(work().await.exclude_chat(&client, 7).await),
            "bound pin" => value(work().await.pin_chat(&client, 9).await),
            "bound remove" => value(work().await.remove_chat(&client, 8).await),
            "bound color" => value(work().await.update_color(&client, FolderColor::Pink).await),
            "bound title" => value(
                work()
                    .await
                    .update(
                        &client,
                        FolderUpdate {
                            title: Some("Job".into()),
                            bots: true,
                            ..FolderUpdate::default()
                        },
                    )
                    .await,
            ),
            "bound included only" => value(
                work()
                    .await
                    .update(
                        &client,
                        FolderUpdate {
                            included_chats: vec![PeerRef::Id(7)],
                            ..FolderUpdate::default()
                        },
                    )
                    .await,
            ),
            "bound delete" => value(work().await.delete(&client).await),
            "bound export" => link(work().await.export_link(&client).await),
            other => panic!("no Rust call for {other}"),
        };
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
            .map(|r| r.as_str().unwrap().to_string())
            .collect();
        assert_eq!(sent, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
    assert_eq!(cases.len(), 21);
    client.stop().await;
}
