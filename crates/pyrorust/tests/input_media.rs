//! Albums, media edits and live photos against the fake server: pyrofork's
//! send_media_group, edit_message_media, edit_message_caption, and send_photo /
//! send_cached_media with a live video and send_video with a cover, uploads
//! included, compared byte for byte
//! (tests/vectors/gen_input_media_vectors.py), plus the deviations of D54.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use pyrorust::parser::ParseMode;
use pyrorust::types::{
    InlineKeyboardButton, InlineKeyboardMarkup, InputMedia, InputMediaAnimation, InputMediaAudio,
    InputMediaDocument, InputMediaPhoto, InputMediaVideo, MessageEntity, MessageEntityType,
    ReplyMarkup,
};
use pyrorust::{
    Client, ClientError, EditMessageMediaOptions, InputFile, SendMediaGroupOptions,
    SendMediaOptions, SendOptions, VideoAttributes,
};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

use common::{peer_user, raw_message, responder, sent, started, updates, WorkDir, USER_ID};

/// The n-th uploaded media of a case (from 1), as the generator answers it.
fn uploaded(n: i64, photo: bool) -> enums::MessageMedia {
    let file_reference = format!("ref{n}").into_bytes();
    if photo {
        return types::MessageMediaPhoto {
            spoiler: false,
            live_photo: false,
            photo: Some(
                types::Photo {
                    has_stickers: false,
                    id: 9000 + n,
                    access_hash: 10 * n,
                    file_reference,
                    date: 0,
                    sizes: vec![],
                    video_sizes: None,
                    dc_id: 2,
                }
                .into(),
            ),
            ttl_seconds: None,
            video: None,
        }
        .into();
    }
    types::MessageMediaDocument {
        nopremium: false,
        spoiler: false,
        video: false,
        round: false,
        voice: false,
        document: Some(
            types::Document {
                id: 9000 + n,
                access_hash: 10 * n,
                file_reference,
                date: 0,
                mime_type: "video/mp4".into(),
                size: 1,
                thumbs: None,
                video_thumbs: None,
                dc_id: 2,
                attributes: vec![],
            }
            .into(),
        ),
        alt_documents: None,
        video_cover: None,
        video_timestamp: None,
        ttl_seconds: None,
    }
    .into()
}

fn serve(uploads: Arc<AtomicI64>) -> pyrorust_session::testing::Responder {
    responder(move |r: &ReceivedRequest| match r.constructor_id() {
        functions::upload::SaveFilePart::CONSTRUCTOR_ID => {
            Some(vec![Reply::Result(true.to_bytes())])
        }
        functions::messages::UploadMedia::CONSTRUCTOR_ID => {
            let q = functions::messages::UploadMedia::from_bytes(&r.body).unwrap();
            let photo = matches!(
                q.media,
                enums::InputMedia::InputMediaUploadedPhoto(_)
                    | enums::InputMedia::InputMediaPhotoExternal(_)
            );
            let n = uploads.fetch_add(1, Ordering::SeqCst) + 1;
            Some(vec![Reply::Result(uploaded(n, photo).to_bytes())])
        }
        functions::messages::SendMultiMedia::CONSTRUCTOR_ID => {
            let q = functions::messages::SendMultiMedia::from_bytes(&r.body).unwrap();
            let list = (0..q.multi_media.len())
                .map(|i| {
                    types::UpdateNewMessage {
                        message: raw_message(100 + i as i32, peer_user(USER_ID), "", true),
                        pts: 2 + i as i32,
                        pts_count: 1,
                    }
                    .into()
                })
                .collect();
            Some(vec![Reply::Result(updates(list, vec![]).to_bytes())])
        }
        functions::messages::SendMedia::CONSTRUCTOR_ID => {
            let update: enums::Update = types::UpdateNewMessage {
                message: raw_message(77, peer_user(USER_ID), "", true),
                pts: 2,
                pts_count: 1,
            }
            .into();
            Some(vec![Reply::Result(
                updates(vec![update], vec![]).to_bytes(),
            )])
        }
        functions::messages::EditInlineBotMessage::CONSTRUCTOR_ID => {
            Some(vec![Reply::Result(true.to_bytes())])
        }
        functions::messages::EditMessage::CONSTRUCTOR_ID => {
            let update: enums::Update = types::UpdateEditMessage {
                message: raw_message(5, peer_user(USER_ID), "", true),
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

async fn setup(name: &str) -> (Client, FakeServer, WorkDir, Arc<AtomicI64>) {
    let uploads = Arc::new(AtomicI64::new(0));
    let server = FakeServer::start(TransportKind::Abridged, serve(uploads.clone()))
        .await
        .unwrap();
    let dir = WorkDir::new(name);
    let client = started(&server, &dir).await;
    (client, server, dir, uploads)
}

/// The generator's fixed upload of a file name.
fn fixed_file(name: &str) -> enums::InputFile {
    let id = match name {
        "thumb.jpg" => 2,
        "live.mp4" => 3,
        "cover.jpg" | "c.jpg" => 4,
        _ => 1,
    };
    types::InputFile {
        id,
        parts: 1,
        name: "f".into(),
        md5_checksum: String::new(),
    }
    .into()
}

fn fixed(file: &mut enums::InputFile) {
    let name = match file {
        enums::InputFile::InputFile(f) => f.name.clone(),
        enums::InputFile::InputFileBig(f) => f.name.clone(),
        enums::InputFile::InputFileStoryDocument(_) => panic!("story document"),
    };
    *file = fixed_file(&name);
}

/// An uploadMedia as the generator records it.
fn normalise_upload(mut q: functions::messages::UploadMedia) -> Vec<u8> {
    q.peer = enums::InputPeer::InputPeerSelf;
    match &mut q.media {
        enums::InputMedia::InputMediaUploadedPhoto(m) => fixed(&mut m.file),
        enums::InputMedia::InputMediaUploadedDocument(m) => {
            fixed(&mut m.file);
            if let Some(t) = &mut m.thumb {
                fixed(t);
            }
        }
        _ => {}
    }
    q.to_bytes()
}

/// pyrofork replies with an empty `quote_text`; pyrorust leaves it out (D50).
fn without_empty_quote(reply_to: &mut Option<enums::InputReplyTo>) {
    if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = reply_to {
        if r.quote_text.as_deref() == Some("") {
            r.quote_text = None;
        }
    }
}

fn vectors() -> serde_json::Value {
    serde_json::from_str(include_str!("vectors/pyrofork_input_media.json")).unwrap()
}

fn keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup {
        inline_keyboard: vec![vec![InlineKeyboardButton::callback("b", "d")]],
        ..InlineKeyboardMarkup::default()
    }
}

/// What a case returns: the message ids, or an inline edit's answer.
enum Outcome {
    Group(Vec<i32>),
    Edit(i32),
    Send(i32),
    Inline(bool),
}

/// The test's future is large (every method of the file in one match):
/// with Rust 1.89's debug builds it overflows a test thread's 2 MiB stack,
/// so it runs, boxed, on a thread with more room.
#[test]
fn requests_match_pyrofork() {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(Box::pin(requests_match()))
        })
        .unwrap()
        .join()
        .unwrap();
}

async fn requests_match() {
    let (client, server, dir, uploads) = setup("input-media-golden").await;
    let v = vectors();
    let id = |k: &str| InputFile::FileId(v["file_ids"][k].as_str().unwrap().to_string());
    for name in [
        "photo.jpg",
        "photo2.png",
        "thumb.jpg",
        "live.mp4",
        "clip.mkv",
        "clip2.mp4",
        "song.mp3",
        "report.pdf",
        "data.unknownext",
        "noext",
        "anim.gif",
        "cover.jpg",
    ] {
        std::fs::write(dir.0.join(name), b"x").unwrap();
    }
    let p = |n: &str| InputFile::Path(dir.0.join(n));
    let url = |u: &str| InputFile::Url(u.into());
    let mem = |n: &str| InputFile::Bytes {
        data: b"x".to_vec(),
        name: n.into(),
    };
    let thumb = || Some(p("thumb.jpg"));
    let photo = InputMediaPhoto::new;
    let video = InputMediaVideo::new;
    let audio = InputMediaAudio::new;
    let document = InputMediaDocument::new;
    let animation = InputMediaAnimation::new;
    let group = |media: Vec<InputMedia>| client.send_media_group("me", media, Default::default());
    let edit = |media: InputMedia| client.edit_message_media("me", 5, media, Default::default());
    let inline_id = v["inline_message_id"].as_str().unwrap().to_string();
    let inline = |media: InputMedia| client.edit_inline_media(&inline_id, media, None);
    let mut checked = 0;
    for case in v["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        uploads.store(0, Ordering::SeqCst);
        let uploads_before = sent::<functions::messages::UploadMedia>(&server).len();
        let groups_before = sent::<functions::messages::SendMultiMedia>(&server).len();
        let edits_before = sent::<functions::messages::EditMessage>(&server).len();
        let sends_before = sent::<functions::messages::SendMedia>(&server).len();
        let inline_before = sent::<functions::messages::EditInlineBotMessage>(&server).len();
        let inline_done = |r: Result<bool, ClientError>| Outcome::Inline(r.unwrap());
        let group_ids = |r: Result<Vec<pyrorust::types::Message>, ClientError>| {
            Outcome::Group(r.unwrap().iter().map(|m| m.id).collect())
        };
        let edit_id =
            |r: Result<pyrorust::types::Message, ClientError>| Outcome::Edit(r.unwrap().id);
        let outcome = match name {
            "group_photos" => {
                let options = SendMediaGroupOptions {
                    disable_notification: true,
                    reply_to_message_id: Some(42),
                    schedule_date: Some(1_700_000_000),
                    protect_content: true,
                    allow_paid_broadcast: true,
                    message_effect_id: Some(99),
                    invert_media: true,
                    ..SendMediaGroupOptions::default()
                };
                let media = vec![
                    InputMediaPhoto {
                        caption: Some("**a** <i>b</i>".into()),
                        has_spoiler: true,
                        ..photo(p("photo.jpg"))
                    }
                    .into(),
                    photo(p("photo2.png")).into(),
                ];
                group_ids(client.send_media_group("me", media, options).await)
            }
            "group_photo_url_file_id" => group_ids(
                group(vec![
                    InputMediaPhoto {
                        has_spoiler: true,
                        caption: Some("<b>x</b>".into()),
                        parse_mode: Some(ParseMode::Html),
                        ..photo(url("https://example.com/a.jpg"))
                    }
                    .into(),
                    InputMediaPhoto {
                        caption: Some("*y*".into()),
                        parse_mode: Some(ParseMode::Disabled),
                        ..photo(id("photo"))
                    }
                    .into(),
                ])
                .await,
            ),
            "group_videos" => group_ids(
                group(vec![
                    InputMediaVideo {
                        thumb: thumb(),
                        caption: Some("v".into()),
                        width: 640,
                        height: 360,
                        duration: 12.0,
                        file_name: Some("renamed.mp4".into()),
                        supports_streaming: false,
                        has_spoiler: true,
                        ..video(p("clip.mkv"))
                    }
                    .into(),
                    video(p("clip2.mp4")).into(),
                    InputMediaVideo {
                        thumb: thumb(),
                        duration: 3.0,
                        ..video(mem("mem.mp4"))
                    }
                    .into(),
                ])
                .await,
            ),
            "group_video_url_file_id" => group_ids(
                group(vec![
                    InputMediaVideo {
                        has_spoiler: true,
                        ..video(url("https://example.com/v.mp4"))
                    }
                    .into(),
                    video(id("video")).into(),
                ])
                .await,
            ),
            "group_audios" => group_ids(
                group(vec![
                    InputMediaAudio {
                        thumb: thumb(),
                        duration: 200,
                        performer: "P".into(),
                        title: "T".into(),
                        file_name: Some("s.mp3".into()),
                        ..audio(p("song.mp3"))
                    }
                    .into(),
                    audio(p("noext")).into(),
                    audio(mem("mem.ogg")).into(),
                    audio(url("https://example.com/a.mp3")).into(),
                    audio(id("audio")).into(),
                ])
                .await,
            ),
            "group_documents" => group_ids(
                group(vec![
                    InputMediaDocument {
                        thumb: thumb(),
                        caption: Some("d".into()),
                        file_name: Some("renamed.zip".into()),
                        ..document(p("report.pdf"))
                    }
                    .into(),
                    document(p("data.unknownext")).into(),
                    document(mem("mem.txt")).into(),
                    document(url("https://example.com/a.pdf")).into(),
                    document(id("document")).into(),
                ])
                .await,
            ),
            "group_live_photos" => group_ids(
                group(vec![
                    InputMediaPhoto {
                        live_video: Some(p("live.mp4")),
                        ..photo(p("photo.jpg"))
                    }
                    .into(),
                    InputMediaPhoto {
                        live_video: Some(id("video")),
                        ..photo(id("photo"))
                    }
                    .into(),
                    InputMediaPhoto {
                        live_video: Some(url("https://example.com/l.mp4")),
                        ..photo(url("https://example.com/a.jpg"))
                    }
                    .into(),
                ])
                .await,
            ),
            "edit_photo_upload" => {
                let options = EditMessageMediaOptions {
                    reply_markup: Some(keyboard()),
                    invert_media: true,
                    ..Default::default()
                };
                let media = InputMediaPhoto {
                    caption: Some("new **c**".into()),
                    has_spoiler: true,
                    ..photo(p("photo.jpg"))
                };
                edit_id(client.edit_message_media("me", 5, media, options).await)
            }
            "edit_photo_url" => edit_id(
                edit(
                    InputMediaPhoto {
                        has_spoiler: true,
                        ..photo(url("https://example.com/a.jpg"))
                    }
                    .into(),
                )
                .await,
            ),
            "edit_photo_file_id_keep_caption" => edit_id(
                edit(
                    InputMediaPhoto {
                        caption: None,
                        ..photo(id("photo"))
                    }
                    .into(),
                )
                .await,
            ),
            "edit_photo_live" => edit_id(
                edit(
                    InputMediaPhoto {
                        live_video: Some(p("live.mp4")),
                        has_spoiler: true,
                        ..photo(url("https://example.com/a.jpg"))
                    }
                    .into(),
                )
                .await,
            ),
            "edit_video_upload" => {
                let options = EditMessageMediaOptions {
                    file_name: Some("renamed.mp4".into()),
                    ..Default::default()
                };
                let media = InputMediaVideo {
                    thumb: thumb(),
                    width: 640,
                    height: 360,
                    duration: 12.0,
                    supports_streaming: false,
                    has_spoiler: true,
                    ..video(p("clip.mkv"))
                };
                edit_id(client.edit_message_media("me", 5, media, options).await)
            }
            "edit_video_defaults" => edit_id(edit(video(p("clip2.mp4")).into()).await),
            "edit_video_url" => edit_id(
                edit(
                    InputMediaVideo {
                        has_spoiler: true,
                        ..video(url("https://example.com/v.mp4"))
                    }
                    .into(),
                )
                .await,
            ),
            "edit_video_file_id" => edit_id(edit(video(id("video")).into()).await),
            "edit_audio_upload" => edit_id(
                edit(
                    InputMediaAudio {
                        thumb: thumb(),
                        duration: 200,
                        performer: "P".into(),
                        title: "T".into(),
                        ..audio(p("song.mp3"))
                    }
                    .into(),
                )
                .await,
            ),
            "edit_audio_noext" => edit_id(edit(audio(p("noext")).into()).await),
            "edit_audio_url" => edit_id(edit(audio(url("https://example.com/a.mp3")).into()).await),
            "edit_audio_file_id" => edit_id(edit(audio(id("audio")).into()).await),
            "edit_animation_upload" => edit_id(
                edit(
                    InputMediaAnimation {
                        thumb: thumb(),
                        width: 10,
                        height: 20,
                        duration: 3.0,
                        has_spoiler: true,
                        caption: Some("g".into()),
                        ..animation(p("anim.gif"))
                    }
                    .into(),
                )
                .await,
            ),
            "edit_animation_url" => edit_id(
                edit(
                    InputMediaAnimation {
                        has_spoiler: true,
                        ..animation(url("https://example.com/g.mp4"))
                    }
                    .into(),
                )
                .await,
            ),
            "edit_animation_file_id" => edit_id(edit(animation(id("animation")).into()).await),
            "edit_document_upload" => {
                let options = EditMessageMediaOptions {
                    file_name: Some("renamed.zip".into()),
                    ..Default::default()
                };
                let media = InputMediaDocument {
                    thumb: thumb(),
                    ..document(p("report.pdf"))
                };
                edit_id(client.edit_message_media("me", 5, media, options).await)
            }
            "edit_document_unknown" => edit_id(edit(document(p("data.unknownext")).into()).await),
            "edit_document_url" => {
                edit_id(edit(document(url("https://example.com/a.pdf")).into()).await)
            }
            "edit_document_file_id" => edit_id(edit(document(id("document")).into()).await),
            "edit_caption" => {
                let options = SendOptions {
                    invert_media: true,
                    reply_markup: Some(ReplyMarkup::InlineKeyboard(keyboard())),
                    ..SendOptions::default()
                };
                edit_id(client.edit_message_caption("me", 5, "**c**", options).await)
            }
            "edit_caption_entities" => {
                let options = SendOptions {
                    entities: Some(vec![MessageEntity::new(MessageEntityType::Italic, 0, 5)]),
                    ..SendOptions::default()
                };
                edit_id(client.edit_message_caption("me", 5, "plain", options).await)
            }
            "photo_live_file_ids" => {
                let options = SendMediaOptions {
                    has_spoiler: true,
                    caption: Some("c".into()),
                    live_video: Some(id("video")),
                    ..SendMediaOptions::default()
                };
                let r = client.send_photo("me", id("photo"), options).await;
                Outcome::Send(r.unwrap().id)
            }
            "photo_live_upload" => {
                let options = SendMediaOptions {
                    ttl_seconds: Some(10),
                    live_video: Some(p("live.mp4")),
                    ..SendMediaOptions::default()
                };
                let r = client.send_photo("me", p("photo.jpg"), options).await;
                Outcome::Send(r.unwrap().id)
            }
            "photo_live_url" => {
                let options = SendMediaOptions {
                    ttl_seconds: Some(10),
                    live_video: Some(url("https://example.com/l.mp4")),
                    ..SendMediaOptions::default()
                };
                let photo = url("https://example.com/a.jpg");
                Outcome::Send(client.send_photo("me", photo, options).await.unwrap().id)
            }
            "photo_live_bytes" => {
                let options = SendMediaOptions {
                    view_once: true,
                    live_video: Some(mem("mem.mov")),
                    ..SendMediaOptions::default()
                };
                let r = client.send_photo("me", mem("mem.jpg"), options).await;
                Outcome::Send(r.unwrap().id)
            }
            "cached_live" => {
                let options = SendMediaOptions {
                    has_spoiler: true,
                    live_video: Some(id("video")),
                    ..SendMediaOptions::default()
                };
                let file_id = v["file_ids"]["photo"].as_str().unwrap();
                let r = client.send_cached_media("me", file_id, options).await;
                Outcome::Send(r.unwrap().id)
            }
            "video_cover_path" => {
                let options = SendMediaOptions {
                    cover: Some(p("cover.jpg")),
                    start_timestamp: Some(5),
                    thumb: thumb(),
                    ..SendMediaOptions::default()
                };
                let attributes = VideoAttributes {
                    duration: 4.0,
                    ..VideoAttributes::default()
                };
                let r = client
                    .send_video("me", p("clip.mkv"), attributes, options)
                    .await;
                Outcome::Send(r.unwrap().id)
            }
            "video_cover_url" => {
                let options = SendMediaOptions {
                    cover: Some(url("https://example.com/c.jpg")),
                    has_spoiler: true,
                    start_timestamp: Some(1),
                    ..SendMediaOptions::default()
                };
                let video = url("https://example.com/v.mp4");
                let r = client
                    .send_video("me", video, VideoAttributes::default(), options)
                    .await;
                Outcome::Send(r.unwrap().id)
            }
            "video_cover_file_id" => {
                let options = SendMediaOptions {
                    cover: Some(id("photo")),
                    ..SendMediaOptions::default()
                };
                let r = client
                    .send_video("me", p("clip2.mp4"), VideoAttributes::default(), options)
                    .await;
                Outcome::Send(r.unwrap().id)
            }
            "video_cover_bytes" => {
                let options = SendMediaOptions {
                    cover: Some(mem("c.jpg")),
                    ..SendMediaOptions::default()
                };
                let r = client
                    .send_video("me", mem("mem.mp4"), VideoAttributes::default(), options)
                    .await;
                Outcome::Send(r.unwrap().id)
            }
            "inline_photo_upload" => inline_done(
                client
                    .edit_inline_media(
                        &inline_id,
                        InputMediaPhoto {
                            caption: Some("new **c**".into()),
                            has_spoiler: true,
                            ..photo(p("photo.jpg"))
                        },
                        Some(keyboard()),
                    )
                    .await,
            ),
            "inline_photo_bytes_live" => inline_done(
                inline(
                    InputMediaPhoto {
                        live_video: Some(p("live.mp4")),
                        ..photo(mem("mem.jpg"))
                    }
                    .into(),
                )
                .await,
            ),
            "inline_photo_url" => inline_done(
                inline(
                    InputMediaPhoto {
                        has_spoiler: true,
                        caption: Some("<b>u</b>".into()),
                        parse_mode: Some(ParseMode::Html),
                        ..photo(url("https://example.com/a.jpg"))
                    }
                    .into(),
                )
                .await,
            ),
            "inline_photo_file_id" => inline_done(inline(photo(id("photo")).into()).await),
            "inline_photo_file_id_live" => inline_done(
                inline(
                    InputMediaPhoto {
                        live_video: Some(id("video")),
                        ..photo(id("photo"))
                    }
                    .into(),
                )
                .await,
            ),
            "inline_video_upload" => inline_done(
                inline(
                    InputMediaVideo {
                        thumb: thumb(),
                        width: 640,
                        height: 360,
                        duration: 12.0,
                        supports_streaming: false,
                        has_spoiler: true,
                        ..video(p("clip.mkv"))
                    }
                    .into(),
                )
                .await,
            ),
            "inline_video_bytes" => inline_done(inline(video(mem("mem.mov")).into()).await),
            "inline_video_url" => inline_done(
                inline(
                    InputMediaVideo {
                        has_spoiler: true,
                        ..video(url("https://example.com/v.mp4"))
                    }
                    .into(),
                )
                .await,
            ),
            "inline_audio_upload" => inline_done(
                inline(
                    InputMediaAudio {
                        thumb: thumb(),
                        duration: 200,
                        performer: "P".into(),
                        title: "T".into(),
                        ..audio(p("song.mp3"))
                    }
                    .into(),
                )
                .await,
            ),
            "inline_audio_url" => {
                inline_done(inline(audio(url("https://example.com/a.mp3")).into()).await)
            }
            "inline_animation_upload" => inline_done(
                inline(
                    InputMediaAnimation {
                        thumb: thumb(),
                        width: 10,
                        height: 20,
                        duration: 3.0,
                        has_spoiler: true,
                        caption: Some("g".into()),
                        ..animation(p("anim.gif"))
                    }
                    .into(),
                )
                .await,
            ),
            "inline_animation_file_id" => {
                inline_done(inline(animation(id("animation")).into()).await)
            }
            "inline_document_upload" => inline_done(
                inline(
                    InputMediaDocument {
                        thumb: thumb(),
                        ..document(p("report.pdf"))
                    }
                    .into(),
                )
                .await,
            ),
            "inline_document_bytes" => inline_done(inline(document(mem("mem.pdf")).into()).await),
            "inline_document_url" => {
                inline_done(inline(document(url("https://example.com/a.pdf")).into()).await)
            }
            "inline_text" => {
                let options = SendOptions {
                    disable_web_page_preview: true,
                    invert_media: true,
                    reply_markup: Some(ReplyMarkup::InlineKeyboard(keyboard())),
                    ..SendOptions::default()
                };
                inline_done(
                    client
                        .edit_inline_text(&inline_id, "**t** x", options)
                        .await,
                )
            }
            "inline_text_html" => {
                let options = SendOptions {
                    parse_mode: Some(ParseMode::Html),
                    ..SendOptions::default()
                };
                inline_done(
                    client
                        .edit_inline_text(&inline_id, "<b>t</b>", options)
                        .await,
                )
            }
            "inline_caption" => {
                let options = SendOptions {
                    invert_media: true,
                    ..SendOptions::default()
                };
                inline_done(
                    client
                        .edit_inline_caption(&inline_id, "**c**", options)
                        .await,
                )
            }
            "inline_reply_markup" => inline_done(
                client
                    .edit_inline_reply_markup(&inline_id, Some(keyboard()))
                    .await,
            ),
            "inline_reply_markup_removed" => {
                inline_done(client.edit_inline_reply_markup(&inline_id, None).await)
            }
            other => panic!("no Rust call for {other}"),
        };

        // The uploads, in order.
        let got_uploads: Vec<Vec<u8>> = sent::<functions::messages::UploadMedia>(&server)
            [uploads_before..]
            .iter()
            .cloned()
            .map(normalise_upload)
            .collect();
        let want_uploads: Vec<Vec<u8>> = case["uploads"]
            .as_array()
            .unwrap()
            .iter()
            .map(|u| hex::decode(u.as_str().unwrap()).unwrap())
            .collect();
        if got_uploads != want_uploads {
            let show = |l: &[Vec<u8>]| {
                l.iter()
                    .map(|b| format!("{:?}", functions::messages::UploadMedia::from_bytes(b)))
                    .collect::<Vec<_>>()
                    .join("\n  ")
            };
            panic!(
                "{name} uploads:\n got  {}\n want {}",
                show(&got_uploads),
                show(&want_uploads)
            );
        }

        // The final request.
        let want = hex::decode(case["request"].as_str().unwrap()).unwrap();
        match outcome {
            Outcome::Group(ids) => {
                let requests = sent::<functions::messages::SendMultiMedia>(&server);
                assert_eq!(requests.len(), groups_before + 1, "{name}");
                let mut got = requests.last().unwrap().clone();
                assert_eq!(
                    ids,
                    (0..got.multi_media.len() as i32)
                        .map(|i| 100 + i)
                        .collect::<Vec<_>>()
                );
                got.peer = enums::InputPeer::InputPeerSelf;
                for single in &mut got.multi_media {
                    let enums::InputSingleMedia::InputSingleMedia(s) = single;
                    assert_ne!(s.random_id, 0, "{name}");
                    s.random_id = 0;
                }
                let mut want = functions::messages::SendMultiMedia::from_bytes(&want).unwrap();
                without_empty_quote(&mut want.reply_to);
                assert_eq!(
                    got.to_bytes(),
                    want.to_bytes(),
                    "{name}:\n got  {got:?}\n want {want:?}"
                );
            }
            Outcome::Send(id) => {
                assert_eq!(id, 77, "{name}");
                let requests = sent::<functions::messages::SendMedia>(&server);
                assert_eq!(requests.len(), sends_before + 1, "{name}");
                let mut got = requests.last().unwrap().clone();
                got.peer = enums::InputPeer::InputPeerSelf;
                got.random_id = 0;
                match &mut got.media {
                    enums::InputMedia::InputMediaUploadedPhoto(m) => fixed(&mut m.file),
                    enums::InputMedia::InputMediaUploadedDocument(m) => {
                        fixed(&mut m.file);
                        if let Some(t) = &mut m.thumb {
                            fixed(t);
                        }
                    }
                    _ => {}
                }
                let mut want = functions::messages::SendMedia::from_bytes(&want).unwrap();
                without_empty_quote(&mut want.reply_to);
                assert_eq!(
                    got.to_bytes(),
                    want.to_bytes(),
                    "{name}:\n got  {got:?}\n want {want:?}"
                );
            }
            Outcome::Inline(done) => {
                assert!(done, "{name}");
                let requests = sent::<functions::messages::EditInlineBotMessage>(&server);
                assert_eq!(requests.len(), inline_before + 1, "{name}");
                let got = requests.last().unwrap().clone();
                let want = functions::messages::EditInlineBotMessage::from_bytes(&want).unwrap();
                assert_eq!(
                    got.to_bytes(),
                    want.to_bytes(),
                    "{name}:\n got  {got:?}\n want {want:?}"
                );
            }
            Outcome::Edit(id) => {
                assert_eq!(id, 5, "{name}");
                let requests = sent::<functions::messages::EditMessage>(&server);
                assert_eq!(requests.len(), edits_before + 1, "{name}");
                let mut got = requests.last().unwrap().clone();
                got.peer = enums::InputPeer::InputPeerSelf;
                let want = functions::messages::EditMessage::from_bytes(&want).unwrap();
                assert_eq!(
                    got.to_bytes(),
                    want.to_bytes(),
                    "{name}:\n got  {got:?}\n want {want:?}"
                );
            }
        }
        checked += 1;
    }
    assert_eq!(checked, 57);
    client.stop().await;
}

fn uploaded_document(q: &functions::messages::UploadMedia) -> &types::InputMediaUploadedDocument {
    match &q.media {
        enums::InputMedia::InputMediaUploadedDocument(d) => d,
        other => panic!("not an uploaded document: {other:?}"),
    }
}

fn file_name_of(d: &types::InputMediaUploadedDocument) -> Option<String> {
    d.attributes.iter().find_map(|a| match a {
        enums::DocumentAttribute::DocumentAttributeFilename(f) => Some(f.file_name.clone()),
        _ => None,
    })
}

fn single_media(q: &functions::messages::SendMultiMedia, i: usize) -> &enums::InputMedia {
    let enums::InputSingleMedia::InputSingleMedia(s) = &q.multi_media[i];
    &s.media
}

/// D54: where pyrofork crashes or drops what was asked.
#[tokio::test]
async fn deviations_from_pyrofork() {
    let (client, server, dir, _) = setup("input-media-deviations").await;
    std::fs::write(dir.0.join("anim.gif"), b"x").unwrap();
    let v = vectors();
    let ids = |k: &str| v["file_ids"][k].as_str().unwrap().to_string();
    let video_id = ids("video");
    let as_kind = |file_type| {
        pyrorust::file_id::FileId {
            file_type,
            ..pyrorust::file_id::FileId::decode(&video_id).unwrap()
        }
        .encode()
    };
    let animation_id = as_kind(pyrorust::file_id::FileType::Animation);
    let document_id = as_kind(pyrorust::file_id::FileType::Document);

    // An animation from a path in an album (pyrofork: AttributeError), and
    // animation and video file ids for album animations (pyrofork: video
    // only), with the spoiler kept (pyrofork drops it for file ids).
    let media = vec![
        InputMediaAnimation {
            width: 10,
            ..InputMediaAnimation::new(InputFile::Path(dir.0.join("anim.gif")))
        }
        .into(),
        InputMediaAnimation {
            has_spoiler: true,
            ..InputMediaAnimation::new(InputFile::FileId(animation_id.clone()))
        }
        .into(),
        InputMediaAnimation::new(InputFile::FileId(video_id.clone())).into(),
    ];
    let sent_messages = client
        .send_media_group("me", media, SendMediaGroupOptions::default())
        .await
        .unwrap();
    assert_eq!(sent_messages.len(), 3);
    let uploads = sent::<functions::messages::UploadMedia>(&server);
    let d = uploaded_document(uploads.last().unwrap());
    assert!(d.nosound_video);
    assert_eq!(d.mime_type, "image/gif");
    assert_eq!(file_name_of(d).as_deref(), Some("anim.gif"));
    assert!(d
        .attributes
        .contains(&enums::DocumentAttribute::DocumentAttributeAnimated));
    assert!(matches!(
        &d.attributes[0],
        enums::DocumentAttribute::DocumentAttributeVideo(v) if v.supports_streaming && v.w == 10
    ));
    let group = sent::<functions::messages::SendMultiMedia>(&server)
        .pop()
        .unwrap();
    assert!(matches!(
        single_media(&group, 1),
        enums::InputMedia::InputMediaDocument(d) if d.spoiler
    ));
    assert!(matches!(
        single_media(&group, 2),
        enums::InputMedia::InputMediaDocument(d) if !d.spoiler
    ));

    // A file id of another kind is still refused.
    let wrong = vec![InputMediaAnimation::new(InputFile::FileId(document_id)).into()];
    let error = client
        .send_media_group("me", wrong, SendMediaGroupOptions::default())
        .await
        .unwrap_err();
    assert!(
        matches!(error, ClientError::InvalidArgument(_)),
        "{error:?}"
    );

    // Edits upload bytes under their name (pyrofork: TypeError in
    // os.path.basename) and use the media's file_name when the option is
    // not given (pyrofork ignores it).
    let media = InputMediaVideo {
        file_name: Some("named.mp4".into()),
        ..InputMediaVideo::new(InputFile::Bytes {
            data: b"x".to_vec(),
            name: "mem.webm".into(),
        })
    };
    client
        .edit_message_media("me", 5, media, EditMessageMediaOptions::default())
        .await
        .unwrap();
    let uploads = sent::<functions::messages::UploadMedia>(&server);
    let d = uploaded_document(uploads.last().unwrap());
    assert_eq!(d.mime_type, "video/webm");
    assert_eq!(file_name_of(d).as_deref(), Some("named.mp4"));
    assert!(!d.nosound_video);

    // The spoiler of a photo file id is kept in edits too, and a file id of
    // another kind is refused.
    let media = InputMediaPhoto {
        has_spoiler: true,
        ..InputMediaPhoto::new(InputFile::FileId(ids("photo")))
    };
    client
        .edit_message_media("me", 5, media, EditMessageMediaOptions::default())
        .await
        .unwrap();
    let edit = sent::<functions::messages::EditMessage>(&server)
        .pop()
        .unwrap();
    assert!(matches!(
        edit.media,
        Some(enums::InputMedia::InputMediaPhoto(p)) if p.spoiler
    ));
    let media = InputMediaPhoto::new(InputFile::FileId(animation_id));
    let error = client
        .edit_message_media("me", 5, media, EditMessageMediaOptions::default())
        .await
        .unwrap_err();
    assert!(
        matches!(error, ClientError::InvalidArgument(_)),
        "{error:?}"
    );
    client.stop().await;
}

/// The answer of uploadMedia must be the media uploaded.
#[tokio::test]
async fn unexpected_upload_answers_are_errors() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(|r: &ReceivedRequest| match r.constructor_id() {
            functions::upload::SaveFilePart::CONSTRUCTOR_ID => {
                Some(vec![Reply::Result(true.to_bytes())])
            }
            functions::messages::UploadMedia::CONSTRUCTOR_ID => Some(vec![Reply::Result(
                enums::MessageMedia::MessageMediaEmpty.to_bytes(),
            )]),
            _ => None,
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("input-media-bad-upload");
    let client = started(&server, &dir).await;
    let photo = InputMediaPhoto::new(InputFile::Bytes {
        data: b"x".to_vec(),
        name: "p.jpg".into(),
    });
    let error = client
        .send_media_group("me", vec![photo.into()], SendMediaGroupOptions::default())
        .await
        .unwrap_err();
    assert!(
        matches!(error, ClientError::UnexpectedAnswer(_)),
        "{error:?}"
    );
    assert!(sent::<functions::messages::SendMultiMedia>(&server).is_empty());
    client.stop().await;
}

/// pyrofork test_live_video_must_be_a_video and
/// test_send_cached_media_live_video_needs_a_photo: nothing is sent.
#[tokio::test]
async fn live_videos_must_be_videos_of_photos() {
    let (client, server, _dir, _) = setup("input-media-live-checks").await;
    let v = vectors();
    let ids = |k: &str| v["file_ids"][k].as_str().unwrap().to_string();
    let live = |k: &str| SendMediaOptions {
        live_video: Some(InputFile::FileId(ids(k))),
        ..SendMediaOptions::default()
    };
    let photo = || InputFile::FileId(ids("photo"));
    let error = client
        .send_photo("me", photo(), live("audio"))
        .await
        .unwrap_err();
    assert!(
        matches!(error, ClientError::InvalidArgument(_)),
        "{error:?}"
    );
    let error = client
        .send_cached_media("me", &ids("video"), live("video"))
        .await
        .unwrap_err();
    assert!(
        matches!(error, ClientError::InvalidArgument(_)),
        "{error:?}"
    );
    let album = vec![InputMediaPhoto {
        live_video: Some(InputFile::FileId(ids("document"))),
        ..InputMediaPhoto::new(photo())
    }
    .into()];
    let error = client
        .send_media_group("me", album, SendMediaGroupOptions::default())
        .await
        .unwrap_err();
    assert!(
        matches!(error, ClientError::InvalidArgument(_)),
        "{error:?}"
    );
    assert!(sent::<functions::messages::SendMedia>(&server).is_empty());
    assert!(sent::<functions::messages::SendMultiMedia>(&server).is_empty());
    assert!(sent::<functions::messages::UploadMedia>(&server).is_empty());
    client.stop().await;
}

/// D55: pyrofork uploads the cover of a video sent by file id, then leaves it
/// out of the request; nothing is uploaded here, and the request is the same.
#[tokio::test]
async fn covers_of_file_id_videos_are_not_uploaded() {
    let (client, server, dir, _) = setup("input-media-cover-file-id").await;
    std::fs::write(dir.0.join("cover.jpg"), b"x").unwrap();
    let v = vectors();
    let video = InputFile::FileId(v["file_ids"]["video"].as_str().unwrap().to_string());
    let options = SendMediaOptions {
        cover: Some(InputFile::Path(dir.0.join("cover.jpg"))),
        ..SendMediaOptions::default()
    };
    client
        .send_video("me", video, VideoAttributes::default(), options)
        .await
        .unwrap();
    assert!(sent::<functions::messages::UploadMedia>(&server).is_empty());
    let request = sent::<functions::messages::SendMedia>(&server)
        .pop()
        .unwrap();
    assert!(matches!(
        request.media,
        enums::InputMedia::InputMediaDocument(d) if d.video_cover.is_none()
    ));
    client.stop().await;
}
