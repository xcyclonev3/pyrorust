//! answer_inline_query with every result and message content type,
//! compared byte for byte with pyrofork's messages.setInlineBotResults
//! (tests/vectors/gen_inline_result_vectors.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use pyrorust::parser::ParseMode;
use pyrorust::types::{
    InlineKeyboardButton, InlineKeyboardMarkup, InlineQueryResult, InlineQueryResultAnimation,
    InlineQueryResultArticle, InlineQueryResultAudio, InlineQueryResultCachedFile,
    InlineQueryResultCachedPhoto, InlineQueryResultContact, InlineQueryResultDocument,
    InlineQueryResultLocation, InlineQueryResultPhoto, InlineQueryResultVenue,
    InlineQueryResultVideo, InlineQueryResultVoice, InputContactMessageContent,
    InputInvoiceMessageContent, InputLocationMessageContent, InputMessageContent, InputPageBlock,
    InputRichMessage, InputRichMessageContent, InputTextMessageContent, InputVenueMessageContent,
    LabeledPrice, RichMessageSource,
};
use pyrorust::InputFile;
use pyrorust::{AnswerInlineQueryOptions, ClientError};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};

use common::{responder, sent, started, WorkDir};

const SET: u32 = functions::messages::SetInlineBotResults::CONSTRUCTOR_ID;

fn vectors() -> serde_json::Value {
    serde_json::from_str(include_str!("vectors/pyrofork_inline_results.json")).unwrap()
}

async fn setup(name: &str) -> (pyrorust::Client, FakeServer, WorkDir) {
    let serve = responder(|r: &ReceivedRequest| {
        (r.constructor_id() == SET).then(|| vec![Reply::Result(true.to_bytes())])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new(name);
    let client = started(&server, &dir).await;
    (client, server, dir)
}

fn kb() -> Option<InlineKeyboardMarkup> {
    Some(InlineKeyboardMarkup {
        inline_keyboard: vec![vec![InlineKeyboardButton::callback("b", "d")]],
        ..InlineKeyboardMarkup::default()
    })
}

fn text() -> Option<InputMessageContent> {
    Some(
        InputTextMessageContent {
            disable_web_page_preview: true,
            ..InputTextMessageContent::new("**hi** <i>x</i>")
        }
        .into(),
    )
}

fn id(s: &str) -> Option<String> {
    Some(s.into())
}

fn cached(file_id: &str, n: &str) -> InlineQueryResultCachedFile {
    InlineQueryResultCachedFile {
        id: id(n),
        file_id: file_id.into(),
        ..InlineQueryResultCachedFile::default()
    }
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let (client, server, _dir) = setup("inline-results-golden").await;
    let v = vectors();
    let photo_id = v["file_ids"]["photo"].as_str().unwrap();
    let document_id = v["file_ids"]["document"].as_str().unwrap();
    let mut checked = 0;
    for case in v["cases"].as_array().unwrap() {
        let name = case["case"].as_str().unwrap();
        let mut options = AnswerInlineQueryOptions::default();
        let results: Vec<InlineQueryResult> = match name {
            "article" => vec![InlineQueryResultArticle {
                id: id("1"),
                title: "A".into(),
                input_message_content: text(),
                url: Some("https://e.com".into()),
                description: Some("d".into()),
                reply_markup: kb(),
                thumb_url: Some("https://e.com/t.jpg".into()),
                thumb_width: 10,
                thumb_height: 20,
            }
            .into()],
            "article_plain" => vec![InlineQueryResultArticle {
                id: id("2"),
                title: "A".into(),
                input_message_content: Some(
                    InputTextMessageContent {
                        parse_mode: Some(ParseMode::Disabled),
                        ..InputTextMessageContent::new("*x*")
                    }
                    .into(),
                ),
                ..InlineQueryResultArticle::default()
            }
            .into()],
            "contents" => vec![
                InlineQueryResultArticle {
                    id: id("3"),
                    title: "L".into(),
                    input_message_content: Some(
                        InputLocationMessageContent {
                            latitude: 1.5,
                            longitude: 2.5,
                            horizontal_accuracy: Some(10.2),
                            live_period: Some(60),
                            heading: Some(90),
                            proximity_alert_radius: Some(5),
                        }
                        .into(),
                    ),
                    ..InlineQueryResultArticle::default()
                }
                .into(),
                InlineQueryResultArticle {
                    id: id("4"),
                    title: "V".into(),
                    input_message_content: Some(
                        InputVenueMessageContent {
                            latitude: 1.5,
                            longitude: 2.5,
                            title: "T".into(),
                            address: "Addr".into(),
                            foursquare_id: Some("f".into()),
                            foursquare_type: Some("ft".into()),
                            ..InputVenueMessageContent::default()
                        }
                        .into(),
                    ),
                    ..InlineQueryResultArticle::default()
                }
                .into(),
                InlineQueryResultArticle {
                    id: id("5"),
                    title: "C".into(),
                    input_message_content: Some(
                        InputContactMessageContent {
                            phone_number: "+1".into(),
                            first_name: "A".into(),
                            last_name: Some("B".into()),
                            vcard: Some("v".into()),
                        }
                        .into(),
                    ),
                    reply_markup: kb(),
                    ..InlineQueryResultArticle::default()
                }
                .into(),
            ],
            "photo" => vec![
                InlineQueryResultPhoto {
                    id: id("6"),
                    photo_url: "https://e.com/p.jpg".into(),
                    photo_width: 1,
                    photo_height: 2,
                    title: Some("t".into()),
                    description: Some("d".into()),
                    caption: "**c**".into(),
                    reply_markup: kb(),
                    ..InlineQueryResultPhoto::default()
                }
                .into(),
                InlineQueryResultPhoto {
                    id: id("7"),
                    photo_url: "https://e.com/p.jpg".into(),
                    thumb_url: Some("https://e.com/t.jpg".into()),
                    input_message_content: text(),
                    ..InlineQueryResultPhoto::default()
                }
                .into(),
            ],
            "animation" => vec![
                InlineQueryResultAnimation {
                    id: id("8"),
                    animation_url: "https://e.com/a.gif".into(),
                    animation_width: 3,
                    animation_height: 4,
                    animation_duration: 5,
                    title: Some("t".into()),
                    description: Some("d".into()),
                    caption: "c".into(),
                    ..InlineQueryResultAnimation::default()
                }
                .into(),
                InlineQueryResultAnimation {
                    id: id("9"),
                    animation_url: "https://e.com/a.mp4".into(),
                    thumb_url: Some("https://e.com/t.png".into()),
                    thumb_mime_type: "image/png".into(),
                    ..InlineQueryResultAnimation::default()
                }
                .into(),
            ],
            "audio" => vec![InlineQueryResultAudio {
                id: id("10"),
                audio_url: "https://e.com/a.mp3".into(),
                title: "T".into(),
                performer: "P".into(),
                audio_duration: 7,
                caption: "c".into(),
                description: Some("d".into()),
                thumb_url: Some("https://e.com/t.jpg".into()),
                ..InlineQueryResultAudio::default()
            }
            .into()],
            "document" => vec![
                InlineQueryResultDocument {
                    id: id("11"),
                    document_url: "https://e.com/a.pdf".into(),
                    title: "T".into(),
                    mime_type: "application/pdf".into(),
                    caption: "c".into(),
                    description: "d".into(),
                    thumb_url: Some("https://e.com/t.jpg".into()),
                    thumb_width: 3,
                    thumb_height: 4,
                    ..InlineQueryResultDocument::default()
                }
                .into(),
                InlineQueryResultDocument {
                    id: id("12"),
                    document_url: "https://e.com/a.zip".into(),
                    title: "Z".into(),
                    ..InlineQueryResultDocument::default()
                }
                .into(),
            ],
            "video" => vec![InlineQueryResultVideo {
                id: id("13"),
                video_url: "https://e.com/v.mp4".into(),
                thumb_url: "https://e.com/t.jpg".into(),
                title: "T".into(),
                video_width: 1,
                video_height: 2,
                video_duration: 3,
                description: Some("d".into()),
                caption: "__c__".into(),
                ..InlineQueryResultVideo::default()
            }
            .into()],
            "voice" => vec![InlineQueryResultVoice {
                id: id("14"),
                voice_url: "https://e.com/v.ogg".into(),
                title: "T".into(),
                voice_duration: 4,
                caption: "c".into(),
                reply_markup: kb(),
                ..InlineQueryResultVoice::default()
            }
            .into()],
            "contact" => vec![
                InlineQueryResultContact {
                    id: id("15"),
                    phone_number: "+1".into(),
                    first_name: "A".into(),
                    last_name: "B".into(),
                    vcard: "v".into(),
                    thumb_url: Some("https://e.com/t.jpg".into()),
                    thumb_width: 1,
                    thumb_height: 2,
                    ..InlineQueryResultContact::default()
                }
                .into(),
                InlineQueryResultContact {
                    id: id("16"),
                    phone_number: "+2".into(),
                    first_name: "C".into(),
                    input_message_content: text(),
                    ..InlineQueryResultContact::default()
                }
                .into(),
            ],
            "location" => vec![InlineQueryResultLocation {
                id: id("17"),
                title: "T".into(),
                latitude: 1.5,
                longitude: 2.5,
                horizontal_accuracy: Some(1600.0),
                live_period: Some(60),
                heading: Some(90),
                proximity_alert_radius: Some(5),
                reply_markup: kb(),
                ..InlineQueryResultLocation::default()
            }
            .into()],
            "venue" => {
                let venue = |n: &str| InlineQueryResultVenue {
                    id: id(n),
                    title: "T".into(),
                    address: "A".into(),
                    latitude: 1.5,
                    longitude: 2.5,
                    ..InlineQueryResultVenue::default()
                };
                vec![
                    InlineQueryResultVenue {
                        foursquare_id: Some("f".into()),
                        foursquare_type: Some("ft".into()),
                        ..venue("18")
                    }
                    .into(),
                    InlineQueryResultVenue {
                        google_place_id: Some("g".into()),
                        google_place_type: Some("gt".into()),
                        ..venue("19")
                    }
                    .into(),
                    venue("20").into(),
                ]
            }
            "cached" => vec![
                InlineQueryResultCachedPhoto {
                    id: id("21"),
                    photo_file_id: photo_id.into(),
                    title: Some("t".into()),
                    description: Some("d".into()),
                    caption: "c".into(),
                    ..InlineQueryResultCachedPhoto::default()
                }
                .into(),
                InlineQueryResult::CachedAnimation(InlineQueryResultCachedFile {
                    title: Some("t".into()),
                    caption: "c".into(),
                    ..cached(document_id, "22")
                }),
                // pyrofork's cached audio has no title, its sticker no
                // caption: the shared fields are not sent.
                InlineQueryResult::CachedAudio(InlineQueryResultCachedFile {
                    title: Some("ignored".into()),
                    description: Some("ignored".into()),
                    caption: "c".into(),
                    reply_markup: kb(),
                    ..cached(document_id, "23")
                }),
                InlineQueryResult::CachedDocument(InlineQueryResultCachedFile {
                    title: Some("T".into()),
                    description: Some("d".into()),
                    caption: "c".into(),
                    ..cached(document_id, "24")
                }),
                InlineQueryResult::CachedSticker(InlineQueryResultCachedFile {
                    title: Some("ignored".into()),
                    caption: "ignored".into(),
                    reply_markup: kb(),
                    ..cached(document_id, "25")
                }),
                InlineQueryResult::CachedVideo(InlineQueryResultCachedFile {
                    title: Some("T".into()),
                    description: Some("d".into()),
                    caption: "c".into(),
                    ..cached(document_id, "26")
                }),
                InlineQueryResult::CachedVoice(InlineQueryResultCachedFile {
                    title: Some("t".into()),
                    caption: "c".into(),
                    ..cached(document_id, "27")
                }),
                InlineQueryResult::CachedSticker(InlineQueryResultCachedFile {
                    input_message_content: text(),
                    ..cached(document_id, "28")
                }),
            ],
            "options" => {
                options = AnswerInlineQueryOptions {
                    cache_time: 10,
                    is_gallery: true,
                    is_personal: true,
                    next_offset: "20".into(),
                    switch_pm_text: "Go".into(),
                    switch_pm_parameter: "start".into(),
                };
                vec![InlineQueryResultArticle {
                    id: id("29"),
                    title: "A".into(),
                    input_message_content: text(),
                    ..InlineQueryResultArticle::default()
                }
                .into()]
            }
            "rich" => vec![
                InlineQueryResultArticle {
                    id: id("30"),
                    title: "R".into(),
                    input_message_content: Some(
                        InputRichMessageContent {
                            rich_message: InputRichMessage {
                                is_rtl: true,
                                ..InputRichMessage::blocks(vec![
                                    InputPageBlock::Photo {
                                        photo: InputFile::FileId(photo_id.into()).into(),
                                        caption: Some("chart".into()),
                                        has_spoiler: false,
                                    },
                                    InputPageBlock::Paragraph { text: "p".into() },
                                ])
                            },
                        }
                        .into(),
                    ),
                    reply_markup: kb(),
                    ..InlineQueryResultArticle::default()
                }
                .into(),
                InlineQueryResultPhoto {
                    id: id("31"),
                    input_message_content: Some(
                        InputRichMessageContent {
                            rich_message: InputRichMessage {
                                source: RichMessageSource::Html {
                                    text: "<b>h</b>".into(),
                                    media: vec![],
                                },
                                is_rtl: false,
                                detect_automatic_blocks: false,
                            },
                        }
                        .into(),
                    ),
                    photo_url: "https://e.com/p.jpg".into(),
                    ..InlineQueryResultPhoto::default()
                }
                .into(),
            ],
            "invoice" => vec![
                InlineQueryResultArticle {
                    id: id("32"),
                    title: "I".into(),
                    input_message_content: Some(
                        InputInvoiceMessageContent {
                            provider_token: Some("tok".into()),
                            max_tip_amount: Some(50),
                            suggested_tip_amounts: Some(vec![10, 20]),
                            provider_data: Some(r#"{"k":1}"#.into()),
                            photo_url: Some("https://e.com/i.jpg".into()),
                            photo_size: Some(9),
                            photo_width: Some(3),
                            photo_height: Some(4),
                            need_name: true,
                            need_phone_number: true,
                            need_email: true,
                            need_shipping_address: true,
                            send_phone_number_to_provider: true,
                            send_email_to_provider: true,
                            is_flexible: true,
                            ..InputInvoiceMessageContent::new(
                                "T",
                                "D",
                                b"\x00p".to_vec(),
                                "USD",
                                vec![LabeledPrice::new("a", 100), LabeledPrice::new("b", 5)],
                            )
                        }
                        .into(),
                    ),
                    reply_markup: kb(),
                    ..InlineQueryResultArticle::default()
                }
                .into(),
                InlineQueryResultArticle {
                    id: id("33"),
                    title: "S".into(),
                    // pyrofork's empty token for Stars is pyrorust's none.
                    input_message_content: Some(
                        InputInvoiceMessageContent::new(
                            "Stars",
                            "D",
                            "payload",
                            "XTR",
                            vec![LabeledPrice::new("s", 1)],
                        )
                        .into(),
                    ),
                    ..InlineQueryResultArticle::default()
                }
                .into(),
            ],
            "defaults" => vec![],
            other => panic!("no Rust case for {other}"),
        };
        let before = sent::<functions::messages::SetInlineBotResults>(&server).len();
        assert!(client
            .answer_inline_query(123, results, options)
            .await
            .unwrap());
        let requests = sent::<functions::messages::SetInlineBotResults>(&server);
        assert_eq!(requests.len(), before + 1, "{name}");
        let got = requests.last().unwrap().to_bytes();
        let want = hex::decode(case["request"].as_str().unwrap()).unwrap();
        assert_eq!(
            hex::encode(&got),
            hex::encode(&want),
            "{name}:\n got  {:?}\n want {:?}",
            requests.last().unwrap(),
            functions::messages::SetInlineBotResults::from_bytes(&want).unwrap()
        );
        checked += 1;
    }
    assert_eq!(checked, 17);
    client.stop().await;
}

#[tokio::test]
async fn results_without_id_get_a_random_uuid() {
    let (client, server, _dir) = setup("inline-results-uuid").await;
    let article = || -> InlineQueryResult {
        InlineQueryResultArticle {
            title: "A".into(),
            input_message_content: text(),
            ..InlineQueryResultArticle::default()
        }
        .into()
    };
    client
        .answer_inline_query(1, vec![article(), article()], Default::default())
        .await
        .unwrap();
    let request = sent::<functions::messages::SetInlineBotResults>(&server)
        .pop()
        .unwrap();
    let ids: Vec<String> = request
        .results
        .iter()
        .map(|r| match r {
            enums::InputBotInlineResult::InputBotInlineResult(r) => r.id.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_ne!(ids[0], ids[1]);
    for id in ids {
        // Like str(uuid4()): 8-4-4-4-12 lowercase hex, version 4, RFC 4122 variant.
        let parts: Vec<&str> = id.split('-').collect();
        assert_eq!(
            parts.iter().map(|p| p.len()).collect::<Vec<_>>(),
            [8, 4, 4, 4, 12]
        );
        assert!(id
            .chars()
            .all(|c| c == '-' || c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        assert!(parts[2].starts_with('4'), "{id}");
        assert!("89ab".contains(&parts[3][..1]), "{id}");
    }
    // An article must say what it sends (pyrofork fails writing None).
    let bare: InlineQueryResult = InlineQueryResultArticle::default().into();
    let result = client
        .answer_inline_query(1, vec![bare], Default::default())
        .await;
    assert!(
        matches!(result, Err(ClientError::InvalidArgument(_))),
        "{result:?}"
    );
    client.stop().await;
}

/// pyrofork fails on an invoice photo without its size, width and height;
/// pyrorust refuses it before anything is sent (D166).
#[tokio::test]
async fn an_invoice_photo_needs_its_size() {
    let (client, server, _dir) = setup("inline-results-invoice-photo").await;
    for (size, width, height) in [
        (None, Some(1), Some(1)),
        (Some(1), None, Some(1)),
        (Some(1), Some(1), None),
    ] {
        let content = InputInvoiceMessageContent {
            photo_url: Some("https://e.com/i.jpg".into()),
            photo_size: size,
            photo_width: width,
            photo_height: height,
            ..InputInvoiceMessageContent::new("T", "D", "p", "XTR", vec![LabeledPrice::new("s", 1)])
        };
        let article: InlineQueryResult = InlineQueryResultArticle {
            title: "A".into(),
            input_message_content: Some(content.into()),
            ..InlineQueryResultArticle::default()
        }
        .into();
        let error = client
            .answer_inline_query(1, vec![article], Default::default())
            .await
            .unwrap_err();
        assert!(
            matches!(error, pyrorust::ClientError::InvalidArgument(_)),
            "{error:?}"
        );
    }
    assert!(sent::<functions::messages::SetInlineBotResults>(&server).is_empty());
    client.stop().await;
}
