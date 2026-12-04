//! Sends and edits through a business connection (pyrofork's
//! `business_connection_id` of send_message, send_photo, ..., send_media_group,
//! edit_message_text / caption / media), compared byte for byte with every
//! request pyrofork makes (tests/vectors/gen_business_vectors.py): the
//! uploads of `utils.get_business_media` and of live videos, then the
//! invokeWithBusinessConnection around the send or edit.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use pyrorust::types::{InputMedia, InputMediaPhoto, InputMediaVideo, Message};
use pyrorust::{
    ClientError, ContactAttributes, DocumentAttributes, EditMessageMediaOptions, InputFile,
    LocationAttributes, SendMediaGroupOptions, SendMediaOptions, SendOptions, StickerAttributes,
    VenueAttributes, VideoAttributes,
};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

use common::{peer_user, raw_message, responder, started, updates, WorkDir, USER_ID};

const WRAP: u32 =
    functions::InvokeWithBusinessConnection::<functions::help::GetConfig>::CONSTRUCTOR_ID;
const UPLOAD: u32 = functions::messages::UploadMedia::CONSTRUCTOR_ID;
const READ: u32 = functions::account::GetBotBusinessConnection::CONSTRUCTOR_ID;

fn vectors() -> serde_json::Value {
    serde_json::from_str(include_str!("vectors/pyrofork_business.json")).unwrap()
}

/// The connection id and the query of an invokeWithBusinessConnection.
fn unwrap(body: &[u8]) -> Option<(String, &[u8])> {
    if u32::from_le_bytes(body[..4].try_into().unwrap()) != WRAP {
        return None;
    }
    let (len, head) = match body[4] {
        254 => (
            u32::from_le_bytes([body[5], body[6], body[7], 0]) as usize,
            4,
        ),
        n => (n as usize, 1),
    };
    let start = 4 + head;
    let connection = String::from_utf8(body[start..start + len].to_vec()).unwrap();
    let end = 4 + (head + len).div_ceil(4) * 4;
    Some((connection, &body[end..]))
}

fn query_id(query: &[u8]) -> u32 {
    u32::from_le_bytes(query[..4].try_into().unwrap())
}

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

fn business_message(id: i32) -> enums::Update {
    types::UpdateBotNewBusinessMessage {
        connection_id: "bc1".into(),
        message: raw_message(id, peer_user(USER_ID), "", true),
        reply_to_message: None,
        qts: 1,
    }
    .into()
}

async fn setup(name: &str) -> (pyrorust::Client, FakeServer, WorkDir, Arc<AtomicI64>) {
    let uploads = Arc::new(AtomicI64::new(0));
    let n = uploads.clone();
    let serve = responder(move |r: &ReceivedRequest| match r.constructor_id() {
        functions::upload::SaveFilePart::CONSTRUCTOR_ID => {
            Some(vec![Reply::Result(true.to_bytes())])
        }
        READ => {
            let connection = types::BotBusinessConnection {
                disabled: false,
                connection_id: "bc1".into(),
                user_id: USER_ID,
                dc_id: 2,
                date: common::DATE,
                rights: None,
            };
            let update: enums::Update = types::UpdateBotBusinessConnect {
                connection: connection.into(),
                qts: 1,
            }
            .into();
            Some(vec![Reply::Result(
                updates(vec![update], vec![]).to_bytes(),
            )])
        }
        UPLOAD => {
            let q = functions::messages::UploadMedia::from_bytes(&r.body).unwrap();
            let photo = matches!(
                q.media,
                enums::InputMedia::InputMediaUploadedPhoto(_)
                    | enums::InputMedia::InputMediaPhotoExternal(_)
            );
            let n = n.fetch_add(1, Ordering::SeqCst) + 1;
            Some(vec![Reply::Result(uploaded(n, photo).to_bytes())])
        }
        WRAP => {
            let (_, query) = unwrap(&r.body).unwrap();
            let list = match query_id(query) {
                functions::messages::EditMessage::CONSTRUCTOR_ID => {
                    vec![types::UpdateEditMessage {
                        message: raw_message(5, peer_user(USER_ID), "", true),
                        pts: 2,
                        pts_count: 1,
                    }
                    .into()]
                }
                functions::messages::SendMultiMedia::CONSTRUCTOR_ID => {
                    let q = functions::messages::SendMultiMedia::from_bytes(query).unwrap();
                    (0..q.multi_media.len())
                        .map(|i| business_message(100 + i as i32))
                        .collect()
                }
                _ => vec![business_message(77)],
            };
            Some(vec![Reply::Result(updates(list, vec![]).to_bytes())])
        }
        _ => None,
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new(name);
    let client = started(&server, &dir).await;
    (client, server, dir, uploads)
}

/// The generator's fixed upload of a file name.
fn fixed(file: &mut enums::InputFile) {
    let name = match file {
        enums::InputFile::InputFile(f) => f.name.clone(),
        enums::InputFile::InputFileBig(f) => f.name.clone(),
        enums::InputFile::InputFileStoryDocument(_) => panic!("story document"),
    };
    let id = match name.as_str() {
        "thumb.jpg" => 2,
        "live.mp4" => 3,
        _ => 1,
    };
    *file = types::InputFile {
        id,
        parts: 1,
        name: "f".into(),
        md5_checksum: String::new(),
    }
    .into();
}

fn fixed_media(media: &mut enums::InputMedia) {
    match media {
        enums::InputMedia::InputMediaUploadedPhoto(m) => fixed(&mut m.file),
        enums::InputMedia::InputMediaUploadedDocument(m) => {
            fixed(&mut m.file);
            if let Some(t) = &mut m.thumb {
                fixed(t);
            }
        }
        _ => {}
    }
}

/// pyrofork replies with an empty `quote_text`; pyrorust leaves it out (D50).
fn without_empty_quote(reply_to: &mut Option<enums::InputReplyTo>) {
    if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = reply_to {
        if r.quote_text.as_deref() == Some("") {
            r.quote_text = None;
        }
    }
}

/// A request as the generator records it: peers are inputPeerSelf, random
/// ids 0, and (for pyrorust's requests, `ours`) uploads the fixed files.
fn normalise(body: &[u8], ours: bool) -> Vec<u8> {
    if let Some((connection, query)) = unwrap(body) {
        let query = normalise(query, ours);
        let mut out = WRAP.to_le_bytes().to_vec();
        out.extend(connection.to_bytes());
        out.extend(query);
        return out;
    }
    let self_peer = enums::InputPeer::InputPeerSelf;
    match query_id(body) {
        UPLOAD => {
            let mut q = functions::messages::UploadMedia::from_bytes(body).unwrap();
            q.peer = self_peer;
            if ours {
                fixed_media(&mut q.media);
            }
            q.to_bytes()
        }
        functions::messages::SendMessage::CONSTRUCTOR_ID => {
            let mut q = functions::messages::SendMessage::from_bytes(body).unwrap();
            q.peer = self_peer;
            q.random_id = 0;
            without_empty_quote(&mut q.reply_to);
            q.to_bytes()
        }
        functions::messages::SendMedia::CONSTRUCTOR_ID => {
            let mut q = functions::messages::SendMedia::from_bytes(body).unwrap();
            q.peer = self_peer;
            q.random_id = 0;
            if ours {
                fixed_media(&mut q.media);
            }
            without_empty_quote(&mut q.reply_to);
            q.to_bytes()
        }
        functions::messages::SendMultiMedia::CONSTRUCTOR_ID => {
            let mut q = functions::messages::SendMultiMedia::from_bytes(body).unwrap();
            q.peer = self_peer;
            for single in &mut q.multi_media {
                let enums::InputSingleMedia::InputSingleMedia(s) = single;
                s.random_id = 0;
            }
            without_empty_quote(&mut q.reply_to);
            q.to_bytes()
        }
        functions::messages::EditMessage::CONSTRUCTOR_ID => {
            let mut q = functions::messages::EditMessage::from_bytes(body).unwrap();
            q.peer = self_peer;
            q.to_bytes()
        }
        other => panic!("unexpected request {other:#x}"),
    }
}

/// What a case returns.
enum Outcome {
    Sent(Vec<Message>),
    Edited(i32),
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let (client, server, dir, uploads) = setup("business-sends-golden").await;
    let v = vectors();
    let bc = || Some(v["connection_id"].as_str().unwrap().to_string());
    let id = |k: &str| InputFile::FileId(v["file_ids"][k].as_str().unwrap().to_string());
    for name in ["photo.jpg", "thumb.jpg", "live.mp4", "report.pdf"] {
        std::fs::write(dir.0.join(name), b"x").unwrap();
    }
    let p = |n: &str| InputFile::Path(dir.0.join(n));
    let url = |u: &str| InputFile::Url(u.into());
    let media = || SendMediaOptions {
        business_connection_id: bc(),
        ..SendMediaOptions::default()
    };
    let text = || SendOptions {
        business_connection_id: bc(),
        ..SendOptions::default()
    };
    let one = |r: Result<Message, ClientError>| Outcome::Sent(vec![r.unwrap()]);
    let edited = |r: Result<Message, ClientError>| Outcome::Edited(r.unwrap().id);
    let mut checked = 0;
    for case in v["cases"].as_array().unwrap() {
        let name = case["case"].as_str().unwrap();
        uploads.store(0, Ordering::SeqCst);
        let before = server.requests().len();
        let outcome = match name {
            "message" => {
                let options = SendOptions {
                    reply_to_message_id: Some(3),
                    disable_notification: true,
                    ..text()
                };
                one(client.send_message("me", "**hi** there", options).await)
            }
            "edit_text" => edited(client.edit_message_text("me", 5, "new **t**", text()).await),
            "edit_caption" => edited(client.edit_message_caption("me", 5, "c", text()).await),
            "photo_upload" => {
                let options = SendMediaOptions {
                    caption: Some("x".into()),
                    has_spoiler: true,
                    ttl_seconds: Some(10),
                    ..media()
                };
                one(client.send_photo("me", p("photo.jpg"), options).await)
            }
            "photo_url" => {
                let photo = url("https://example.com/a.jpg");
                one(client.send_photo("me", photo, media()).await)
            }
            "photo_file_id" => one(client.send_photo("me", id("photo"), media()).await),
            "photo_live" => {
                let options = SendMediaOptions {
                    live_video: Some(p("live.mp4")),
                    ..media()
                };
                one(client.send_photo("me", p("photo.jpg"), options).await)
            }
            "photo_url_live" => {
                let options = SendMediaOptions {
                    live_video: Some(url("https://example.com/l.mp4")),
                    ..media()
                };
                let photo = url("https://example.com/a.jpg");
                one(client.send_photo("me", photo, options).await)
            }
            "document_upload" => {
                let options = SendMediaOptions {
                    thumb: Some(p("thumb.jpg")),
                    ..media()
                };
                let attributes = DocumentAttributes::default();
                one(client
                    .send_document("me", p("report.pdf"), attributes, options)
                    .await)
            }
            "video_url" => {
                let options = SendMediaOptions {
                    has_spoiler: true,
                    ..media()
                };
                let video = url("https://example.com/v.mp4");
                one(client
                    .send_video("me", video, VideoAttributes::default(), options)
                    .await)
            }
            "sticker_file_id" => {
                let attributes = StickerAttributes::default();
                one(client
                    .send_sticker("me", id("sticker"), attributes, media())
                    .await)
            }
            "dice" => one(client.send_dice("me", "🎯", media()).await),
            "contact" => {
                let attributes = ContactAttributes::default();
                one(client
                    .send_contact("me", "+1", "A", attributes, media())
                    .await)
            }
            "location" => {
                let attributes = LocationAttributes::default();
                one(client
                    .send_location("me", 1.5, 2.5, attributes, media())
                    .await)
            }
            "venue" => {
                let venue = VenueAttributes {
                    title: "T".into(),
                    address: "Addr".into(),
                    ..VenueAttributes::default()
                };
                one(client.send_venue("me", 1.5, 2.5, venue, media()).await)
            }
            "group" => {
                let items: Vec<InputMedia> = vec![
                    InputMediaPhoto {
                        caption: Some("a".into()),
                        ..InputMediaPhoto::new(p("photo.jpg"))
                    }
                    .into(),
                    InputMediaVideo::new(url("https://example.com/v.mp4")).into(),
                    InputMediaPhoto {
                        live_video: Some(p("live.mp4")),
                        ..InputMediaPhoto::new(id("photo"))
                    }
                    .into(),
                ];
                let options = SendMediaGroupOptions {
                    business_connection_id: bc(),
                    ..SendMediaGroupOptions::default()
                };
                Outcome::Sent(client.send_media_group("me", items, options).await.unwrap())
            }
            "edit_media" | "edit_media_live" => {
                let photo = if name == "edit_media" {
                    InputMediaPhoto {
                        caption: Some("e".into()),
                        ..InputMediaPhoto::new(p("photo.jpg"))
                    }
                } else {
                    InputMediaPhoto {
                        live_video: Some(p("live.mp4")),
                        ..InputMediaPhoto::new(id("photo"))
                    }
                };
                let options = EditMessageMediaOptions {
                    business_connection_id: bc(),
                    ..EditMessageMediaOptions::default()
                };
                edited(client.edit_message_media("me", 5, photo, options).await)
            }
            other => panic!("no Rust call for {other}"),
        };
        match outcome {
            Outcome::Sent(messages) => {
                assert!(!messages.is_empty(), "{name}");
                for m in messages {
                    assert_eq!(m.business_connection_id.as_deref(), Some("bc1"), "{name}");
                }
            }
            Outcome::Edited(id) => assert_eq!(id, 5, "{name}"),
        }
        let got: Vec<Vec<u8>> = server.requests()[before..]
            .iter()
            .filter(|r| matches!(r.constructor_id(), UPLOAD | WRAP))
            .map(|r| normalise(&r.body, true))
            .collect();
        let want: Vec<Vec<u8>> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| normalise(&hex::decode(r.as_str().unwrap()).unwrap(), false))
            .collect();
        assert_eq!(
            got.iter().map(hex::encode).collect::<Vec<_>>(),
            want.iter().map(hex::encode).collect::<Vec<_>>(),
            "{name}"
        );
        checked += 1;
    }
    assert_eq!(checked, 18);
    // Read once; on the client's own data center (no other session).
    let count = |id: u32| {
        server
            .requests()
            .iter()
            .filter(|r| r.constructor_id() == id)
            .count()
    };
    assert_eq!(count(READ), 1);
    assert_eq!(
        count(functions::auth::ExportAuthorization::CONSTRUCTOR_ID),
        0
    );
    client.stop().await;
}

/// pyrofork gives sent messages the connection even when Telegram answers
/// with a plain updateNewMessage.
#[tokio::test]
async fn sent_messages_keep_the_connection() {
    let serve = responder(move |r: &ReceivedRequest| match r.constructor_id() {
        READ => Some(vec![Reply::Error(400, "CONNECTION_ID_INVALID".into())]),
        WRAP => {
            let update: enums::Update = types::UpdateNewMessage {
                message: raw_message(10, peer_user(USER_ID), "", true),
                pts: 2,
                pts_count: 1,
            }
            .into();
            Some(vec![Reply::Result(
                updates(vec![update], vec![]).to_bytes(),
            )])
        }
        _ => None,
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("business-sends-plain");
    let client = started(&server, &dir).await;
    let bc = Some("bc9".to_string());
    let text = SendOptions {
        business_connection_id: bc.clone(),
        ..SendOptions::default()
    };
    let media = SendMediaOptions {
        business_connection_id: bc,
        ..SendMediaOptions::default()
    };
    // The connection can't be read: the client's session (CONNECTION_ID_INVALID).
    let mut sent = vec![
        client.send_message("me", "hi", text).await.unwrap(),
        client.send_dice("me", "🎯", media).await.unwrap(),
    ];
    sent.retain(|m| m.id == 10);
    assert_eq!(sent.len(), 2);
    for m in sent {
        assert_eq!(m.business_connection_id.as_deref(), Some("bc9"));
    }
    client.stop().await;
}
