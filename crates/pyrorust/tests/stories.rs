//! Stories, compared byte for byte with every request pyrofork makes to get,
//! read and delete them, and field by field with the stories it reads
//! (tests/vectors/gen_story_vectors.py). The fake server gives pyrofork's
//! answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use pyrorust::dispatcher::RawUpdate;
use pyrorust::types::{Chat, ChatType, MediaArea, StoryItem, User};
use pyrorust::{Client, ClientError, PeerRef};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const CHANNEL: i64 = -1_000_000_000_400;

const REQUESTS: [u32; 10] = [
    functions::stories::GetStoriesByID::CONSTRUCTOR_ID,
    functions::stories::GetPeerStories::CONSTRUCTOR_ID,
    functions::stories::GetAllStories::CONSTRUCTOR_ID,
    functions::stories::GetStoriesArchive::CONSTRUCTOR_ID,
    functions::stories::GetAlbumStories::CONSTRUCTOR_ID,
    functions::stories::ExportStoryLink::CONSTRUCTOR_ID,
    functions::stories::DeleteStories::CONSTRUCTOR_ID,
    functions::users::GetUsers::CONSTRUCTOR_ID,
    functions::channels::GetChannels::CONSTRUCTOR_ID,
    functions::channels::GetFullChannel::CONSTRUCTOR_ID,
];

fn channel(id: i64, access_hash: i64) -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = id;
    c.access_hash = Some(access_hash);
    enums::Chat::Channel(c)
}

/// The client's own getUsers([inputUserSelf]) of start().
fn is_get_me(r: &ReceivedRequest) -> bool {
    r.constructor_id() == functions::users::GetUsers::CONSTRUCTOR_ID
        && r.body[12..16] == types::InputUserSelf::CONSTRUCTOR_ID.to_le_bytes()
}

/// pyrofork sends an InputPeer where the schema wants an InputUser or an
/// InputChannel (D47): the same fields.
fn normalise(body: &[u8]) -> Vec<u8> {
    let mut body = body.to_vec();
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    let at = match id {
        _ if id == functions::users::GetUsers::CONSTRUCTOR_ID => 12,
        _ if id == functions::channels::GetChannels::CONSTRUCTOR_ID => 12,
        _ if id == functions::channels::GetFullChannel::CONSTRUCTOR_ID => 4,
        _ => return body,
    };
    for (peer, input) in [
        (
            types::InputPeerUser::CONSTRUCTOR_ID,
            types::InputUser::CONSTRUCTOR_ID,
        ),
        (
            types::InputPeerChannel::CONSTRUCTOR_ID,
            types::InputChannel::CONSTRUCTOR_ID,
        ),
    ] {
        if body[at..at + 4] == peer.to_le_bytes() {
            body[at..at + 4].copy_from_slice(&input.to_le_bytes());
        }
    }
    body
}

/// Numbers as floats: Python's 2.0 and Rust's 2 are the same duration.
fn floats(v: Value) -> Value {
    match v {
        Value::Number(n) => json!(n.as_f64().unwrap()),
        Value::Array(a) => Value::Array(a.into_iter().map(floats).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, floats(v))).collect()),
        other => other,
    }
}

/// pyrofork's enum names: `TextLink` is `TEXT_LINK`.
fn upper(debug: String) -> String {
    let mut out = String::new();
    for (i, c) in debug.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

fn user(u: Option<&User>) -> Value {
    json!(u.map(|u| json!([u.id, u.first_name])))
}

fn chat(c: Option<&Chat>) -> Value {
    json!(c.map(|c| {
        let kind = match c.kind {
            ChatType::Private => "PRIVATE",
            ChatType::Bot => "BOT",
            ChatType::Group => "GROUP",
            ChatType::Supergroup => "SUPERGROUP",
            ChatType::Channel => "CHANNEL",
            _ => "OTHER",
        };
        json!([c.id, kind, c.title])
    }))
}

fn story(s: &StoryItem) -> Value {
    let s = match s {
        StoryItem::Deleted(d) => {
            return json!([
                "StoryDeleted",
                d.id,
                user(d.from_user.as_ref()),
                chat(d.sender_chat.as_ref())
            ])
        }
        StoryItem::Skipped(k) => {
            return json!([
                "StorySkipped",
                k.id,
                user(k.from_user.as_ref()),
                chat(k.sender_chat.as_ref()),
                k.date,
                k.expire_date,
                k.close_friends
            ])
        }
        StoryItem::Story(s) => s,
    };
    let photo = s.photo.as_ref().map(|p| {
        json!([
            "Photo",
            p.file_id,
            p.file_unique_id,
            p.width,
            p.height,
            null,
            null,
            p.ttl_seconds
        ])
    });
    let video = s.video.as_ref().map(|v| {
        json!([
            "Video",
            v.info.file_id,
            v.info.file_unique_id,
            v.width,
            v.height,
            v.duration,
            v.file_name,
            v.ttl_seconds
        ])
    });
    let animation = s.animation.as_ref().map(|a| {
        json!([
            "Animation",
            a.info.file_id,
            a.info.file_unique_id,
            a.width,
            a.height,
            a.duration,
            a.file_name,
            null
        ])
    });
    let forward = s.forward_from.as_ref().map(|f| {
        json!([
            user(f.user.as_ref()),
            f.sender_name,
            chat(f.chat.as_ref()),
            f.story_id,
            f.is_modified
        ])
    });
    let areas = s.media_areas.as_ref().map(|areas| {
        areas
            .iter()
            .map(|a| match a {
                Some(MediaArea::ChannelPost(p)) => {
                    let c = &p.coordinates;
                    json!([
                        [c.x, c.y, c.width, c.height, c.rotation],
                        chat(p.chat.as_ref()),
                        p.message_id
                    ])
                }
                Some(other) => panic!("{other:?}"),
                None => Value::Null,
            })
            .collect::<Vec<_>>()
    });
    let music = s.music.as_ref().map(|m| {
        json!([
            m.info.file_id,
            m.duration,
            m.performer,
            m.title,
            m.file_name
        ])
    });
    json!([
        "Story",
        s.id,
        user(s.from_user.as_ref()),
        chat(s.sender_chat.as_ref()),
        s.date,
        s.expire_date,
        s.media.map(|m| upper(format!("{m:?}"))),
        s.has_protected_content,
        photo,
        video,
        animation,
        s.edited,
        s.pinned,
        s.public,
        s.close_friends,
        s.contacts,
        s.selected_contacts,
        s.caption,
        s.caption_entities.as_ref().map(|e| e
            .iter()
            .map(|e| json!([upper(format!("{:?}", e.kind)), e.offset, e.length]))
            .collect::<Vec<_>>()),
        [json!(s.views.view_count), json!(s.views.recent_viewers)],
        s.privacy.map(|p| p.name()),
        forward,
        s.allowed_users,
        s.denied_users,
        areas,
        music
    ])
}

fn stories(r: Result<Vec<StoryItem>, ClientError>) -> Value {
    json!({"stories": r.unwrap().iter().map(story).collect::<Vec<_>>()})
}

async fn client(server: &FakeServer, dir: &WorkDir) -> Client {
    let client = started(server, dir).await;
    client
        .fetch_peers(
            &[
                raw_user(8, "Bob", Some("bob"), false),
                raw_user(9, "Cid", None, false),
            ],
            &[channel(400, 4), channel(500, 5), channel(600, 6)],
        )
        .unwrap();
    client
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if !REQUESTS.contains(&id) || is_get_me(r) {
            return None;
        }
        Some(vec![match answers.lock().unwrap().pop_front() {
            Some(answer) => match answer.strip_prefix("error:") {
                Some(error) => {
                    let (code, name) = error.split_once(':').unwrap();
                    Reply::Error(code.parse().unwrap(), name.into())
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
    let dir = WorkDir::new("stories-golden");
    let client = client(&server, &dir).await;
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_stories.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 21);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let got = match name {
            "user stories" => stories(client.get_stories(8, &[1, 2, 3]).await),
            "one story" | "no story" => stories(client.get_stories(8, &[1]).await),
            "channel stories" => stories(client.get_stories(CHANNEL, &[4, 2, 3]).await),
            "more stories" => stories(client.get_stories(9, &[6, 7, 8, 9]).await),
            "flags" => stories(client.get_stories(8, &[10, 11]).await),
            "my story" => stories(client.get_stories(PeerRef::Me, &[11]).await),
            "history" => stories(client.get_stories_history(None, 0, 0).await),
            "history of a chat" => {
                stories(client.get_stories_history(Some(PeerRef::Id(8)), 5, 3).await)
            }
            "peer stories" => stories(client.get_peer_stories(8).await),
            "all stories" => stories(client.get_all_stories().await),
            "album" => stories(client.get_story_album_stories(8, 2, -3, 1).await),
            "album to the end" => stories(client.get_story_album_stories(8, 2, 0, 0).await),
            "album empty" => stories(client.get_story_album_stories(CHANNEL, 3, 0, 4).await),
            "export link" => json!({"value": client.export_story_link(8, 5).await.unwrap().link}),
            "delete" => {
                json!({"value": client.delete_stories(&[1, 2], Some(PeerRef::Id(8))).await.unwrap()})
            }
            "delete one of mine" => {
                json!({"value": client.delete_stories(&[3], None).await.unwrap()})
            }
            "delete fails" => {
                json!({"value": client.delete_stories(&[4], Some(PeerRef::Id(CHANNEL))).await.unwrap()})
            }
            "update" | "update of a channel" | "update deleted" => {
                let raw = RawUpdate {
                    update: enums::Update::from_bytes(
                        &hex::decode(case["update"].as_str().unwrap()).unwrap(),
                    )
                    .unwrap(),
                    users: HashMap::new(),
                    chats: HashMap::new(),
                };
                match client.parse_update(&raw).await {
                    Some(pyrorust::dispatcher::Update::Story(s)) => {
                        json!({"stories": [story(&s)]})
                    }
                    other => panic!("{name}: {other:?}"),
                }
            }
            other => panic!("unknown case {other}"),
        };
        let mut want = case.clone();
        for key in ["case", "requests", "answers", "update"] {
            want.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(floats(got), floats(want), "{name}");
        let requests: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()) && !is_get_me(r))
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
}

/// Telegram's "nothing changed" is no story (pyrofork fails on it, D134).
#[tokio::test]
async fn unchanged_stories_are_none() {
    let serve = responder(move |r: &ReceivedRequest| {
        (r.constructor_id() == functions::stories::GetAllStories::CONSTRUCTOR_ID).then(|| {
            let answer: enums::stories::AllStories = types::stories::AllStoriesNotModified {
                state: "s".into(),
                stealth_mode: types::StoriesStealthMode {
                    active_until_date: None,
                    cooldown_until_date: None,
                }
                .into(),
            }
            .into();
            vec![Reply::Result(pyrorust_tl::Serializable::to_bytes(&answer))]
        })
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("stories-unchanged");
    let client = client(&server, &dir).await;
    assert_eq!(client.get_all_stories().await.unwrap(), Vec::new());
}

/// Each story reaches the story handlers, past their filter.
#[tokio::test]
async fn handlers_get_their_stories() {
    use pyrorust::dispatcher::Update;
    use pyrorust::filters::Filter;
    use pyrorust::types::{StoryDeleted, StorySkipped};
    use pyrorust::{ClientConfig, Dispatcher, Handler};

    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let mut d = Dispatcher::default();
    // Group 0: a filter that refuses; group 1: one that passes skipped
    // stories only.
    for (group, pass) in [(0, false), (1, true)] {
        let l = log.clone();
        d.add_handler(
            Handler::story(
                move |_, s| {
                    let l = l.clone();
                    async move {
                        l.lock().unwrap().push(format!("story {}", s.id()));
                        Ok(())
                    }
                },
                Some(Filter::new(move |s| {
                    pass && matches!(s, StoryItem::Skipped(_))
                })),
            ),
            group,
        );
    }
    let client = Client::new(ClientConfig::new("stories", 1, "x"));
    let raw = RawUpdate {
        update: types::UpdateStory {
            peer: types::PeerUser { user_id: 8 }.into(),
            story: types::StoryItemDeleted { id: 3 }.into(),
        }
        .into(),
        users: HashMap::new(),
        chats: HashMap::new(),
    };
    for story in [
        StoryItem::Deleted(StoryDeleted {
            id: 3,
            ..StoryDeleted::default()
        }),
        StoryItem::Skipped(StorySkipped {
            id: 2,
            ..StorySkipped::default()
        }),
    ] {
        d.dispatch(&client, &raw, Some(&Update::Story(Box::new(story))))
            .await;
    }
    assert_eq!(*log.lock().unwrap(), ["story 2"]);
    assert_eq!(
        format!("{:?}", Handler::story(|_, _| async { Ok(()) }, None)),
        "Handler::Story"
    );
}

/// Entities and areas Telegram sends empty are none, as pyrofork's.
#[tokio::test]
async fn empty_lists_are_none() {
    let serve = responder(move |r: &ReceivedRequest| {
        (r.constructor_id() == functions::users::GetUsers::CONSTRUCTOR_ID && !is_get_me(r)).then(
            || {
                vec![Reply::Result(pyrorust_tl::Serializable::to_bytes(&vec![
                    raw_user(8, "Bob", None, false),
                ]))]
            },
        )
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("stories-empty");
    let client = client(&server, &dir).await;
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_stories.json")).unwrap();
    let update = vectors["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["case"] == "update")
        .unwrap();
    let mut update =
        enums::Update::from_bytes(&hex::decode(update["update"].as_str().unwrap()).unwrap())
            .unwrap();
    let enums::Update::UpdateStory(u) = &mut update else {
        panic!("not a story update")
    };
    let enums::StoryItem::StoryItem(item) = &mut u.story else {
        panic!("not a story")
    };
    item.entities = Some(Vec::new());
    item.media_areas = Some(Vec::new());
    let raw = RawUpdate {
        update,
        users: HashMap::new(),
        chats: HashMap::new(),
    };
    let Some(pyrorust::dispatcher::Update::Story(story)) = client.parse_update(&raw).await else {
        panic!("no story")
    };
    let StoryItem::Story(story) = *story else {
        panic!("not a story")
    };
    assert_eq!(story.caption_entities, None);
    assert_eq!(story.media_areas, None);
    assert_eq!(story.from_user.map(|u| u.id), Some(8));
}
