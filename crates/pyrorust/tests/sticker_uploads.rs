//! The sticker methods that upload files (upload_sticker_file,
//! replace_sticker_in_set, set_sticker_set_thumbnail, add_sticker_to_set,
//! create_sticker_set), compared byte for byte with every request pyrofork
//! makes and with what it gives or raises
//! (tests/vectors/gen_sticker_upload_vectors.py). The fake server gives
//! pyrofork's answers, in order. The client is a user, as the generator's,
//! but in the "bot" cases.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use pyrorust::file_id::{FileId, FileLocation, FileType};
use pyrorust::methods::media::InputFile;
use pyrorust::types::{Document, MaskPoint, MaskPosition, StickerFormat, StickerSet};
use pyrorust::{Client, ClientError, PeerRef, ReplaceStickerOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{raw_user, responder, started, WorkDir};

const ME_ID: i64 = 5_000_000_001;
const REQUESTS: [u32; 8] = [
    functions::messages::UploadMedia::CONSTRUCTOR_ID,
    functions::stickers::ReplaceSticker::CONSTRUCTOR_ID,
    functions::stickers::SetStickerSetThumb::CONSTRUCTOR_ID,
    functions::stickers::AddStickerToSet::CONSTRUCTOR_ID,
    functions::stickers::CreateStickerSet::CONSTRUCTOR_ID,
    functions::messages::SendMedia::CONSTRUCTOR_ID,
    functions::messages::DeleteMessages::CONSTRUCTOR_ID,
    functions::upload::SaveFilePart::CONSTRUCTOR_ID,
];

fn fixed_file(file: &mut enums::InputMedia) {
    if let enums::InputMedia::InputMediaUploadedDocument(d) = file {
        d.file = types::InputFile {
            id: 1,
            parts: 1,
            name: "f".into(),
            md5_checksum: String::new(),
        }
        .into();
    }
}

/// The generator's fixed uploads and pyrofork's random ids, and pyrofork's
/// inputPeerSelf / inputPeerUser in the InputUser of
/// stickers.createStickerSet (D47).
fn normalise(body: &[u8]) -> Vec<u8> {
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id == functions::messages::UploadMedia::CONSTRUCTOR_ID {
        let mut q = functions::messages::UploadMedia::from_bytes(body).unwrap();
        fixed_file(&mut q.media);
        return q.to_bytes();
    }
    if id == functions::messages::SendMedia::CONSTRUCTOR_ID {
        let mut q = functions::messages::SendMedia::from_bytes(body).unwrap();
        fixed_file(&mut q.media);
        assert_ne!(q.random_id, 0);
        q.random_id = 0;
        return q.to_bytes();
    }
    let mut out = body.to_vec();
    if id == functions::stickers::CreateStickerSet::CONSTRUCTOR_ID {
        let user = u32::from_le_bytes(body[8..12].try_into().unwrap());
        let swapped: u32 = match user {
            0x7da0_7ec9 => 0xf7c1_b13f,
            0xdde8_a54c => 0xf211_58c6,
            other => other,
        };
        out[8..12].copy_from_slice(&swapped.to_le_bytes());
    }
    out
}

fn file_id(file_type: FileType, media_id: i64, access_hash: i64, file_reference: &[u8]) -> String {
    FileId {
        major: pyrorust::file_id::MAJOR,
        minor: pyrorust::file_id::MINOR,
        file_type,
        dc_id: 2,
        file_reference: file_reference.to_vec(),
        location: FileLocation::Document {
            media_id,
            access_hash,
        },
    }
    .encode()
}

fn described<T>(r: Result<T, ClientError>, describe: impl FnOnce(T) -> Value) -> Value {
    match r {
        Ok(v) => describe(v),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

fn set(r: Result<StickerSet, ClientError>) -> Value {
    described(
        r,
        |s| json!({"set": [s.id, s.title, s.short_name, s.count, s.masks, s.emojis]}),
    )
}

fn document(r: Result<Document, ClientError>) -> Value {
    described(r, |d| {
        json!({"document": [
            d.info.file_id,
            d.info.file_unique_id,
            d.file_name,
            d.info.mime_type,
            d.info.file_size,
        ]})
    })
}

struct Files<'a>(&'a Path);

impl Files<'_> {
    fn path(&self, name: &str) -> InputFile {
        InputFile::Path(self.0.join(name))
    }
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let answers = queue.clone();
    let user = Arc::new(AtomicBool::new(true));
    let as_user = user.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if id == functions::users::GetUsers::CONSTRUCTOR_ID && as_user.load(Ordering::SeqCst) {
            // The user the generator's client is.
            return Some(vec![Reply::Result(
                vec![raw_user(ME_ID, "Me", None, false)].to_bytes(),
            )]);
        }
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
    let dir = WorkDir::new("sticker-uploads-golden");
    let client = started(&server, &dir).await;
    assert!(!client.me().unwrap().is_bot);
    user.store(false, Ordering::SeqCst);
    let bot_dir = WorkDir::new("sticker-uploads-bot");
    let bot = started(&server, &bot_dir).await;
    assert!(bot.me().unwrap().is_bot);
    for c in [&client, &bot] {
        c.fetch_peers(&[raw_user(8, "Bob", None, false)], &[])
            .unwrap();
    }
    let files = WorkDir::new("sticker-uploads-files");
    for name in ["s.webp", "a.tgs", "v.webm", "x.png"] {
        std::fs::write(files.0.join(name), b"data").unwrap();
    }
    let files = Files(&files.0);
    let sticker_id = file_id(FileType::Sticker, 300, 900, b"fr");
    let document_id = file_id(FileType::Document, 301, 903, b"");
    let photo_id = "AgACAgIAAwJmcgABLgEABooDAA4BAAMCAAN4AAceBA";
    let id = |s: &str| InputFile::FileId(s.to_owned());
    let url = |s: &str| InputFile::Url(s.to_owned());
    let bob = || Some(PeerRef::Id(8));
    let mask = MaskPosition {
        point: MaskPoint::Chin,
        x_shift: 0.0,
        y_shift: 0.25,
        scale: 1.0,
    };
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_sticker_uploads.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 36);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let c: &Client = if name.contains("bot") { &bot } else { &client };
        let got = match name {
            "upload static" | "upload not taken" | "upload bot" => document(
                c.upload_sticker_file(files.path("s.webp"), None, None)
                    .await,
            ),
            "upload animated" => {
                document(c.upload_sticker_file(files.path("a.tgs"), None, None).await)
            }
            "upload video" => document(
                c.upload_sticker_file(files.path("v.webm"), None, None)
                    .await,
            ),
            "upload format given" => document(
                c.upload_sticker_file(files.path("x.png"), None, Some(StickerFormat::Video))
                    .await,
            ),
            "upload format static" => document(
                c.upload_sticker_file(files.path("a.tgs"), None, Some(StickerFormat::Static))
                    .await,
            ),
            "upload bytes" => document(
                c.upload_sticker_file(
                    InputFile::Bytes {
                        data: b"data".to_vec(),
                        name: "b.tgs".into(),
                    },
                    None,
                    None,
                )
                .await,
            ),
            "upload url" => document(
                c.upload_sticker_file(url("https://example.com/s.webp"), None, None)
                    .await,
            ),
            "upload url animated" => document(
                c.upload_sticker_file(url("https://example.com/a.tgs"), None, None)
                    .await,
            ),
            "upload url video given" => document(
                c.upload_sticker_file(
                    url("https://example.com/s.png"),
                    None,
                    Some(StickerFormat::Video),
                )
                .await,
            ),
            "upload user" | "upload bot user" => document(
                c.upload_sticker_file(files.path("s.webp"), bob(), None)
                    .await,
            ),
            "upload file id" => document(c.upload_sticker_file(id(&sticker_id), None, None).await),
            "upload missing" => document(
                c.upload_sticker_file(files.path("missing.webp"), None, None)
                    .await,
            ),
            "replace file id" => set(c
                .replace_sticker_in_set(
                    &sticker_id,
                    id(&document_id),
                    ReplaceStickerOptions {
                        emoji: "😀".into(),
                        keywords: vec!["a,b".into(), "c".into()],
                        mask_position: Some(mask),
                        ..ReplaceStickerOptions::default()
                    },
                )
                .await),
            "replace upload" => set(c
                .replace_sticker_in_set(
                    &sticker_id,
                    files.path("a.tgs"),
                    ReplaceStickerOptions::default(),
                )
                .await),
            "replace no emoji" => set(c
                .replace_sticker_in_set(
                    &sticker_id,
                    id(&document_id),
                    ReplaceStickerOptions {
                        emoji: String::new(),
                        ..ReplaceStickerOptions::default()
                    },
                )
                .await),
            "replace bad old" => set(c
                .replace_sticker_in_set(
                    photo_id,
                    id(&document_id),
                    ReplaceStickerOptions::default(),
                )
                .await),
            "thumb none" => set(c.set_sticker_set_thumbnail("set70", None, None, None).await),
            "thumb file id" => set(c
                .set_sticker_set_thumbnail("set70", Some(id(&sticker_id)), None, None)
                .await),
            "thumb animated" => set(c
                .set_sticker_set_thumbnail("set70", Some(files.path("a.tgs")), None, None)
                .await),
            "thumb static user" => set(c
                .set_sticker_set_thumbnail("set70", Some(files.path("s.webp")), bob(), None)
                .await),
            "add file id" | "add bot file id" => set(c
                .add_sticker_to_set("set70", id(&sticker_id), None, "🤔")
                .await),
            "add bot user" => set(c
                .add_sticker_to_set("set70", id(&sticker_id), bob(), "🤔")
                .await),
            "add photo file id" => set(c
                .add_sticker_to_set("set70", id(photo_id), None, "😀")
                .await),
            "add upload" | "add bot upload" => set(c
                .add_sticker_to_set("set70", files.path("s.webp"), None, "🤔")
                .await),
            "add upload user" => set(c
                .add_sticker_to_set("set70", files.path("s.webp"), bob(), "👍")
                .await),
            "create file id" | "create bot" => set(c
                .create_sticker_set("Title", "set70", id(&sticker_id), None, "🤔", false)
                .await),
            "create masks" => set(c
                .create_sticker_set("Title", "set71", id(&sticker_id), None, "😀", true)
                .await),
            "create user" => set(c
                .create_sticker_set("Title", "set70", id(&document_id), bob(), "🤔", false)
                .await),
            "create bot user" => set(c
                .create_sticker_set("Title", "set70", id(&sticker_id), bob(), "🤔", false)
                .await),
            "create upload" => set(c
                .create_sticker_set("Title", "set70", files.path("s.webp"), None, "🤔", false)
                .await),
            other => panic!("unknown case {other}"),
        };
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(got, want, "{name}");
        let requests: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| {
                REQUESTS.contains(&r.constructor_id())
                    && r.constructor_id() != functions::upload::SaveFilePart::CONSTRUCTOR_ID
            })
            .map(|r| hex::encode(normalise(&r.body)))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(normalise(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(requests, expected, "{name}");
        // Each upload sends its file.
        let uploads = server.requests()[before..]
            .iter()
            .filter(|r| r.constructor_id() == functions::upload::SaveFilePart::CONSTRUCTOR_ID)
            .count();
        let uploaded = expected.iter().filter(|r| {
            r.contains(&hex::encode(
                types::InputFile {
                    id: 1,
                    parts: 1,
                    name: "f".into(),
                    md5_checksum: String::new(),
                }
                .to_bytes(),
            ))
        });
        assert_eq!(uploads, uploaded.count(), "{name}: uploads");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }

    // The format told by a file name whatever its case, and a nameless file
    // taken for a static sticker (pyrofork's tests).
    let taken = cases[0]["answers"][0].as_str().unwrap().to_string();
    std::fs::write(files.0.join("c.WEBM"), b"data").unwrap();
    for (sticker, mime_type) in [
        (files.path("c.WEBM"), "video/webm"),
        (
            InputFile::Bytes {
                data: b"data".to_vec(),
                name: String::new(),
            },
            "image/png",
        ),
    ] {
        *queue.lock().unwrap() = VecDeque::from([taken.clone()]);
        client
            .upload_sticker_file(sticker, None, None)
            .await
            .unwrap();
        let upload = common::sent::<functions::messages::UploadMedia>(&server)
            .pop()
            .unwrap();
        let enums::InputMedia::InputMediaUploadedDocument(media) = upload.media else {
            panic!("not an upload")
        };
        assert_eq!(media.mime_type, mime_type);
    }

    // The user is resolved before the file is uploaded.
    let before = server.requests().len();
    assert!(client
        .upload_sticker_file(files.path("s.webp"), Some(PeerRef::Id(12_345)), None)
        .await
        .is_err());
    assert!(server.requests()[before..]
        .iter()
        .all(|r| r.constructor_id() != functions::upload::SaveFilePart::CONSTRUCTOR_ID));
}
