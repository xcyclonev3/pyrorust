//! The sticker set methods that take stickers by file id, compared byte for
//! byte with every request pyrofork makes and with what it gives or raises
//! (tests/vectors/gen_sticker_vectors.py). The fake server gives pyrofork's
//! answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::file_id::{FileId, FileLocation, FileType};
use pyrorust::types::{MaskPoint, MaskPosition, Sticker, StickerSet};
use pyrorust::ClientError;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const CHANNEL: i64 = -1_000_000_000_400;
const REQUESTS: [u32; 8] = [
    functions::messages::GetStickerSet::CONSTRUCTOR_ID,
    functions::stickers::DeleteStickerSet::CONSTRUCTOR_ID,
    functions::channels::SetStickers::CONSTRUCTOR_ID,
    functions::stickers::RenameStickerSet::CONSTRUCTOR_ID,
    functions::stickers::ChangeSticker::CONSTRUCTOR_ID,
    functions::stickers::ChangeStickerPosition::CONSTRUCTOR_ID,
    functions::stickers::RemoveStickerFromSet::CONSTRUCTOR_ID,
    functions::stickers::SetStickerSetThumb::CONSTRUCTOR_ID,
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

fn sticker(s: &Sticker) -> Value {
    json!([
        s.info.file_id,
        s.info.file_unique_id,
        s.width,
        s.height,
        s.is_animated,
        s.is_video,
        s.emoji,
        s.custom_emoji_id,
        s.needs_repainting,
        s.file_name,
        s.info.file_size,
        s.info.mime_type,
    ])
}

fn described<T>(r: Result<T, ClientError>, describe: impl FnOnce(T) -> Value) -> Value {
    match r {
        Ok(v) => describe(v),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => match e.rpc() {
            Some(rpc) => json!({"error": rpc.message}),
            None => panic!("unexpected error {e:?}"),
        },
    }
}

fn set(r: Result<StickerSet, ClientError>) -> Value {
    described(
        r,
        |s| json!({"set": [s.id, s.title, s.short_name, s.count, s.masks, s.emojis]}),
    )
}

fn value(r: Result<bool, ClientError>) -> Value {
    described(r, |v| json!({"value": v}))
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
                    let (code, id) = error.split_once(':').unwrap();
                    Reply::Error(code.parse().unwrap(), id.to_string())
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
    let dir = WorkDir::new("stickers-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(8, "Bob", None, false)], &[supergroup()])
        .unwrap();
    let sticker_id = file_id(FileType::Sticker, 300, 900, b"fr");
    let document_id = file_id(FileType::Document, 301, 903, b"");
    // A photo's file id, from pyrofork.
    let photo_id = "AgACAgIAAwJmcgABLgEABooDAA4BAAMCAAN4AAceBA";
    let mask = MaskPosition {
        point: MaskPoint::Eyes,
        x_shift: 0.5,
        y_shift: -1.0,
        scale: 2.0,
    };
    let none: [&str; 0] = [];
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_stickers.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 28);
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
            "get set" => set(client.get_sticker_set("set70").await),
            "get set masks" => set(client.get_sticker_set("set71").await),
            "get set emojis" => set(client.get_sticker_set("set72").await),
            "error" => set(client.get_sticker_set("gone").await),
            "delete set" | "delete set false" => value(client.delete_sticker_set("set70").await),
            "icon stickers" => described(
                client.get_forum_topic_icon_stickers().await,
                |s| json!({"stickers": s.iter().map(sticker).collect::<Vec<_>>()}),
            ),
            "chat set" => value(client.set_chat_sticker_set(CHANNEL, "set70").await),
            "chat set not supergroup" => value(client.set_chat_sticker_set(8, "set70").await),
            "delete chat set" => value(client.delete_chat_sticker_set(CHANNEL).await),
            "delete chat set not supergroup" => value(client.delete_chat_sticker_set(8).await),
            "title" => set(client.set_sticker_set_title("set70", "New title").await),
            "emoji list" => set(client
                .set_sticker_emoji_list(&sticker_id, &["😀", "👍"])
                .await),
            "emoji list document" => {
                set(client.set_sticker_emoji_list(&document_id, &["😀"]).await)
            }
            "emoji list empty" => set(client.set_sticker_emoji_list(&sticker_id, &none).await),
            "emoji list empty strings" => {
                set(client.set_sticker_emoji_list(&sticker_id, &["", ""]).await)
            }
            "emoji list photo" => set(client.set_sticker_emoji_list(photo_id, &["😀"]).await),
            "emoji list bad id" => set(client.set_sticker_emoji_list("nope", &["😀"]).await),
            "keywords" => set(client
                .set_sticker_keywords(&sticker_id, &["a,b", "c\nd", "e"])
                .await),
            "keywords none" => set(client.set_sticker_keywords(&sticker_id, &none).await),
            "position" => set(client.set_sticker_position_in_set(&sticker_id, 3).await),
            "position zero" => set(client.set_sticker_position_in_set(&sticker_id, 0).await),
            "position negative" => set(client.set_sticker_position_in_set(&sticker_id, -1).await),
            "delete from set" => set(client.delete_sticker_from_set(&sticker_id).await),
            "custom emoji thumb" => set(client
                .set_custom_emoji_sticker_set_thumbnail("set72", Some(77))
                .await),
            "custom emoji thumb none" => set(client
                .set_custom_emoji_sticker_set_thumbnail("set72", None)
                .await),
            "mask position" => set(client
                .set_sticker_mask_position(&sticker_id, Some(&mask))
                .await),
            "mask position none" => set(client.set_sticker_mask_position(&sticker_id, None).await),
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
            .map(|r| hex::encode(&r.body))
            .collect();
        assert_eq!(
            requests,
            case["requests"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r.as_str().unwrap())
                .collect::<Vec<_>>(),
            "{name}"
        );
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }

    // "Not modified" has no set to give (pyrofork: AttributeError).
    *queue.lock().unwrap() = VecDeque::from([hex::encode(
        enums::messages::StickerSet::StickerSetNotModified.to_bytes(),
    )]);
    assert!(matches!(
        client.get_sticker_set("set70").await,
        Err(ClientError::UnexpectedAnswer(_))
    ));
}

#[test]
fn mask_positions_read_as_pyrofork() {
    let coords = |n| {
        enums::MaskCoords::from(types::MaskCoords {
            n,
            x: 0.25,
            y: -0.5,
            zoom: 1.5,
        })
    };
    let points = [
        MaskPoint::Forehead,
        MaskPoint::Eyes,
        MaskPoint::Mouth,
        MaskPoint::Chin,
    ];
    for (n, point) in (0..).zip(points) {
        let mask = MaskPosition::from_raw(&coords(n)).unwrap();
        assert_eq!(
            mask,
            MaskPosition {
                point,
                x_shift: 0.25,
                y_shift: -0.5,
                scale: 1.5,
            }
        );
        assert_eq!(mask.to_raw(), coords(n));
    }
    // A part of the face this version doesn't know.
    assert_eq!(MaskPosition::from_raw(&coords(4)), None);
    assert_eq!(MaskPosition::from_raw(&coords(-1)), None);
}

#[test]
fn stickers_have_their_custom_emoji_id_and_mask_position() {
    let document = |attribute: enums::DocumentAttribute| types::Document {
        id: 77,
        access_hash: 1,
        file_reference: Vec::new(),
        date: 1,
        mime_type: "image/webp".into(),
        size: 1,
        thumbs: None,
        video_thumbs: None,
        dc_id: 2,
        attributes: vec![attribute],
    };
    let custom = Sticker::from_document(&document(
        types::DocumentAttributeCustomEmoji {
            free: false,
            text_color: false,
            alt: "🙂".into(),
            stickerset: enums::InputStickerSet::InputStickerSetEmpty,
        }
        .into(),
    ))
    .unwrap();
    assert_eq!(
        (custom.custom_emoji_id, custom.mask_position),
        (Some(77), None)
    );
    let coords = |n| {
        Some(
            types::MaskCoords {
                n,
                x: 0.5,
                y: -0.5,
                zoom: 1.5,
            }
            .into(),
        )
    };
    let mask = |n| {
        Sticker::from_document(&document(
            types::DocumentAttributeSticker {
                mask: true,
                alt: "😷".into(),
                stickerset: enums::InputStickerSet::InputStickerSetEmpty,
                mask_coords: coords(n),
            }
            .into(),
        ))
        .unwrap()
    };
    let masked = mask(2);
    assert_eq!(masked.custom_emoji_id, None);
    assert_eq!(
        masked.mask_position,
        Some(MaskPosition {
            point: MaskPoint::Mouth,
            x_shift: 0.5,
            y_shift: -0.5,
            scale: 1.5,
        })
    );
    // A part of the face this version doesn't know.
    assert_eq!(mask(9).mask_position, None);
}
