//! Sending media against the fake server: pyrofork's send_photo,
//! send_document, send_video, send_audio, send_voice, send_animation,
//! send_video_note, send_sticker and send_cached_media requests compared
//! byte for byte, plus uploads, send_animation's unsave,
//! FILE_PART_X_MISSING and the file id checks.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::{Arc, Mutex};

use pyrorust::file_id::{FileId, FileLocation, FileType, PhotoSource, MAJOR, MINOR};
use pyrorust::methods::files::UPLOAD_PART;
use pyrorust::methods::media::input_media_from_file_id;
use pyrorust::mime::{guess_extension, guess_mime_type};
use pyrorust::{
    AnimationAttributes, AudioAttributes, Client, ClientError, DocumentAttributes, InputFile,
    MediaKind, SendMediaOptions, StickerAttributes, VideoAttributes, VideoNoteAttributes,
    VoiceAttributes, VIEW_ONCE_TTL,
};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

use common::{peer_user, raw_message, responder, sent, started, updates, WorkDir, USER_ID};

/// What the fake server does with messages.sendMedia.
#[derive(Default)]
struct Behaviour {
    /// FILE_PART_X_MISSING answers to give first.
    missing: Vec<u32>,
    /// Always answer FILE_PART_0_MISSING.
    always_missing: bool,
}

fn serve(behaviour: Arc<Mutex<Behaviour>>) -> pyrorust_session::testing::Responder {
    responder(move |r: &ReceivedRequest| match r.constructor_id() {
        functions::upload::SaveFilePart::CONSTRUCTOR_ID
        | functions::upload::SaveBigFilePart::CONSTRUCTOR_ID => {
            Some(vec![Reply::Result(true.to_bytes())])
        }
        functions::messages::SendMedia::CONSTRUCTOR_ID => {
            let mut b = behaviour.lock().unwrap();
            if b.always_missing {
                return Some(vec![Reply::Error(400, "FILE_PART_0_MISSING".into())]);
            }
            if !b.missing.is_empty() {
                let part = b.missing.remove(0);
                return Some(vec![Reply::Error(400, format!("FILE_PART_{part}_MISSING"))]);
            }
            let message = raw_message(77, peer_user(USER_ID), "", true);
            let update: enums::Update = types::UpdateNewMessage {
                message,
                pts: 2,
                pts_count: 1,
            }
            .into();
            Some(vec![Reply::Result(
                updates(vec![update], vec![]).to_bytes(),
            )])
        }
        _ => None,
    })
}

async fn setup(name: &str) -> (Client, FakeServer, WorkDir, Arc<Mutex<Behaviour>>) {
    let behaviour = Arc::new(Mutex::new(Behaviour::default()));
    let server = FakeServer::start(TransportKind::Abridged, serve(behaviour.clone()))
        .await
        .unwrap();
    let dir = WorkDir::new(name);
    let client = started(&server, &dir).await;
    (client, server, dir, behaviour)
}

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

/// The request as the generator records it: random_id 0, inputPeerSelf,
/// uploads replaced by the fixed files.
fn normalise(mut q: functions::messages::SendMedia) -> Vec<u8> {
    q.random_id = 0;
    q.peer = enums::InputPeer::InputPeerSelf;
    match &mut q.media {
        enums::InputMedia::InputMediaUploadedPhoto(m) => m.file = fixed_file(1),
        enums::InputMedia::InputMediaUploadedDocument(m) => {
            m.file = fixed_file(1);
            if m.thumb.is_some() {
                m.thumb = Some(fixed_file(2));
            }
        }
        _ => {}
    }
    q.to_bytes()
}

/// pyrofork replies with an empty `quote_text` (its parser's answer for no
/// quote); pyrorust leaves the quote out.
fn without_empty_quote(bytes: Vec<u8>) -> Vec<u8> {
    let mut q = functions::messages::SendMedia::from_bytes(&bytes).unwrap();
    if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = &mut q.reply_to {
        if r.quote_text.as_deref() == Some("") {
            r.quote_text = None;
        }
    }
    q.to_bytes()
}

fn vectors() -> serde_json::Value {
    serde_json::from_str(include_str!("vectors/pyrofork_media_send.json")).unwrap()
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let (client, server, dir, _) = setup("media-golden").await;
    let v = vectors();
    let ids = |k: &str| v["file_ids"][k].as_str().unwrap().to_string();
    for name in [
        "photo.jpg",
        "report.pdf",
        "thumb.jpg",
        "clip.mkv",
        "song.mp3",
        "note.ogg",
        "anim.gif",
        "round.mp4",
        "s.webp",
        "data.unknownext",
        "noext",
    ] {
        std::fs::write(dir.0.join(name), b"x").unwrap();
    }
    let path = |n: &str| InputFile::Path(dir.0.join(n));
    let thumb = || Some(path("thumb.jpg"));
    let o = SendMediaOptions::default;
    let video = |duration: f64, width, height, supports_streaming| VideoAttributes {
        duration,
        width,
        height,
        supports_streaming,
    };
    let doc = DocumentAttributes::default;
    for case in v["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let sent_before = sent::<functions::messages::SendMedia>(&server).len();
        let result = match name {
            "photo_upload" => {
                let options = SendMediaOptions {
                    caption: Some("**hi** <i>x</i>".into()),
                    has_spoiler: true,
                    ttl_seconds: Some(10),
                    ..o()
                };
                client.send_photo("me", path("photo.jpg"), options).await
            }
            "photo_view_once" => {
                let options = SendMediaOptions {
                    view_once: true,
                    ttl_seconds: Some(10),
                    ..o()
                };
                client.send_photo("me", path("photo.jpg"), options).await
            }
            "photo_url" => {
                let url = InputFile::Url("https://example.com/a.jpg".into());
                let options = SendMediaOptions {
                    has_spoiler: true,
                    ..o()
                };
                client.send_photo("me", url, options).await
            }
            "photo_file_id" => {
                let options = SendMediaOptions {
                    ttl_seconds: Some(7),
                    ..o()
                };
                client
                    .send_photo("me", InputFile::FileId(ids("photo")), options)
                    .await
            }
            "document_upload" => {
                let options = SendMediaOptions {
                    thumb: thumb(),
                    caption: Some("doc".into()),
                    file_name: Some("renamed.zip".into()),
                    disable_notification: true,
                    protect_content: true,
                    reply_to_message_id: Some(42),
                    schedule_date: Some(1_700_000_000),
                    message_effect_id: Some(99),
                    allow_paid_broadcast: true,
                    ..o()
                };
                let kind = MediaKind::Document(DocumentAttributes {
                    force_document: true,
                });
                client
                    .send_media("me", path("report.pdf"), kind, options)
                    .await
            }
            "document_default_mime" => {
                client
                    .send_document("me", path("data.unknownext"), doc(), o())
                    .await
            }
            "document_url" => {
                let url = InputFile::Url("https://example.com/a.pdf".into());
                client.send_document("me", url, doc(), o()).await
            }
            "document_file_id" => {
                let file = InputFile::FileId(ids("document"));
                client.send_document("me", file, doc(), o()).await
            }
            "video_upload" => {
                let options = SendMediaOptions {
                    thumb: thumb(),
                    has_spoiler: true,
                    ttl_seconds: Some(5),
                    start_timestamp: Some(3),
                    invert_media: true,
                    ..o()
                };
                let attributes = video(12.0, 640, 360, true);
                client
                    .send_video("me", path("clip.mkv"), attributes, options)
                    .await
            }
            "video_view_once" => {
                let options = SendMediaOptions {
                    view_once: true,
                    ..o()
                };
                let kind = MediaKind::Video(video(0.0, 0, 0, false));
                client
                    .send_media("me", path("clip.mkv"), kind, options)
                    .await
            }
            "video_url" => {
                let options = SendMediaOptions {
                    has_spoiler: true,
                    start_timestamp: Some(2),
                    ..o()
                };
                let url = InputFile::Url("https://example.com/v.mp4".into());
                client
                    .send_video("me", url, VideoAttributes::default(), options)
                    .await
            }
            "video_file_id" => {
                let options = SendMediaOptions {
                    ttl_seconds: Some(3),
                    ..o()
                };
                let file = InputFile::FileId(ids("video"));
                client
                    .send_video("me", file, VideoAttributes::default(), options)
                    .await
            }
            "audio_upload" => {
                let options = SendMediaOptions {
                    thumb: thumb(),
                    ..o()
                };
                let attributes = AudioAttributes {
                    duration: 200,
                    performer: Some("P".into()),
                    title: Some("T".into()),
                };
                client
                    .send_audio("me", path("song.mp3"), attributes, options)
                    .await
            }
            "audio_noext" => {
                let kind = MediaKind::Audio(AudioAttributes::default());
                client.send_media("me", path("noext"), kind, o()).await
            }
            "voice_upload" => {
                let options = SendMediaOptions {
                    caption: Some("v".into()),
                    ..o()
                };
                let attributes = VoiceAttributes { duration: 7 };
                client
                    .send_voice("me", path("note.ogg"), attributes, options)
                    .await
            }
            "voice_noext" => {
                let attributes = VoiceAttributes::default();
                client
                    .send_voice("me", path("noext"), attributes, o())
                    .await
            }
            "animation_upload" => {
                let options = SendMediaOptions {
                    has_spoiler: true,
                    thumb: thumb(),
                    ..o()
                };
                let attributes = AnimationAttributes {
                    duration: 3.0,
                    width: 10,
                    height: 20,
                    unsave: false,
                };
                client
                    .send_animation("me", path("anim.gif"), attributes, options)
                    .await
            }
            "video_note_upload" => {
                let options = SendMediaOptions {
                    thumb: thumb(),
                    ttl_seconds: Some(9),
                    ..o()
                };
                let attributes = VideoNoteAttributes {
                    duration: 4.0,
                    length: 240,
                };
                client
                    .send_video_note("me", path("round.mp4"), attributes, options)
                    .await
            }
            "sticker_upload" => {
                let attributes = StickerAttributes {
                    emoji: "\u{1F600}".into(),
                };
                client
                    .send_sticker("me", path("s.webp"), attributes, o())
                    .await
            }
            "sticker_file_id" => {
                let file = InputFile::FileId(ids("sticker"));
                client
                    .send_sticker("me", file, StickerAttributes::default(), o())
                    .await
            }
            "video_defaults" => {
                let attributes = VideoAttributes::default();
                client
                    .send_video("me", path("clip.mkv"), attributes, o())
                    .await
            }
            "video_note_defaults" => {
                let attributes = VideoNoteAttributes::default();
                client
                    .send_video_note("me", path("round.mp4"), attributes, o())
                    .await
            }
            "cached_photo" => {
                let options = SendMediaOptions {
                    caption: Some("c".into()),
                    has_spoiler: true,
                    ..o()
                };
                client.send_cached_media("me", &ids("photo"), options).await
            }
            "cached_video" => client.send_cached_media("me", &ids("video"), o()).await,
            other => panic!("no Rust call for {other}"),
        };
        assert_eq!(result.unwrap().id, 77, "{name}");
        let requests = sent::<functions::messages::SendMedia>(&server);
        assert_eq!(requests.len(), sent_before + 1, "{name}");
        let got = normalise(requests.last().unwrap().clone());
        let want = without_empty_quote(hex::decode(case["request"].as_str().unwrap()).unwrap());
        if got != want {
            let want = functions::messages::SendMedia::from_bytes(&want).unwrap();
            let got = functions::messages::SendMedia::from_bytes(&got).unwrap();
            panic!("{name}:\n got  {got:?}\n want {want:?}");
        }
    }
    client.stop().await;
}

#[test]
fn mime_types_match_pyrofork() {
    let v: serde_json::Value =
        serde_json::from_str(include_str!("vectors/pyrofork_mime_types.json")).unwrap();
    let mut checked = 0;
    for case in v["guess_mime_type"].as_array().unwrap() {
        let name = case[0].as_str().unwrap();
        assert_eq!(guess_mime_type(name), case[1].as_str(), "{name:?}");
        checked += 1;
    }
    for case in v["guess_extension"].as_array().unwrap() {
        let mime = case[0].as_str().unwrap();
        assert_eq!(guess_extension(mime), case[1].as_str(), "{mime:?}");
        checked += 1;
    }
    assert!(checked > 3000, "{checked}");
}

fn saved_parts(server: &FakeServer) -> Vec<(i64, i32)> {
    sent::<functions::upload::SaveFilePart>(server)
        .iter()
        .map(|p| (p.file_id, p.file_part))
        .collect()
}

#[tokio::test]
async fn bytes_are_uploaded_with_their_name() {
    let (client, server, _dir, _) = setup("media-bytes").await;
    let data: Vec<u8> = (0..UPLOAD_PART + 10).map(|i| (i % 251) as u8).collect();
    let file = InputFile::Bytes {
        data: data.clone(),
        name: "clip.webm".into(),
    };
    let kind = MediaKind::Animation(AnimationAttributes {
        duration: 1.5,
        width: 2,
        height: 3,
        unsave: false,
    });
    let message = client
        .send_media(USER_ID, file, kind, SendMediaOptions::default())
        .await;
    // The chat is not cached: nothing is uploaded.
    assert!(
        matches!(message, Err(ClientError::PeerNotFound(_))),
        "{message:?}"
    );
    assert!(saved_parts(&server).is_empty());

    let file = InputFile::Bytes {
        data: data.clone(),
        name: "clip.webm".into(),
    };
    let kind = MediaKind::Animation(AnimationAttributes {
        duration: 1.5,
        width: 2,
        height: 3,
        unsave: false,
    });
    let message = client
        .send_media("me", file, kind, SendMediaOptions::default())
        .await
        .unwrap();
    assert_eq!(message.id, 77);
    let parts = saved_parts(&server);
    assert_eq!(parts.len(), 2);
    let request = sent::<functions::messages::SendMedia>(&server).remove(0);
    let enums::InputMedia::InputMediaUploadedDocument(m) = request.media else {
        panic!("{:?}", request.media)
    };
    let enums::InputFile::InputFile(f) = &m.file else {
        panic!("{:?}", m.file)
    };
    assert_eq!(
        (f.id, f.parts, f.name.as_str()),
        (parts[0].0, 2, "clip.webm")
    );
    assert_eq!(m.mime_type, "video/webm");
    assert!(m.thumb.is_none());
    assert_eq!(m.attributes.len(), 3);
    assert_eq!(
        m.attributes[1],
        types::DocumentAttributeFilename {
            file_name: "clip.webm".into()
        }
        .into()
    );
    client.stop().await;
}

#[tokio::test]
async fn a_missing_part_is_uploaded_again() {
    let (client, server, _dir, behaviour) = setup("media-missing").await;
    behaviour.lock().unwrap().missing = vec![1, 0];
    let data: Vec<u8> = (0..UPLOAD_PART + 10).map(|i| (i % 249) as u8).collect();
    let file = InputFile::Bytes {
        data: data.clone(),
        name: "a.bin".into(),
    };
    let message = client
        .send_document(
            "me",
            file,
            DocumentAttributes::default(),
            SendMediaOptions::default(),
        )
        .await
        .unwrap();
    assert_eq!(message.id, 77);
    let uploads = sent::<functions::upload::SaveFilePart>(&server);
    let parts: Vec<i32> = uploads.iter().map(|p| p.file_part).collect();
    // Both parts, then 1 and 0 again, with the same content and file id.
    assert_eq!(parts.len(), 4, "{parts:?}");
    assert_eq!(&parts[2..], &[1, 0]);
    assert!(uploads.iter().all(|p| p.file_id == uploads[0].file_id));
    assert_eq!(uploads[2].bytes, data[UPLOAD_PART..].to_vec());
    assert_eq!(uploads[3].bytes, data[..UPLOAD_PART].to_vec());
    assert_eq!(sent::<functions::messages::SendMedia>(&server).len(), 3);
    client.stop().await;
}

#[tokio::test]
async fn a_part_missing_again_is_an_error() {
    let (client, server, dir, behaviour) = setup("media-always-missing").await;
    behaviour.lock().unwrap().always_missing = true;
    let file = dir.0.join("photo.jpg");
    std::fs::write(&file, b"jpeg").unwrap();
    let error = client
        .send_photo("me", InputFile::Path(file), SendMediaOptions::default())
        .await
        .unwrap_err();
    assert_eq!(error.rpc().unwrap().message, "FILE_PART_0_MISSING");
    // The part once more, then the error: no endless loop.
    let parts: Vec<i32> = sent::<functions::upload::SaveFilePart>(&server)
        .iter()
        .map(|p| p.file_part)
        .collect();
    assert_eq!(parts, vec![0, 0]);
    assert_eq!(sent::<functions::messages::SendMedia>(&server).len(), 2);

    // A part missing from a file id or URL send is just an error.
    let url = InputFile::Url("https://example.com/a.jpg".into());
    let error = client
        .send_photo("me", url, SendMediaOptions::default())
        .await
        .unwrap_err();
    assert!(error.rpc().is_some());
    assert_eq!(sent::<functions::messages::SendMedia>(&server).len(), 3);
    client.stop().await;
}

fn photo_like(file_type: FileType, source: PhotoSource) -> String {
    FileId {
        major: MAJOR,
        minor: MINOR,
        file_type,
        dc_id: 2,
        file_reference: b"r".to_vec(),
        location: FileLocation::Photo {
            media_id: 10,
            access_hash: 20,
            volume_id: 0,
            source,
        },
    }
    .encode()
}

fn document_like(file_type: FileType) -> String {
    FileId {
        major: MAJOR,
        minor: MINOR,
        file_type,
        dc_id: 2,
        file_reference: vec![],
        location: FileLocation::Document {
            media_id: 30,
            access_hash: 40,
        },
    }
    .encode()
}

#[tokio::test]
async fn file_ids_are_checked() {
    let thumbnail = PhotoSource::Thumbnail {
        thumbnail_file_type: FileType::Photo as i32,
        thumbnail_size: 'y',
        local_id: 0,
    };
    let photo = photo_like(FileType::Photo, thumbnail.clone());
    let video = document_like(FileType::Video);
    // pyrofork wants the exact type (a video id is not a document).
    for (id, expected) in [
        (&video, FileType::Photo),
        (&video, FileType::Document),
        (&photo, FileType::Video),
    ] {
        let r = input_media_from_file_id(id, Some(expected), false, None);
        assert!(matches!(r, Err(ClientError::InvalidArgument(_))), "{r:?}");
    }
    // Thumbnails and chat photos can only be downloaded.
    let thumb = photo_like(FileType::Thumbnail, thumbnail.clone());
    let chat_photo = photo_like(
        FileType::ChatPhoto,
        PhotoSource::ChatPhoto {
            big: true,
            chat_id: -100,
            chat_access_hash: 1,
            local_id: 0,
        },
    );
    for id in [&thumb, &chat_photo, &"not a file id".to_string()] {
        let r = input_media_from_file_id(id, None, false, None);
        assert!(matches!(r, Err(ClientError::InvalidArgument(_))), "{r:?}");
    }
    // Wallpapers are photos, the rest documents.
    let wallpaper = photo_like(FileType::Wallpaper, thumbnail);
    let r = input_media_from_file_id(&wallpaper, None, true, Some(VIEW_ONCE_TTL)).unwrap();
    let enums::InputMedia::InputMediaPhoto(m) = r else {
        panic!("{r:?}")
    };
    assert!(m.spoiler);
    assert_eq!(m.ttl_seconds, Some(i32::MAX));
    let r = input_media_from_file_id(&document_like(FileType::Voice), None, false, None).unwrap();
    assert!(
        matches!(r, enums::InputMedia::InputMediaDocument(_)),
        "{r:?}"
    );

    // Nothing is sent for a refused file id.
    let (client, server, _dir, _) = setup("media-file-ids").await;
    let r = client
        .send_photo("me", InputFile::FileId(video), SendMediaOptions::default())
        .await;
    assert!(matches!(r, Err(ClientError::InvalidArgument(_))), "{r:?}");
    let r = client
        .send_cached_media("me", &thumb, SendMediaOptions::default())
        .await;
    assert!(matches!(r, Err(ClientError::InvalidArgument(_))), "{r:?}");
    assert!(sent::<functions::messages::SendMedia>(&server).is_empty());
    client.stop().await;
}

/// `unsave`: the sent animation is removed from the saved ones with messages.saveGif, built from
/// the file id of the sent message as pyrofork does (its answer and request recorded).
#[tokio::test]
async fn unsave_matches_pyrofork() {
    let v: serde_json::Value =
        serde_json::from_str(include_str!("vectors/pyrofork_animation_unsave.json")).unwrap();
    let answer = hex::decode(v["send_media_answer"].as_str().unwrap()).unwrap();
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r: &ReceivedRequest| match r.constructor_id() {
            functions::messages::SendMedia::CONSTRUCTOR_ID => {
                Some(vec![Reply::Result(answer.clone())])
            }
            functions::messages::SaveGif::CONSTRUCTOR_ID => {
                Some(vec![Reply::Result(true.to_bytes())])
            }
            _ => None,
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("media-unsave");
    let client = started(&server, &dir).await;
    let file_id = v["file_id"].as_str().unwrap();
    let cases = v["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 2);
    for case in cases {
        let unsave = case["unsave"].as_bool().unwrap();
        let before = sent::<functions::messages::SaveGif>(&server).len();
        let attributes = AnimationAttributes {
            unsave,
            ..AnimationAttributes::default()
        };
        let message = client
            .send_animation(
                "me",
                InputFile::FileId(file_id.into()),
                attributes,
                SendMediaOptions::default(),
            )
            .await
            .unwrap();
        assert_eq!(i64::from(message.id), case["message_id"].as_i64().unwrap());
        let requests: Vec<String> = sent::<functions::messages::SaveGif>(&server)[before..]
            .iter()
            .map(|q| hex::encode(q.to_bytes()))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap().to_string())
            .collect();
        assert_eq!(requests, expected, "unsave: {unsave}");
    }
    client.stop().await;
}
