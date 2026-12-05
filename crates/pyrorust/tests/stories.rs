//! Stories, compared byte for byte with every request pyrofork makes to get,
//! read and delete them, and field by field with the stories it reads
//! (tests/vectors/gen_story_vectors.py). The fake server gives pyrofork's
//! answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod story_json;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use pyrorust::dispatcher::RawUpdate;
use pyrorust::types::StoryItem;
use pyrorust::{Client, ClientError, PeerRef};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{raw_user, responder, WorkDir};
use story_json::{client, floats, is_get_me, normalise, story};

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

fn stories(r: Result<Vec<StoryItem>, ClientError>) -> Value {
    json!({"stories": r.unwrap().iter().map(story).collect::<Vec<_>>()})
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
