//! get_chat_photos, get_chat_photos_count and set_profile_photo, compared
//! byte for byte with every request pyrofork makes and with what it gives
//! (tests/vectors/gen_chat_photo_vectors.py). The fake server gives
//! pyrofork's answers, in order. The client is a user, as the generator's.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use pyrorust::methods::files::UploadSource;
use pyrorust::{ChatPhotoMedia, SetProfilePhotoOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, input_channel, raw_user, responder, sent, started, WorkDir};

const CHANNEL: i64 = -1_000_000_000_400;
const ME_ID: i64 = 5_000_000_001;
const REQUESTS: [u32; 5] = [
    functions::photos::GetUserPhotos::CONSTRUCTOR_ID,
    functions::channels::GetFullChannel::CONSTRUCTOR_ID,
    functions::messages::Search::CONSTRUCTOR_ID,
    functions::messages::GetSearchCounters::CONSTRUCTOR_ID,
    functions::photos::UploadProfilePhoto::CONSTRUCTOR_ID,
];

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

/// pyrofork's inputPeerUser in the InputUser of photos.getUserPhotos (D47)
/// and its inputPeerChannel in channels.getFullChannel (D57).
fn normalise(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    let mut out = input_channel(body);
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id == functions::photos::GetUserPhotos::CONSTRUCTOR_ID && out[4..8] == INPUT_PEER_USER {
        out[4..8].copy_from_slice(&INPUT_USER);
    }
    out
}

fn item(p: &ChatPhotoMedia) -> Value {
    match p {
        ChatPhotoMedia::Photo(p) => json!([
            "PHOTO",
            p.file_id,
            p.file_unique_id,
            p.width,
            p.height,
            p.file_size,
            p.date,
        ]),
        ChatPhotoMedia::Animation(a) => {
            let name = a.file_name.as_deref().unwrap();
            json!([
                "ANIMATION",
                a.info.file_id,
                a.info.file_unique_id,
                a.width,
                a.height,
                a.info.file_size,
                a.info.date,
                &name[..=name.rfind('_').unwrap()],
                &name[name.len() - 4..],
                a.info.mime_type,
            ])
        }
    }
}

fn emoji(id: i64, background: Option<Vec<i32>>) -> SetProfilePhotoOptions {
    SetProfilePhotoOptions {
        emoji: Some(id),
        emoji_background: background,
        ..SetProfilePhotoOptions::default()
    }
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let answers = queue.clone();
    let armed = Arc::new(AtomicBool::new(false));
    let serving = armed.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if id == functions::users::GetUsers::CONSTRUCTOR_ID {
            // The user the generator's client is: channels are searched.
            return Some(vec![Reply::Result(
                vec![raw_user(ME_ID, "Me", None, false)].to_bytes(),
            )]);
        }
        if id == functions::upload::SaveFilePart::CONSTRUCTOR_ID {
            return Some(vec![Reply::Result(true.to_bytes())]);
        }
        if !REQUESTS.contains(&id) || !serving.load(Ordering::SeqCst) {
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
    let dir = WorkDir::new("chat-photos-golden");
    let client = started(&server, &dir).await;
    assert!(!client.me().unwrap().is_bot);
    client
        .fetch_peers(
            &[
                raw_user(8, "Bob", None, false),
                raw_user(9, "Cid", None, false),
            ],
            &[supergroup()],
        )
        .unwrap();
    armed.store(true, Ordering::SeqCst);
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_chat_photos.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 15);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let photos = |(chat, limit): (i64, usize)| {
            let client = &client;
            async move {
                let photos = client.get_chat_photos(chat, limit).await.unwrap();
                json!({"photos": photos.iter().map(item).collect::<Vec<_>>()})
            }
        };
        let got = match name {
            "user" => photos((8, 0)).await,
            "user limit" => photos((8, 2)).await,
            "user pages" => photos((9, 150)).await,
            "channel" | "channel current first" => photos((CHANNEL, 5)).await,
            "channel no limit" => photos((CHANNEL, 0)).await,
            "channel current only" | "channel none" => photos((CHANNEL, 3)).await,
            "count channel" => {
                json!({"count": client.get_chat_photos_count(CHANNEL).await.unwrap()})
            }
            "count user slice" | "count user" => {
                json!({"count": client.get_chat_photos_count(8).await.unwrap()})
            }
            "emoji" => json!({"value": client.set_profile_photo(emoji(55, None)).await.unwrap()}),
            "emoji background" => json!({"value": client
                .set_profile_photo(emoji(55, Some(vec![0x11_2233])))
                .await
                .unwrap()}),
            "emoji backgrounds" => json!({"value": client
                .set_profile_photo(emoji(56, Some(vec![1, 2, 3])))
                .await
                .unwrap()}),
            "nothing" => json!({"value": client.set_profile_photo(emoji(0, None)).await.unwrap()}),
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

    // An uploaded photo and video go in the request as their files.
    *queue.lock().unwrap() =
        VecDeque::from([cases[11]["answers"][0].as_str().unwrap().to_string()]);
    let file = |name: &str, data: &[u8]| UploadSource::Bytes {
        data: data.to_vec(),
        name: name.into(),
    };
    assert!(client
        .set_profile_photo(SetProfilePhotoOptions {
            photo: Some(file("p.jpg", b"photo")),
            video: Some(file("v.mp4", b"video")),
            ..SetProfilePhotoOptions::default()
        })
        .await
        .unwrap());
    let parts = sent::<functions::upload::SaveFilePart>(&server);
    assert_eq!(parts.len(), 2);
    let upload = sent::<functions::photos::UploadProfilePhoto>(&server)
        .pop()
        .unwrap();
    let ids: Vec<(i64, String)> = [upload.file.unwrap(), upload.video.unwrap()]
        .into_iter()
        .map(|f| match f {
            enums::InputFile::InputFile(f) => (f.id, f.name),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        ids,
        [
            (parts[0].file_id, "p.jpg".to_string()),
            (parts[1].file_id, "v.mp4".to_string())
        ]
    );
    assert_eq!(parts[0].bytes, b"photo");
    assert!(upload.video_emoji_markup.is_none());
}
