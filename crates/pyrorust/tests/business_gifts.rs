//! The gifts, gift settings and profile photo of business accounts
//! (pyrofork get_business_account_gifts, delete_business_account_gift,
//! set_business_account_gift_settings, set_business_account_profile_photo),
//! compared byte for byte with every request pyrofork makes and with the
//! gifts it reads (tests/vectors/gen_business_gifts_vectors.py). The fake
//! server gives pyrofork's answers, in order. The client is a bot, as the
//! generator's.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod gift_json;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::AcceptedGiftTypes;
use pyrorust::{
    ChatGiftsFilter, ClientError, GetChatGiftsOptions, SetBusinessAccountProfilePhotoOptions,
    UploadSource,
};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{raw_user, responder, started, WorkDir};
use gift_json::{channel, gift};

const BC: &str = "bc1";
const WRAP: u32 =
    functions::InvokeWithBusinessConnection::<functions::help::GetConfig>::CONSTRUCTOR_ID;
const READ: u32 = functions::account::GetBotBusinessConnection::CONSTRUCTOR_ID;
const UPLOAD: u32 = functions::photos::UploadProfilePhoto::CONSTRUCTOR_ID;

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if id != WRAP && id != READ && id != UPLOAD {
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
    let dir = WorkDir::new("business-gifts-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[
                raw_user(8, "Bob", Some("bob"), false),
                raw_user(9, "Cid", None, false),
            ],
            &[channel(400, 4)],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_business_gifts.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 22);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let gifts = |options| client.get_business_account_gifts(BC, options);
        let list = |r: Result<Vec<pyrorust::types::Gift>, ClientError>| json!({"value": r.unwrap().iter().map(gift).collect::<Vec<_>>()});
        let value = |r: Result<bool, ClientError>| json!({"value": r.unwrap()});
        let invalid = |r: Result<bool, ClientError>| {
            assert!(
                matches!(r, Err(ClientError::InvalidArgument(_))),
                "{name}: {r:?}"
            );
            json!({"error": "ValueError"})
        };
        let delete = |id| client.delete_business_account_gift(BC, id);
        let settings =
            |show, accepted| client.set_business_account_gift_settings(BC, show, accepted);
        let all = AcceptedGiftTypes::default;
        let photo = |options| client.set_business_account_profile_photo(BC, options);
        // Bytes, so that only the check under test refuses them.
        let file = |p: &str| {
            Some(UploadSource::Bytes {
                data: b"x".to_vec(),
                name: p.into(),
            })
        };
        let got = match name {
            "gifts" => list(gifts(GetChatGiftsOptions::default()).await),
            "gifts filters" => list(
                gifts(GetChatGiftsOptions {
                    filter: ChatGiftsFilter {
                        exclude_unsaved: true,
                        exclude_saved: true,
                        exclude_unlimited: true,
                        exclude_limited: true,
                        exclude_upgraded: true,
                        ..ChatGiftsFilter::default()
                    },
                    sort_by_value: true,
                    limit: 1,
                    offset: "o".into(),
                })
                .await,
            ),
            "gifts upgradable" => list(
                gifts(GetChatGiftsOptions {
                    filter: ChatGiftsFilter {
                        exclude_upgradable: true,
                        ..ChatGiftsFilter::default()
                    },
                    limit: -5,
                    ..GetChatGiftsOptions::default()
                })
                .await,
            ),
            "gifts empty page with offset" | "gifts empty offset" => {
                list(gifts(GetChatGiftsOptions::default()).await)
            }
            "gifts unupgradable" => list(
                gifts(GetChatGiftsOptions {
                    filter: ChatGiftsFilter {
                        exclude_unupgradable: true,
                        ..ChatGiftsFilter::default()
                    },
                    ..GetChatGiftsOptions::default()
                })
                .await,
            ),
            "delete message gift" => value(delete("31").await),
            "delete chat gift" => value(delete("-1000000000400_7").await),
            "delete user gift" => value(delete("8_9").await),
            "delete link" => value(delete("https://t.me/nft/Cake-5").await),
            "delete string id" => value(delete("32").await),
            "delete not an int" => invalid(delete("Cake").await),
            "settings all" => value(settings(true, all()).await),
            "settings none" => value(
                settings(
                    false,
                    AcceptedGiftTypes {
                        unlimited_gifts: false,
                        limited_gifts: false,
                        unique_gifts: false,
                        premium_subscription: false,
                        gifts_from_channels: false,
                    },
                )
                .await,
            ),
            "settings some" => value(
                settings(
                    true,
                    AcceptedGiftTypes {
                        limited_gifts: false,
                        gifts_from_channels: false,
                        ..all()
                    },
                )
                .await,
            ),
            "settings unique" => value(
                settings(
                    false,
                    AcceptedGiftTypes {
                        unique_gifts: false,
                        ..all()
                    },
                )
                .await,
            ),
            "settings premium" => value(
                settings(
                    true,
                    AcceptedGiftTypes {
                        unlimited_gifts: false,
                        premium_subscription: false,
                        ..all()
                    },
                )
                .await,
            ),
            "photo none" => invalid(photo(SetBusinessAccountProfilePhotoOptions::default()).await),
            "photo both" => invalid(
                photo(SetBusinessAccountProfilePhotoOptions {
                    photo: file("a.jpg"),
                    video: file("b.mp4"),
                    ..SetBusinessAccountProfilePhotoOptions::default()
                })
                .await,
            ),
            "photo start without video" => invalid(
                photo(SetBusinessAccountProfilePhotoOptions {
                    photo: file("a.jpg"),
                    video_start_ts: Some(1.0),
                    ..SetBusinessAccountProfilePhotoOptions::default()
                })
                .await,
            ),
            "photo negative start" => invalid(
                photo(SetBusinessAccountProfilePhotoOptions {
                    video: file("b.mp4"),
                    video_start_ts: Some(-1.0),
                    ..SetBusinessAccountProfilePhotoOptions::default()
                })
                .await,
            ),
            "photo not a file" => invalid(
                photo(SetBusinessAccountProfilePhotoOptions {
                    photo: Some(UploadSource::Path("/no/such/file.jpg".into())),
                    ..SetBusinessAccountProfilePhotoOptions::default()
                })
                .await,
            ),
            other => panic!("unknown case {other}"),
        };
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(got, want, "{name}");
        let requests: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| [WRAP, READ, UPLOAD].contains(&r.constructor_id()))
            .map(|r| hex::encode(&r.body))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap().to_string())
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}

/// The photo is uploaded by the bot for the account (as TDLib): the
/// account is the connection's user, the connection read once.
#[tokio::test]
async fn profile_photos_are_uploaded_for_the_account() {
    let serve = responder(move |r: &ReceivedRequest| match r.constructor_id() {
        READ => {
            let vectors: Value =
                serde_json::from_str(include_str!("vectors/pyrofork_business_gifts.json")).unwrap();
            let answer = vectors["cases"][0]["answers"][0]
                .as_str()
                .unwrap()
                .to_string();
            Some(vec![Reply::Result(hex::decode(answer).unwrap())])
        }
        functions::upload::SaveFilePart::CONSTRUCTOR_ID => Some(vec![Reply::Result(
            pyrorust_tl::Serializable::to_bytes(&true),
        )]),
        UPLOAD => {
            let photo: enums::photos::Photo = pyrorust_tl::types::photos::Photo {
                photo: pyrorust_tl::types::PhotoEmpty { id: 0 }.into(),
                users: vec![],
            }
            .into();
            Some(vec![Reply::Result(pyrorust_tl::Serializable::to_bytes(
                &photo,
            ))])
        }
        _ => None,
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("business-photo");
    let client = started(&server, &dir).await;
    let path = dir.0.join("p.jpg");
    std::fs::write(&path, b"photo").unwrap();
    assert!(client
        .set_business_account_profile_photo(
            BC,
            SetBusinessAccountProfilePhotoOptions {
                photo: Some(UploadSource::Path(path)),
                is_public: true,
                ..SetBusinessAccountProfilePhotoOptions::default()
            },
        )
        .await
        .unwrap());
    assert!(client
        .set_business_account_profile_photo(
            BC,
            SetBusinessAccountProfilePhotoOptions {
                video: Some(UploadSource::Bytes {
                    data: b"video".to_vec(),
                    name: "v.mp4".into(),
                }),
                video_start_ts: Some(1.5),
                ..SetBusinessAccountProfilePhotoOptions::default()
            },
        )
        .await
        .unwrap());
    let reads = server
        .requests()
        .iter()
        .filter(|r| r.constructor_id() == READ)
        .count();
    assert_eq!(reads, 1, "the connection is read once");
    let uploads: Vec<functions::photos::UploadProfilePhoto> = server
        .requests()
        .iter()
        .filter(|r| r.constructor_id() == UPLOAD)
        .map(|r| functions::photos::UploadProfilePhoto::from_bytes(&r.body).unwrap())
        .collect();
    assert_eq!(uploads.len(), 2);
    let bob = enums::InputUser::from(pyrorust_tl::types::InputUser {
        user_id: 8,
        access_hash: 56,
    });
    let name = |f: &Option<enums::InputFile>| match f {
        Some(enums::InputFile::InputFile(f)) => Some(f.name.clone()),
        Some(other) => panic!("{other:?}"),
        None => None,
    };
    let (photo, video) = (&uploads[0], &uploads[1]);
    assert_eq!(photo.bot.as_ref(), Some(&bob));
    assert!(photo.fallback);
    assert_eq!(
        (name(&photo.file), name(&photo.video)),
        (Some("p.jpg".into()), None)
    );
    assert_eq!(photo.video_start_ts, None);
    assert_eq!(video.bot.as_ref(), Some(&bob));
    assert!(!video.fallback);
    assert_eq!(
        (name(&video.file), name(&video.video)),
        (None, Some("v.mp4".into()))
    );
    assert_eq!(video.video_start_ts, Some(1.5));
}

/// pyrofork `AcceptedGiftTypes._parse`: every gift without settings.
#[test]
fn accepted_gift_types_are_read() {
    assert_eq!(
        AcceptedGiftTypes::from_raw(None),
        AcceptedGiftTypes::default()
    );
    let raw: enums::DisallowedGiftsSettings = pyrorust_tl::types::DisallowedGiftsSettings {
        disallow_unlimited_stargifts: true,
        disallow_limited_stargifts: false,
        disallow_unique_stargifts: true,
        disallow_premium_gifts: false,
        disallow_stargifts_from_channels: true,
    }
    .into();
    assert_eq!(
        AcceptedGiftTypes::from_raw(Some(&raw)),
        AcceptedGiftTypes {
            unlimited_gifts: false,
            limited_gifts: true,
            unique_gifts: false,
            premium_subscription: true,
            gifts_from_channels: false,
        }
    );
    let raw: enums::DisallowedGiftsSettings = pyrorust_tl::types::DisallowedGiftsSettings {
        disallow_unlimited_stargifts: false,
        disallow_limited_stargifts: true,
        disallow_unique_stargifts: false,
        disallow_premium_gifts: false,
        disallow_stargifts_from_channels: false,
    }
    .into();
    assert_eq!(
        AcceptedGiftTypes::from_raw(Some(&raw)),
        AcceptedGiftTypes {
            limited_gifts: false,
            ..AcceptedGiftTypes::default()
        }
    );
}
