//! set_chat_photo, get_guard_bot_web_app_url,
//! process_chat_protected_content_disable_request and
//! get_chat_share_theme_backdrops, compared byte for byte with every request
//! pyrofork makes and with what it gives
//! (tests/vectors/gen_chat_misc_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::methods::chat_extras::SetChatPhotoOptions;
use pyrorust::methods::media::InputFile;
use pyrorust::ClientError;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, input_channel, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_001_234_567_890;
const GROUP: i64 = -45;

/// The requests of these methods, answered from the vectors.
const REQUESTS: [u32; 5] = [
    functions::messages::EditChatPhoto::CONSTRUCTOR_ID,
    functions::channels::EditPhoto::CONSTRUCTOR_ID,
    functions::messages::RequestChatJoinWebView::CONSTRUCTOR_ID,
    functions::messages::ToggleNoForwards::CONSTRUCTOR_ID,
    functions::messages::GetShareThemeBackdrops::CONSTRUCTOR_ID,
];

/// The fixed files pyrofork's generator answers save_file with.
fn fixed_file(id: i64) -> enums::InputFile {
    types::InputFile {
        id,
        parts: 1,
        name: "f".into(),
        md5_checksum: String::new(),
    }
    .into()
}

/// Uploads replaced by the generator's fixed files: 1 for photos, 2 for
/// videos.
fn fixed(photo: &mut enums::InputChatPhoto) {
    if let enums::InputChatPhoto::InputChatUploadedPhoto(p) = photo {
        if p.file.is_some() {
            p.file = Some(fixed_file(1));
        }
        if p.video.is_some() {
            p.video = Some(fixed_file(2));
        }
    }
}

fn normalise(body: &[u8]) -> Vec<u8> {
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id == functions::messages::EditChatPhoto::CONSTRUCTOR_ID {
        let mut q = functions::messages::EditChatPhoto::from_bytes(body).unwrap();
        fixed(&mut q.photo);
        return q.to_bytes();
    }
    if id == functions::channels::EditPhoto::CONSTRUCTOR_ID {
        let mut q = functions::channels::EditPhoto::from_bytes(body).unwrap();
        fixed(&mut q.photo);
        return q.to_bytes();
    }
    body.to_vec()
}

fn channel(id: i64, access_hash: i64) -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = id;
    c.access_hash = Some(access_hash);
    c.megagroup = true;
    c.title = "Group".into();
    enums::Chat::Channel(c)
}

/// `NewChatPhoto` as pyrofork names it: `NEW_CHAT_PHOTO`.
fn upper_snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

fn error(e: ClientError) -> Value {
    match e {
        ClientError::InvalidArgument(_) => json!({"error": "ValueError"}),
        other => panic!("unexpected error {other:?}"),
    }
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if id == functions::upload::SaveFilePart::CONSTRUCTOR_ID {
            return Some(vec![Reply::Result(true.to_bytes())]);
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
    let dir = WorkDir::new("chat-misc-golden");
    for name in ["photo.jpg", "clip.mp4"] {
        std::fs::write(dir.0.join(name), b"x").unwrap();
    }
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[raw_user(7, "A", None, false)],
            &[channel(1_234_567_890, 99)],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_chat_misc.json")).unwrap();
    let file_id = |kind: &str| InputFile::FileId(vectors["files"][kind].as_str().unwrap().into());
    let f = |name: &str| Some(InputFile::Path(dir.0.join(name)));
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 19);
    for case in cases {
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
        let photo = |chat: i64, options: SetChatPhotoOptions| {
            let client = client.clone();
            async move {
                match client.set_chat_photo(chat, options).await {
                    Ok(Some(m)) => json!({"message": [
                        m.id,
                        m.chat.as_ref().map(|c| c.id),
                        m.service.map(|s| upper_snake(&format!("{s:?}"))),
                    ]}),
                    Ok(None) => json!({"value": true}),
                    Err(e) => error(e),
                }
            }
        };
        let url = |r: Result<String, ClientError>| json!({"url": r.unwrap()});
        let got = match name {
            "photo" => {
                photo(
                    SUPERGROUP,
                    SetChatPhotoOptions {
                        photo: f("photo.jpg"),
                        ..SetChatPhotoOptions::default()
                    },
                )
                .await
            }
            "photo in a group" => {
                photo(
                    GROUP,
                    SetChatPhotoOptions {
                        photo: f("photo.jpg"),
                        video_start_ts: Some(1.5),
                        ..SetChatPhotoOptions::default()
                    },
                )
                .await
            }
            "photo id" => {
                photo(
                    SUPERGROUP,
                    SetChatPhotoOptions {
                        photo: Some(file_id("photo")),
                        ..SetChatPhotoOptions::default()
                    },
                )
                .await
            }
            "video id as photo" => {
                photo(
                    SUPERGROUP,
                    SetChatPhotoOptions {
                        photo: Some(file_id("video")),
                        ..SetChatPhotoOptions::default()
                    },
                )
                .await
            }
            "photo and video" => {
                photo(
                    SUPERGROUP,
                    SetChatPhotoOptions {
                        photo: f("photo.jpg"),
                        video: f("clip.mp4"),
                        ..SetChatPhotoOptions::default()
                    },
                )
                .await
            }
            "video" => {
                photo(
                    SUPERGROUP,
                    SetChatPhotoOptions {
                        video: f("clip.mp4"),
                        video_start_ts: Some(2.25),
                        ..SetChatPhotoOptions::default()
                    },
                )
                .await
            }
            "video id" => {
                photo(
                    SUPERGROUP,
                    SetChatPhotoOptions {
                        video: Some(file_id("video")),
                        ..SetChatPhotoOptions::default()
                    },
                )
                .await
            }
            "emoji" => {
                photo(
                    SUPERGROUP,
                    SetChatPhotoOptions {
                        emoji: Some(5_368_324_170_671_202_286),
                        ..SetChatPhotoOptions::default()
                    },
                )
                .await
            }
            "emoji background" => {
                photo(
                    GROUP,
                    SetChatPhotoOptions {
                        emoji: Some(7),
                        emoji_background: Some(vec![0x12_3456]),
                        ..SetChatPhotoOptions::default()
                    },
                )
                .await
            }
            "emoji gradient" => {
                photo(
                    SUPERGROUP,
                    SetChatPhotoOptions {
                        emoji: Some(7),
                        emoji_background: Some(vec![1, 2, 3, 4]),
                        ..SetChatPhotoOptions::default()
                    },
                )
                .await
            }
            "nothing" => photo(SUPERGROUP, SetChatPhotoOptions::default()).await,
            "user" => {
                photo(
                    7,
                    SetChatPhotoOptions {
                        emoji: Some(7),
                        ..SetChatPhotoOptions::default()
                    },
                )
                .await
            }
            "guard url" => url(client.get_guard_bot_web_app_url(12, None, None).await),
            "guard url theme" => url(client
                .get_guard_bot_web_app_url(
                    -5,
                    Some("android"),
                    Some(&[
                        ("text_color", "#000000"),
                        ("bg_color", "#ffffff"),
                        ("é😀\n\"\\\t\u{1}", "\u{2028}"),
                    ]),
                )
                .await),
            "guard url empty theme" => {
                url(client.get_guard_bot_web_app_url(1, None, Some(&[])).await)
            }
            "approve" => json!({"value": client
                .process_chat_protected_content_disable_request(SUPERGROUP, 77, true)
                .await
                .unwrap()}),
            "decline" => json!({"value": client
                .process_chat_protected_content_disable_request(GROUP, 78, false)
                .await
                .unwrap()}),
            "backdrops" | "backdrops not modified" => json!({"backdrops": client
                .get_chat_share_theme_backdrops()
                .await
                .unwrap()
                .iter()
                .map(|b| json!([b.id, b.name, b.center_color, b.edge_color, b.pattern_color, b.text_color]))
                .collect::<Vec<_>>()}),
            other => panic!("unknown case {other}"),
        };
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
            // pyrofork's inputPeerChannel in the InputChannel (D57).
            .map(|r| {
                hex::encode(normalise(&input_channel(
                    &hex::decode(r.as_str().unwrap()).unwrap(),
                )))
            })
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}
