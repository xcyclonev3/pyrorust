//! Posting, editing and reposting stories, compared byte for byte with every
//! request pyrofork makes and field by field with the story it reads from
//! the answer (tests/vectors/gen_story_post_vectors.py). The fake server
//! gives pyrofork's answers, in order. Uploads are checked field by field.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod story_json;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::methods::media::InputFile;
use pyrorust::types::{
    InputMediaArea, InputMediaAreaChannelPost, MediaAreaCoordinates, MessageEntity,
    MessageEntityType, StoriesPrivacyRules, StoryItem,
};
use pyrorust::{ClientError, EditStoryOptions, ForwardStoryOptions, PeerRef, SendStoryOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{responder, WorkDir};
use story_json::{client, floats, is_get_me, normalise, story};

const CHANNEL: i64 = -1_000_000_000_400;
const SEND: u32 = functions::stories::SendStory::CONSTRUCTOR_ID;
const EDIT: u32 = functions::stories::EditStory::CONSTRUCTOR_ID;

const REQUESTS: [u32; 5] = [
    SEND,
    EDIT,
    functions::users::GetUsers::CONSTRUCTOR_ID,
    functions::channels::GetChannels::CONSTRUCTOR_ID,
    functions::channels::GetFullChannel::CONSTRUCTOR_ID,
];

/// Swaps the constructor at `at` from `from` to `to`.
fn swap(body: &mut [u8], at: usize, from: u32, to: u32) {
    if body.get(at..at + 4) == Some(&from.to_le_bytes()[..]) {
        body[at..at + 4].copy_from_slice(&to.to_le_bytes());
    }
}

/// Offsets of a constructor in a body.
fn find(body: &[u8], id: u32) -> Vec<usize> {
    let id = id.to_le_bytes();
    (0..body.len().saturating_sub(3))
        .filter(|&i| body[i..i + 4] == id)
        .collect()
}

/// pyrofork sends InputPeers where the schema wants the users of privacy
/// rules and the channels of areas (D47); a story's random id is 0.
fn normalise_post(body: &[u8]) -> Vec<u8> {
    let mut body = normalise(body);
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id != SEND && id != EDIT {
        return body;
    }
    for rule in [
        types::InputPrivacyValueAllowUsers::CONSTRUCTOR_ID,
        types::InputPrivacyValueDisallowUsers::CONSTRUCTOR_ID,
    ] {
        for at in find(&body, rule) {
            let count = u32::from_le_bytes(body[at + 8..at + 12].try_into().unwrap()) as usize;
            for i in 0..count {
                swap(
                    &mut body,
                    at + 12 + 20 * i,
                    types::InputPeerUser::CONSTRUCTOR_ID,
                    types::InputUser::CONSTRUCTOR_ID,
                );
            }
        }
    }
    // The area's coordinates (no radius): constructor, flags, 5 doubles.
    for at in find(&body, types::InputMediaAreaChannelPost::CONSTRUCTOR_ID) {
        swap(
            &mut body,
            at + 52,
            types::InputPeerChannel::CONSTRUCTOR_ID,
            types::InputChannel::CONSTRUCTOR_ID,
        );
    }
    if id == SEND {
        let mut send = functions::stories::SendStory::from_bytes(&body).unwrap();
        send.random_id = 0;
        return send.to_bytes();
    }
    body
}

fn area(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    rotation: f64,
    chat: i64,
    id: i32,
) -> InputMediaArea {
    InputMediaArea::ChannelPost(InputMediaAreaChannelPost {
        coordinates: MediaAreaCoordinates {
            x,
            y,
            width,
            height,
            rotation,
        },
        chat: PeerRef::Id(chat),
        message_id: id,
    })
}

fn users(ids: &[i64]) -> Vec<PeerRef> {
    ids.iter().map(|&id| PeerRef::Id(id)).collect()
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
            Some(answer) => Reply::Result(hex::decode(answer).unwrap()),
            // A request pyrofork doesn't make fails instead of waiting.
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("story-posts-golden");
    let client = client(&server, &dir).await;
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_story_posts.json")).unwrap();
    let id = |kind: &str| InputFile::FileId(vectors["file_ids"][kind].as_str().unwrap().into());
    let url = |u: &str| InputFile::Url(u.into());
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
        let photo = SendStoryOptions {
            photo: Some(id("photo")),
            ..SendStoryOptions::default()
        };
        let result: Result<StoryItem, ClientError> = match name {
            "photo file id" => client.send_story(None, photo).await,
            "photo url" => {
                let options = SendStoryOptions {
                    photo: Some(url("https://example.com/p.jpg")),
                    caption: Some("Hi".into()),
                    ..SendStoryOptions::default()
                };
                client.send_story(Some(PeerRef::Id(8)), options).await
            }
            "video url" => {
                let options = SendStoryOptions {
                    video: Some(url("https://example.com/v.mp4")),
                    ..SendStoryOptions::default()
                };
                client.send_story(Some(PeerRef::Id(CHANNEL)), options).await
            }
            "everything" => {
                let options = SendStoryOptions {
                    privacy: Some(StoriesPrivacyRules::CloseFriends),
                    allowed_users: users(&[8, 9]),
                    denied_users: users(&[10]),
                    pinned: true,
                    protect_content: true,
                    caption: Some("**Hi** there".into()),
                    period: Some(86400),
                    media_areas: Some(vec![
                        area(10.5, 20.25, 30.0, 40.0, 5.0, CHANNEL, 7),
                        area(0.0, 0.0, 0.0, 0.0, 0.0, -1_000_000_000_500, 8),
                    ]),
                    music: Some(vectors["file_ids"]["audio"].as_str().unwrap().into()),
                    ..photo
                };
                client.send_story(Some(PeerRef::Id(CHANNEL)), options).await
            }
            "entities" => {
                let options = SendStoryOptions {
                    caption: Some("Hi there".into()),
                    privacy: Some(StoriesPrivacyRules::Contacts),
                    caption_entities: Some(vec![MessageEntity::new(
                        MessageEntityType::Italic,
                        0,
                        2,
                    )]),
                    ..photo
                };
                client.send_story(None, options).await
            }
            "privacy" => {
                let options = SendStoryOptions {
                    privacy: Some(StoriesPrivacyRules::NoContacts),
                    denied_users: users(&[9]),
                    ..photo
                };
                client.send_story(None, options).await
            }
            "private" => {
                let options = SendStoryOptions {
                    privacy: Some(StoriesPrivacyRules::Private),
                    ..photo
                };
                client.send_story(None, options).await
            }
            "forward" => {
                client
                    .forward_story(CHANNEL, 5, None, ForwardStoryOptions::default())
                    .await
            }
            "forward with caption" => {
                let options = ForwardStoryOptions {
                    privacy: Some(StoriesPrivacyRules::Contacts),
                    caption: Some("Mine".into()),
                    pinned: true,
                    protect_content: true,
                    period: Some(3600),
                    ..ForwardStoryOptions::default()
                };
                client
                    .forward_story(8, 6, Some(PeerRef::Id(9)), options)
                    .await
            }
            "forward over media" => {
                let options = SendStoryOptions {
                    forward_from_chat: Some(PeerRef::Id(8)),
                    forward_from_story_id: Some(2),
                    ..photo
                };
                client.send_story(None, options).await
            }
            "photo and video" => {
                let options = SendStoryOptions {
                    video: Some(id("video")),
                    ..photo
                };
                client.send_story(None, options).await
            }
            "entities without caption" => {
                let options = SendStoryOptions {
                    caption_entities: Some(vec![MessageEntity::new(MessageEntityType::Bold, 0, 1)]),
                    ..photo
                };
                client.send_story(None, options).await
            }
            "music not audio" => {
                let options = SendStoryOptions {
                    music: Some(vectors["file_ids"]["video"].as_str().unwrap().into()),
                    ..photo
                };
                client.send_story(None, options).await
            }
            "nothing" => {
                client
                    .send_story(Some(PeerRef::Id(8)), SendStoryOptions::default())
                    .await
            }
            "forward without story" => {
                let options = SendStoryOptions {
                    forward_from_chat: Some(PeerRef::Id(9)),
                    ..SendStoryOptions::default()
                };
                client.send_story(Some(PeerRef::Id(8)), options).await
            }
            "video file id" => {
                let options = SendStoryOptions {
                    video: Some(id("video")),
                    file_name: Some("v.mp4".into()),
                    ..SendStoryOptions::default()
                };
                client.send_story(None, options).await
            }
            "edit caption" => {
                let options = EditStoryOptions {
                    caption: Some("New **caption**".into()),
                    ..EditStoryOptions::default()
                };
                client.edit_story(5, None, options).await
            }
            "edit empty caption" => {
                let options = EditStoryOptions {
                    caption: Some(String::new()),
                    ..EditStoryOptions::default()
                };
                client.edit_story(5, Some(PeerRef::Id(8)), options).await
            }
            "edit privacy" => {
                let options = EditStoryOptions {
                    privacy: Some(StoriesPrivacyRules::Contacts),
                    allowed_users: users(&[8]),
                    denied_users: users(&[9]),
                    ..EditStoryOptions::default()
                };
                client.edit_story(5, None, options).await
            }
            "edit animation" => {
                let options = EditStoryOptions {
                    animation: Some(id("animation")),
                    photo: Some(id("photo")),
                    ..EditStoryOptions::default()
                };
                client.edit_story(5, None, options).await
            }
            "edit animation url" => {
                let options = EditStoryOptions {
                    animation: Some(url("https://example.com/a.mp4")),
                    ..EditStoryOptions::default()
                };
                client.edit_story(5, None, options).await
            }
            "edit photo url" => {
                let options = EditStoryOptions {
                    photo: Some(url("https://example.com/p.jpg")),
                    video: Some(id("video")),
                    ..EditStoryOptions::default()
                };
                client.edit_story(5, None, options).await
            }
            "edit video" => {
                let options = EditStoryOptions {
                    video: Some(id("video")),
                    music: Some(vectors["file_ids"]["audio"].as_str().unwrap().into()),
                    media_areas: Some(vec![area(1.0, 0.0, 0.0, 0.0, 0.0, -1_000_000_000_500, 2)]),
                    ..EditStoryOptions::default()
                };
                client
                    .edit_story(5, Some(PeerRef::Id(CHANNEL)), options)
                    .await
            }
            "edit video url" => {
                let options = EditStoryOptions {
                    video: Some(url("https://example.com/v.mp4")),
                    media_areas: Some(Vec::new()),
                    ..EditStoryOptions::default()
                };
                client.edit_story(5, None, options).await
            }
            "edit nothing" => {
                client
                    .edit_story(5, None, EditStoryOptions::default())
                    .await
            }
            other => panic!("unknown case {other}"),
        };
        let got = match result {
            Ok(s) => json!({"story": story(&s)}),
            Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
            Err(e) => panic!("{name}: {e:?}"),
        };
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(floats(got), floats(want), "{name}");
        let requests: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()) && !is_get_me(r))
            .map(|r| hex::encode(normalise_post(&r.body)))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(normalise_post(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}

/// Files are uploaded as pyrofork's: photos as they are, videos with no
/// size and streamable (animations marked so), their MIME type from their
/// name (a video in memory may be named apart), else video/mp4.
#[tokio::test]
async fn uploads_match_pyrofork() {
    use pyrorust_tl::enums;

    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_story_posts.json")).unwrap();
    let answers = vectors["cases"][0]["answers"].clone();
    let answer = move |i: usize| hex::decode(answers[i].as_str().unwrap()).unwrap();
    let serve = responder(move |r: &ReceivedRequest| match r.constructor_id() {
        SEND | EDIT => Some(vec![Reply::Result(answer(0))]),
        functions::users::GetUsers::CONSTRUCTOR_ID if !is_get_me(r) => {
            Some(vec![Reply::Result(answer(1))])
        }
        functions::upload::SaveFilePart::CONSTRUCTOR_ID => {
            Some(vec![Reply::Result(true.to_bytes())])
        }
        _ => None,
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("story-uploads");
    let client = client(&server, &dir).await;
    let photo = dir.0.join("p.jpg");
    std::fs::write(&photo, b"photo").unwrap();
    let webm = dir.0.join("v.webm");
    std::fs::write(&webm, b"video").unwrap();
    let bytes = |name: &str| InputFile::Bytes {
        data: b"data".to_vec(),
        name: name.into(),
    };
    let send = [
        SendStoryOptions {
            photo: Some(InputFile::Path(photo)),
            ..SendStoryOptions::default()
        },
        SendStoryOptions {
            video: Some(bytes("clip.bin")),
            file_name: Some("clip.mkv".into()),
            ..SendStoryOptions::default()
        },
        SendStoryOptions {
            video: Some(InputFile::Path(webm)),
            file_name: Some("x.mkv".into()),
            ..SendStoryOptions::default()
        },
    ];
    for options in send {
        client.send_story(None, options).await.unwrap();
    }
    let edit = [
        EditStoryOptions {
            animation: Some(bytes("a.gif")),
            ..EditStoryOptions::default()
        },
        EditStoryOptions {
            video: Some(bytes("noext")),
            ..EditStoryOptions::default()
        },
        // Users without a privacy are the only rules (pyrofork fails, D135).
        EditStoryOptions {
            allowed_users: users(&[8]),
            denied_users: users(&[9]),
            ..EditStoryOptions::default()
        },
        EditStoryOptions {
            denied_users: users(&[9]),
            ..EditStoryOptions::default()
        },
    ];
    for options in edit {
        client.edit_story(5, None, options).await.unwrap();
    }
    let media: Vec<enums::InputMedia> = server
        .requests()
        .iter()
        .filter_map(|r| match r.constructor_id() {
            SEND => Some(
                functions::stories::SendStory::from_bytes(&r.body)
                    .unwrap()
                    .media,
            ),
            EDIT => {
                functions::stories::EditStory::from_bytes(&r.body)
                    .unwrap()
                    .media
            }
            _ => None,
        })
        .collect();
    let name = |f: &enums::InputFile| match f {
        enums::InputFile::InputFile(f) => f.name.clone(),
        other => panic!("{other:?}"),
    };
    let video = |animated: bool| {
        let mut attributes = vec![enums::DocumentAttribute::from(
            types::DocumentAttributeVideo {
                round_message: false,
                supports_streaming: true,
                nosound: false,
                duration: 0.0,
                w: 0,
                h: 0,
                preload_prefix_size: None,
                video_start_ts: None,
                video_codec: None,
            },
        )];
        if animated {
            attributes.push(enums::DocumentAttribute::DocumentAttributeAnimated);
        }
        attributes
    };
    let described: Vec<(String, Option<String>, Vec<enums::DocumentAttribute>)> = media
        .iter()
        .map(|m| match m {
            enums::InputMedia::InputMediaUploadedPhoto(p) => {
                assert!(!p.spoiler && p.ttl_seconds.is_none());
                (name(&p.file), None, Vec::new())
            }
            enums::InputMedia::InputMediaUploadedDocument(d) => {
                assert!(!d.spoiler && !d.force_file && d.thumb.is_none());
                (
                    name(&d.file),
                    Some(d.mime_type.clone()),
                    d.attributes.clone(),
                )
            }
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        described,
        [
            ("p.jpg".into(), None, Vec::new()),
            (
                "clip.bin".into(),
                Some("video/x-matroska".into()),
                video(false)
            ),
            ("v.webm".into(), Some("video/webm".into()), video(false)),
            ("a.gif".into(), Some("image/gif".into()), video(true)),
            ("noext".into(), Some("video/mp4".into()), video(false)),
        ]
    );
    let edits: Vec<functions::stories::EditStory> = server
        .requests()
        .iter()
        .filter(|r| r.constructor_id() == EDIT)
        .map(|r| functions::stories::EditStory::from_bytes(&r.body).unwrap())
        .collect();
    let (last, denied) = (&edits[edits.len() - 2], &edits[edits.len() - 1]);
    let user = |user_id: i64| -> enums::InputUser {
        types::InputUser {
            user_id,
            access_hash: 7 * user_id,
        }
        .into()
    };
    assert_eq!(
        last.privacy_rules,
        Some(vec![
            types::InputPrivacyValueAllowUsers {
                users: vec![user(8)]
            }
            .into(),
            types::InputPrivacyValueDisallowUsers {
                users: vec![user(9)]
            }
            .into(),
        ])
    );
    assert_eq!(
        denied.privacy_rules,
        Some(vec![types::InputPrivacyValueDisallowUsers {
            users: vec![user(9)]
        }
        .into()])
    );
}

/// An answer without the story is an error (pyrofork reads the first update
/// as one).
#[tokio::test]
async fn answers_without_a_story_fail() {
    use pyrorust_tl::enums;

    let serve = responder(move |r: &ReceivedRequest| {
        (r.constructor_id() == SEND).then(|| {
            let updates: enums::Updates = types::Updates {
                updates: Vec::new(),
                users: Vec::new(),
                chats: Vec::new(),
                date: 0,
                seq: 0,
            }
            .into();
            vec![Reply::Result(updates.to_bytes())]
        })
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("story-no-answer");
    let client = client(&server, &dir).await;
    let options = SendStoryOptions {
        photo: Some(InputFile::Url("https://example.com/p.jpg".into())),
        ..SendStoryOptions::default()
    };
    assert!(matches!(
        client.send_story(None, options).await,
        Err(ClientError::UnexpectedAnswer(_))
    ));
}

/// The story of an updateShort answer is read too.
#[tokio::test]
async fn short_answers_are_read() {
    use pyrorust_tl::enums;

    let serve = responder(move |r: &ReceivedRequest| match r.constructor_id() {
        SEND => {
            let updates: enums::Updates = types::UpdateShort {
                update: types::UpdateStory {
                    peer: types::PeerUser { user_id: 8 }.into(),
                    story: types::StoryItemDeleted { id: 3 }.into(),
                }
                .into(),
                date: 0,
            }
            .into();
            Some(vec![Reply::Result(updates.to_bytes())])
        }
        functions::users::GetUsers::CONSTRUCTOR_ID if !is_get_me(r) => Some(vec![Reply::Result(
            vec![common::raw_user(8, "Bob", None, false)].to_bytes(),
        )]),
        _ => None,
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("story-short-answer");
    let client = client(&server, &dir).await;
    let options = SendStoryOptions {
        photo: Some(InputFile::Url("https://example.com/p.jpg".into())),
        ..SendStoryOptions::default()
    };
    match client.send_story(None, options).await.unwrap() {
        StoryItem::Deleted(d) => assert_eq!((d.id, d.from_user.map(|u| u.id)), (3, Some(8))),
        other => panic!("{other:?}"),
    }
}
