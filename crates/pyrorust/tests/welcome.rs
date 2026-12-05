//! Welcome messages (pyrofork add_chat_welcome_message,
//! edit_chat_welcome_message, delete_chat_welcome_message,
//! delete_all_chat_welcome_messages and get_chat_welcome_messages),
//! compared byte for byte with every request pyrofork makes, uploads
//! included, and with what it gives (tests/vectors/gen_welcome_vectors.py).
//! The fake server gives pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::methods::media::InputFile;
use pyrorust::parser::ParseMode;
use pyrorust::types::{
    InputMedia, InputMediaAnimation, InputMediaAudio, InputMediaDocument, InputMediaPhoto,
    InputMediaVideo, InputPageBlock, InputRichMessage, MessageEntity, MessageEntityType,
    MessageMediaType, PageBlock, RichText, WelcomeMessage,
};
use pyrorust::{ClientError, WelcomeMessageOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const CHAT: i64 = -1_001_234_567_890;

/// The requests of these methods, answered from the vectors.
const REQUESTS: [u32; 6] = [
    functions::ephemeral::SendMessage::CONSTRUCTOR_ID,
    functions::ephemeral::EditMessage::CONSTRUCTOR_ID,
    functions::ephemeral::DeleteWelcomeMessage::CONSTRUCTOR_ID,
    functions::ephemeral::DeleteAllWelcomeMessages::CONSTRUCTOR_ID,
    functions::ephemeral::GetWelcomeMessages::CONSTRUCTOR_ID,
    functions::messages::UploadMedia::CONSTRUCTOR_ID,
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

/// A request as the generator records it: random ids 0 and (for
/// pyrorust's requests, `ours`) uploads replaced by the fixed files.
fn normalise(body: &[u8], ours: bool) -> Vec<u8> {
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id == functions::ephemeral::SendMessage::CONSTRUCTOR_ID {
        let mut q = functions::ephemeral::SendMessage::from_bytes(body).unwrap();
        q.random_id = 0;
        return q.to_bytes();
    }
    if ours && id == functions::messages::UploadMedia::CONSTRUCTOR_ID {
        let mut q = functions::messages::UploadMedia::from_bytes(body).unwrap();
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

/// `WebPagePreview` as pyrofork names it: `WEB_PAGE_PREVIEW`.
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

fn entities(list: &[MessageEntity]) -> Value {
    list.iter()
        .map(|e| json!([upper_snake(&format!("{:?}", e.kind)), e.offset, e.length]))
        .collect()
}

/// A welcome message as the generator describes it. pyrofork keeps the
/// entities of a caption apart; pyrorust has one list for both.
fn welcome(m: &WelcomeMessage) -> Value {
    let (text_entities, caption_entities) = if m.caption.is_some() {
        (json!([]), entities(&m.entities))
    } else {
        (entities(&m.entities), json!([]))
    };
    json!([
        m.id,
        m.text,
        text_entities,
        m.caption,
        caption_entities,
        m.media.map(|k| upper_snake(&format!("{k:?}"))),
        m.has_media_spoiler,
        m.invert_media,
        m.photo.as_ref().map(|p| p.file_id.clone()),
        m.document.as_ref().and_then(|d| d.file_name.clone()),
        m.media == Some(MessageMediaType::WebPagePreview),
        m.rich_message.as_ref().map(|r| r
            .blocks
            .iter()
            .map(|b| match b {
                PageBlock::Paragraph { .. } => "PageBlockParagraph",
                other => panic!("{other:?}"),
            })
            .collect::<Vec<_>>()),
    ])
}

fn value(r: Result<bool, ClientError>) -> Value {
    match r {
        Ok(v) => json!({"value": v}),
        Err(e) => error(e),
    }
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
    let dir = WorkDir::new("welcome-golden");
    for name in [
        "photo.jpg",
        "clip.mp4",
        "song.mp3",
        "report.pdf",
        "anim.gif",
        "thumb.jpg",
    ] {
        std::fs::write(dir.0.join(name), b"x").unwrap();
    }
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[raw_user(8, "Bob", None, false)],
            &[channel(1_234_567_890, 99)],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_welcome.json")).unwrap();
    let files = &vectors["files"];
    let photo_id = || InputFile::FileId(files["photo"].as_str().unwrap().into());
    let video_id = || InputFile::FileId(files["video"].as_str().unwrap().into());
    let f = |name: &str| InputFile::Path(dir.0.join(name));
    let rich = || {
        InputRichMessage::blocks(vec![
            InputPageBlock::Paragraph {
                text: RichText::MentionName {
                    text: Box::new("Bob".into()),
                    user_id: 8,
                },
            },
            InputPageBlock::Photo {
                photo: f("photo.jpg").into(),
                caption: None,
                has_spoiler: false,
            },
        ])
    };
    let bold = || Some(vec![MessageEntity::new(MessageEntityType::Bold, 0, 2)]);
    let text = |t: &str| WelcomeMessageOptions {
        text: Some(t.into()),
        ..WelcomeMessageOptions::default()
    };
    let media = |m: InputMedia| WelcomeMessageOptions {
        media: Some(m),
        ..WelcomeMessageOptions::default()
    };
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
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        let add = |o: WelcomeMessageOptions| {
            let client = client.clone();
            async move { value(client.add_chat_welcome_message(CHAT, o).await) }
        };
        let edit = |o: WelcomeMessageOptions| {
            let client = client.clone();
            async move { value(client.edit_chat_welcome_message(CHAT, 3, o).await) }
        };
        let got = match name {
            "text" => add(text("**hi** <i>you</i>")).await,
            "text entities" => {
                add(WelcomeMessageOptions {
                    entities: bold(),
                    invert_media: true,
                    ..text("hi you")
                })
                .await
            }
            "text plain" => {
                add(WelcomeMessageOptions {
                    parse_mode: Some(ParseMode::Disabled),
                    ..text("**x**")
                })
                .await
            }
            "empty text" => add(text("")).await,
            "photo" => {
                add(media(InputMedia::Photo(InputMediaPhoto {
                    caption: Some("<b>c</b> **d**".into()),
                    has_spoiler: true,
                    ..InputMediaPhoto::new(f("photo.jpg"))
                })))
                .await
            }
            "photo url" => {
                add(media(InputMedia::Photo(InputMediaPhoto::new(
                    InputFile::Url("https://e.org/p.jpg".into()),
                ))))
                .await
            }
            "photo id" => {
                add(media(InputMedia::Photo(InputMediaPhoto {
                    caption: Some("x".into()),
                    caption_entities: bold(),
                    parse_mode: Some(ParseMode::Html),
                    ..InputMediaPhoto::new(photo_id())
                })))
                .await
            }
            "live photo" => {
                add(media(InputMedia::Photo(InputMediaPhoto {
                    live_video: Some(f("clip.mp4")),
                    ..InputMediaPhoto::new(f("photo.jpg"))
                })))
                .await
            }
            "live photo id" => {
                add(media(InputMedia::Photo(InputMediaPhoto {
                    live_video: Some(video_id()),
                    ..InputMediaPhoto::new(photo_id())
                })))
                .await
            }
            "video" => {
                add(media(InputMedia::Video(InputMediaVideo {
                    thumb: Some(f("thumb.jpg")),
                    width: 1,
                    height: 2,
                    duration: 3.0,
                    supports_streaming: true,
                    has_spoiler: true,
                    caption: Some("v".into()),
                    ..InputMediaVideo::new(f("clip.mp4"))
                })))
                .await
            }
            "animation" => {
                add(media(InputMedia::Animation(InputMediaAnimation::new(f(
                    "anim.gif",
                )))))
                .await
            }
            "audio" => {
                add(media(InputMedia::Audio(InputMediaAudio {
                    performer: "P".into(),
                    title: "T".into(),
                    duration: 4,
                    ..InputMediaAudio::new(f("song.mp3"))
                })))
                .await
            }
            "document" => {
                add(media(InputMedia::Document(InputMediaDocument {
                    caption: Some("**d**".into()),
                    ..InputMediaDocument::new(f("report.pdf"))
                })))
                .await
            }
            "document id" => {
                add(media(InputMedia::Document(InputMediaDocument::new(
                    video_id(),
                ))))
                .await
            }
            "photo id as document" => {
                add(media(InputMedia::Document(InputMediaDocument::new(
                    photo_id(),
                ))))
                .await
            }
            "rich" => {
                add(WelcomeMessageOptions {
                    rich_message: Some(rich()),
                    invert_media: true,
                    ..WelcomeMessageOptions::default()
                })
                .await
            }
            "nothing" => add(WelcomeMessageOptions::default()).await,
            "text and rich" => {
                add(WelcomeMessageOptions {
                    rich_message: Some(rich()),
                    ..text("x")
                })
                .await
            }
            "edit text" => edit(text("**new**")).await,
            "edit photo" => {
                edit(WelcomeMessageOptions {
                    invert_media: true,
                    ..media(InputMedia::Photo(InputMediaPhoto {
                        caption: Some("c".into()),
                        ..InputMediaPhoto::new(f("photo.jpg"))
                    }))
                })
                .await
            }
            "edit rich" => {
                edit(WelcomeMessageOptions {
                    rich_message: Some(rich()),
                    ..WelcomeMessageOptions::default()
                })
                .await
            }
            "edit nothing" => edit(WelcomeMessageOptions::default()).await,
            "edit media and text" => {
                edit(WelcomeMessageOptions {
                    media: Some(InputMedia::Photo(InputMediaPhoto::new(photo_id()))),
                    ..text("x")
                })
                .await
            }
            "delete" => value(client.delete_chat_welcome_message(CHAT, 3).await),
            "delete refused" => value(client.delete_chat_welcome_message(CHAT, 4).await),
            "delete all" => value(client.delete_all_chat_welcome_messages(CHAT).await),
            "get" | "get not modified" => match client.get_chat_welcome_messages(CHAT).await {
                Ok(list) => json!({"messages": list.iter().map(welcome).collect::<Vec<_>>()}),
                Err(e) => error(e),
            },
            other => panic!("unknown case {other}"),
        };
        assert_eq!(got, want, "{name}");
        let requests: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| hex::encode(normalise(&r.body, true)))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(normalise(&hex::decode(r.as_str().unwrap()).unwrap(), false)))
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}
