//! Paid media and the payment service messages, compared byte for byte
//! with every request pyrofork makes and with what it reads
//! (tests/vectors/gen_paid_media_vectors.py). The fake server gives
//! pyrofork's answers, in order. The client is a bot, as the generator's.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod gift_json;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use pyrorust::types::{
    ExtendedMedia, InputMediaAnimation, InputMediaAudio, InputMediaPhoto, InputMediaVideo, Message,
    MessageEntity, MessageEntityType,
};
use pyrorust::{ClientError, InputFile, SendPaidMediaOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{raw_user, responder, started, WorkDir};
use gift_json::{channel, name};

const CHANNEL: i64 = -1000000000400;
const PHOTO_ID: &str = "AgACAgIAAwNyZWYLAAcMAA8BAAMCAAN4AAceBA";
const VIDEO_ID: &str = "BAACAgIAAwR2cmVmAAMVAAcWAAceBA";

const REQUESTS: [u32; 2] = [
    functions::messages::SendMedia::CONSTRUCTOR_ID,
    functions::messages::UploadMedia::CONSTRUCTOR_ID,
];

/// The random id of a sent message is 0.
fn normalise(body: &[u8]) -> Vec<u8> {
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id != functions::messages::SendMedia::CONSTRUCTOR_ID {
        return body.to_vec();
    }
    let mut q = functions::messages::SendMedia::from_bytes(body).unwrap();
    assert_ne!(q.random_id, 0);
    q.random_id = 0;
    q.to_bytes()
}

/// Every number as a float: pyrofork's durations are ints or floats.
fn floats(v: Value) -> Value {
    match v {
        Value::Number(n) => json!(n.as_f64().unwrap()),
        Value::Array(a) => Value::Array(a.into_iter().map(floats).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, floats(v))).collect()),
        other => other,
    }
}

fn extended(m: &ExtendedMedia) -> Value {
    match m {
        ExtendedMedia::Preview(p) => json!([
            "ExtendedMediaPreview",
            p.width,
            p.height,
            p.thumb.as_ref().map(hex::encode),
            p.video_duration,
        ]),
        ExtendedMedia::Photo(p) => json!([
            "Photo",
            p.file_id,
            p.width,
            p.height,
            null,
            null,
            p.ttl_seconds,
            p.live_video.as_ref().map(|v| &v.info.file_id),
        ]),
        ExtendedMedia::Video(v) => json!([
            "Video",
            v.info.file_id,
            v.width,
            v.height,
            v.duration,
            v.file_name,
            v.ttl_seconds,
            null,
        ]),
        ExtendedMedia::Animation(a) => json!([
            "Animation",
            a.info.file_id,
            a.width,
            a.height,
            a.duration,
            a.file_name,
            null,
            null,
        ]),
        other => panic!("unexpected {other:?}"),
    }
}

fn described(m: &Message) -> Value {
    let p = m.paid_media.as_deref();
    json!([
        m.id,
        m.media.map(name),
        m.caption,
        m.text,
        p.map(|p| json!([
            p.stars_amount,
            p.extended_media.iter().map(extended).collect::<Vec<_>>()
        ])),
    ])
}

fn photo(id: &str) -> InputMediaPhoto {
    InputMediaPhoto::new(InputFile::FileId(id.into()))
}

fn video(id: &str) -> InputMediaVideo {
    InputMediaVideo::new(InputFile::FileId(id.into()))
}

fn spoiler_photo(id: &str) -> InputMediaPhoto {
    InputMediaPhoto {
        has_spoiler: true,
        ..photo(id)
    }
}

fn spoiler_video(file: InputFile) -> InputMediaVideo {
    InputMediaVideo {
        has_spoiler: true,
        ..InputMediaVideo::new(file)
    }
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
            Some(answer) => Reply::Result(hex::decode(answer).unwrap()),
            // A request pyrofork doesn't make fails instead of waiting.
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("paid-media-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[raw_user(8, "Bob", Some("bob"), false)],
            &[channel(400, 4)],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_paid_media.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 11);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let options = SendPaidMediaOptions::default;
        let messages = |r: Result<Vec<Message>, ClientError>| json!({"messages": r.unwrap().iter().map(described).collect::<Vec<_>>()});
        let invalid = |r: Result<Vec<Message>, ClientError>| {
            assert!(
                matches!(r, Err(ClientError::InvalidArgument(_))),
                "{name}: {r:?}"
            );
            json!({"error": "ValueError"})
        };
        let got = match name {
            "file ids" => messages(
                client
                    .send_paid_media(
                        CHANNEL,
                        25,
                        vec![photo(PHOTO_ID).into(), video(VIDEO_ID).into()],
                        options(),
                    )
                    .await,
            ),
            "everything" => messages(
                client
                    .send_paid_media(
                        CHANNEL,
                        50,
                        vec![
                            spoiler_photo(PHOTO_ID).into(),
                            spoiler_video(InputFile::FileId(VIDEO_ID.into())).into(),
                        ],
                        SendPaidMediaOptions {
                            caption: "**Look**".into(),
                            disable_notification: true,
                            protect_content: true,
                            invert_media: true,
                            payload: Some("p1".into()),
                            ..options()
                        },
                    )
                    .await,
            ),
            "scheduled" => messages(
                client
                    .send_paid_media(
                        CHANNEL,
                        1,
                        vec![photo(PHOTO_ID).into()],
                        SendPaidMediaOptions {
                            caption: "Look".into(),
                            schedule_date: Some(1_700_000_060),
                            ..options()
                        },
                    )
                    .await,
            ),
            "entities" => messages(
                client
                    .send_paid_media(
                        8,
                        1,
                        vec![photo(PHOTO_ID).into()],
                        SendPaidMediaOptions {
                            caption: "Look".into(),
                            caption_entities: Some(vec![MessageEntity::new(
                                MessageEntityType::Italic,
                                0,
                                4,
                            )]),
                            ..options()
                        },
                    )
                    .await,
            ),
            "urls" => messages(
                client
                    .send_paid_media(
                        CHANNEL,
                        3,
                        vec![
                            InputMediaPhoto::new(InputFile::Url(
                                "https://example.com/p.jpg".into(),
                            ))
                            .into(),
                            spoiler_video(InputFile::Url("https://example.com/v.mp4".into()))
                                .into(),
                        ],
                        options(),
                    )
                    .await,
            ),
            "no message" => messages(
                client
                    .send_paid_media(CHANNEL, 3, vec![photo(PHOTO_ID).into()], options())
                    .await,
            ),
            "wrong file id" => invalid(
                client
                    .send_paid_media(CHANNEL, 3, vec![photo(VIDEO_ID).into()], options())
                    .await,
            ),
            "live photo" => messages(
                client
                    .send_paid_media(
                        CHANNEL,
                        3,
                        vec![InputMediaPhoto {
                            live_video: Some(InputFile::FileId(VIDEO_ID.into())),
                            ..photo(PHOTO_ID)
                        }
                        .into()],
                        options(),
                    )
                    .await,
            ),
            "animation" => messages(
                client
                    .send_paid_media(
                        CHANNEL,
                        3,
                        vec![InputMediaAnimation::new(InputFile::FileId(VIDEO_ID.into())).into()],
                        options(),
                    )
                    .await,
            ),
            "video wrong file id" => invalid(
                client
                    .send_paid_media(CHANNEL, 3, vec![video(PHOTO_ID).into()], options())
                    .await,
            ),
            "audio" => invalid(
                client
                    .send_paid_media(
                        CHANNEL,
                        3,
                        vec![InputMediaAudio::new(InputFile::FileId(VIDEO_ID.into())).into()],
                        options(),
                    )
                    .await,
            ),
            other => panic!("unknown case {other}"),
        };
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(floats(got), floats(want), "{name}");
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
}

/// pyrofork's payloads: a string when UTF-8, else bytes.
fn payload(p: Option<&Vec<u8>>) -> Value {
    match p {
        None => Value::Null,
        Some(p) => match std::str::from_utf8(p) {
            Ok("") => Value::Null,
            Ok(s) => json!(["str", s]),
            Err(_) => json!(["bytes", hex::encode(p)]),
        },
    }
}

#[test]
fn messages_match_pyrofork() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_paid_media.json")).unwrap();
    let users: HashMap<i64, enums::User> = [(8, raw_user(8, "Bob", Some("bob"), false))].into();
    let chats: HashMap<i64, enums::Chat> = [(400, channel(400, 4))].into();
    let messages = vectors["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 12);
    for case in messages {
        let raw =
            enums::Message::from_bytes(&hex::decode(case["message"].as_str().unwrap()).unwrap())
                .unwrap();
        let m = Message::from_raw(&raw, &users, &chats);
        let successful = m.successful_payment.as_deref().map(|s| {
            json!([
                s.currency,
                s.total_amount,
                payload(s.payload.as_ref()),
                s.telegram_payment_charge_id,
                s.provider_payment_charge_id,
                s.shipping_option_id,
                s.payment_info.as_ref().map(|i| json!([
                    i.name,
                    i.phone_number,
                    i.email,
                    i.shipping_address.as_ref().map(|a| json!([
                        a.street_line1,
                        a.street_line2,
                        a.city,
                        a.state,
                        a.post_code,
                        a.country_code,
                    ])),
                ])),
            ])
        });
        let refunded = m.payment_refunded.as_deref().map(|f| {
            json!([
                f.user.as_ref().map(|u| u.id),
                f.currency,
                f.total_amount,
                f.telegram_payment_charge_id,
                f.provider_payment_charge_id,
                payload(f.payload.as_ref()),
            ])
        });
        let got = json!({
            "case": case["case"],
            "message": case["message"],
            "service": m.service.map(name),
            "paid_media": m.paid_media.is_some().then(|| described(&m)),
            "successful_payment": successful,
            "payment_refunded": refunded,
            "paid_message_price_changed": m.paid_message_price_changed.map(|p| p.stars_amount),
        });
        assert_eq!(floats(got), floats(case.clone()), "{}", case["case"]);
    }
}

/// What pyrofork fails on is read, or left out (D131).
#[test]
fn what_pyrofork_fails_on_is_read() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_paid_media.json")).unwrap();
    // A user with the channel's id: a refund to the channel is still to no
    // user.
    let users: HashMap<i64, enums::User> = [
        (8, raw_user(8, "Bob", Some("bob"), false)),
        (400, raw_user(400, "Same id", None, false)),
    ]
    .into();
    let chats: HashMap<i64, enums::Chat> = [(400, channel(400, 4))].into();
    let read = |key: &str| {
        let raw = enums::Message::from_bytes(
            &hex::decode(vectors["deviations"][key].as_str().unwrap()).unwrap(),
        )
        .unwrap();
        Message::from_raw(&raw, &users, &chats)
    };
    let info = read("partial info")
        .successful_payment
        .unwrap()
        .payment_info
        .unwrap();
    assert_eq!(info.name.as_deref(), Some("N"));
    assert_eq!(
        (info.phone_number, info.email, info.shipping_address),
        (None, None, None)
    );
    let refund = read("refund to a chat").payment_refunded.unwrap();
    assert_eq!((refund.user, refund.total_amount), (None, 30));
    let paid = read("unreadable media").paid_media.unwrap();
    assert_eq!(paid.stars_amount, 2);
    assert_eq!(paid.extended_media.len(), 1);
    let ExtendedMedia::Preview(preview) = &paid.extended_media[0] else {
        panic!("not a preview: {paid:?}")
    };
    assert_eq!(preview.thumb, None);
}
