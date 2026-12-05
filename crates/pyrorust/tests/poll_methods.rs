//! The poll methods (pyrofork send_poll, vote_poll, stop_poll,
//! add_poll_option, delete_poll_option, get_poll_vote_statistics,
//! get_unread_poll_votes, read_all_chat_poll_votes), compared byte for byte
//! with every request pyrofork makes and with what it returns
//! (tests/vectors/gen_poll_method_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::parser::ParseMode;
use pyrorust::types::{
    InlineKeyboardButton, InlineKeyboardMarkup, InputMedia, InputMediaAnimation, InputMediaAudio,
    InputMediaDocument, InputMediaPhoto, InputMediaVideo, InputPollOption, MessageEntity,
    MessageEntityType, PollType, ReplyMarkup, StatisticalGraph,
};
use pyrorust::{ClientError, InputFile, SendPollOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{responder, started, updates, WorkDir};

const WRAP: u32 =
    functions::InvokeWithBusinessConnection::<functions::help::GetConfig>::CONSTRUCTOR_ID;
const READ: u32 = functions::account::GetBotBusinessConnection::CONSTRUCTOR_ID;
const SAVE: u32 = functions::upload::SaveFilePart::CONSTRUCTOR_ID;
const UPLOAD: u32 = functions::messages::UploadMedia::CONSTRUCTOR_ID;
/// The requests the poll methods make, answered from the vectors.
const POLL_REQUESTS: [u32; 11] = [
    WRAP,
    UPLOAD,
    functions::messages::SendMedia::CONSTRUCTOR_ID,
    functions::messages::GetMessages::CONSTRUCTOR_ID,
    functions::messages::SendVote::CONSTRUCTOR_ID,
    functions::messages::EditMessage::CONSTRUCTOR_ID,
    functions::messages::AddPollAnswer::CONSTRUCTOR_ID,
    functions::messages::DeletePollAnswer::CONSTRUCTOR_ID,
    functions::stats::GetPollStats::CONSTRUCTOR_ID,
    functions::messages::GetUnreadPollVotes::CONSTRUCTOR_ID,
    functions::messages::ReadPollVotes::CONSTRUCTOR_ID,
];

fn vectors() -> Value {
    serde_json::from_str(include_str!("vectors/pyrofork_poll_methods.json")).unwrap()
}

fn query_id(query: &[u8]) -> u32 {
    u32::from_le_bytes(query[..4].try_into().unwrap())
}

/// The query of an invokeWithBusinessConnection of "bc1" (a short string).
fn query_of(body: &[u8]) -> &[u8] {
    assert_eq!(&body[4..8], &[3, b'b', b'c', b'1'], "connection");
    &body[8..]
}

/// The generator's fixed upload of a file name.
fn fixed(file: &mut enums::InputFile) {
    let enums::InputFile::InputFile(f) = file else {
        panic!("big file")
    };
    let id = match f.name.as_str() {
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

/// pyrofork replies with an empty `quote_text`; pyrorust leaves it out (D50).
fn without_empty_quote(reply_to: &mut Option<enums::InputReplyTo>) {
    if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = reply_to {
        if r.quote_text.as_deref() == Some("") {
            r.quote_text = None;
        }
    }
}

/// A request as the generator records it: random ids and the new poll's id
/// 0, and (for pyrorust's requests, `ours`) uploads of the fixed files.
fn normalise(body: &[u8], ours: bool) -> Vec<u8> {
    if query_id(body) == WRAP {
        let mut out = body[..8].to_vec();
        out.extend(normalise(query_of(body), ours));
        return out;
    }
    match query_id(body) {
        UPLOAD => {
            let mut q = functions::messages::UploadMedia::from_bytes(body).unwrap();
            if ours {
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
            }
            q.to_bytes()
        }
        functions::messages::SendMedia::CONSTRUCTOR_ID => {
            let mut q = functions::messages::SendMedia::from_bytes(body).unwrap();
            q.random_id = 0;
            if let enums::InputMedia::InputMediaPoll(m) = &mut q.media {
                let enums::Poll::Poll(p) = &mut m.poll;
                p.id = 0;
            }
            without_empty_quote(&mut q.reply_to);
            q.to_bytes()
        }
        _ => body.to_vec(),
    }
}

fn path(dir: &WorkDir, name: &str) -> InputFile {
    InputFile::Path(dir.0.join(name))
}

fn photo(file: InputFile) -> InputMedia {
    InputMedia::Photo(InputMediaPhoto::new(file))
}

fn options(texts: &[&str]) -> Vec<InputPollOption> {
    texts.iter().map(|t| InputPollOption::from(*t)).collect()
}

/// What a case returns, as the generator describes it.
fn described(result: Result<Value, ClientError>, name: &str) -> Value {
    result.unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<Vec<u8>>>> = Arc::default();
    let answers = queue.clone();
    let serve = responder(move |r: &ReceivedRequest| match r.constructor_id() {
        SAVE => Some(vec![Reply::Result(true.to_bytes())]),
        READ => {
            let connection = types::BotBusinessConnection {
                disabled: false,
                connection_id: "bc1".into(),
                user_id: 4242,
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
        id if POLL_REQUESTS.contains(&id) => match answers.lock().unwrap().pop_front() {
            Some(answer) => Some(vec![Reply::Result(answer)]),
            // A request pyrofork doesn't make fails instead of waiting.
            None => Some(vec![Reply::Error(400, format!("UNEXPECTED_{id:08x}"))]),
        },
        _ => None,
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("poll-methods-golden");
    for name in [
        "photo.jpg",
        "thumb.jpg",
        "live.mp4",
        "clip.mp4",
        "track",
        "report.pdf",
    ] {
        std::fs::write(dir.0.join(name), b"x").unwrap();
    }
    let client = started(&server, &dir).await;
    let v = vectors();
    let photo_id = InputFile::FileId(v["file_ids"]["photo"].as_str().unwrap().into());
    let url = |u: &str| InputFile::Url(u.into());
    let poll = |p: pyrorust::types::Poll| json!({"poll": [p.id, p.total_voter_count, p.chosen_option_id, p.is_closed]});
    let mut checked = 0;
    for case in v["cases"].as_array().unwrap() {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| hex::decode(a.as_str().unwrap()).unwrap())
            .collect();
        let before = server.requests().len();
        let sent =
            |r: Result<pyrorust::types::Message, ClientError>| r.map(|m| json!({"message": m.id}));
        let result = match name {
            "send basic" => sent(
                client
                    .send_poll("me", "Q?", options(&["A", "B"]), SendPollOptions::default())
                    .await,
            ),
            "send quiz" => sent(
                client
                    .send_poll(
                        "me",
                        "**Quiz**?",
                        options(&["A", "B", "C"]),
                        SendPollOptions {
                            kind: PollType::Quiz,
                            correct_option_id: Some(1),
                            explanation: Some("**why** not".into()),
                            explanation_media: Some(photo(path(&dir, "photo.jpg"))),
                            media: Some(photo(url("https://example.com/a.jpg"))),
                            description: Some("see __this__".into()),
                            is_anonymous: false,
                            allows_multiple_answers: true,
                            open_period: Some(60),
                            is_closed: true,
                            allow_adding_options: true,
                            allows_revoting: Some(false),
                            shuffle_options: true,
                            hide_results_until_closes: true,
                            members_only: true,
                            country_codes: Some(vec!["ID".into()]),
                            reply_to_message_id: Some(3),
                            disable_notification: true,
                            protect_content: true,
                            message_effect_id: Some(42),
                            ..SendPollOptions::default()
                        },
                    )
                    .await,
            ),
            "send quiz ids" => sent(
                client
                    .send_poll(
                        "me",
                        "Q",
                        options(&["A", "B", "C"]),
                        SendPollOptions {
                            kind: PollType::Quiz,
                            correct_option_ids: Some(vec![0, 2]),
                            correct_option_id: Some(1),
                            explanation: Some("plain".into()),
                            ..SendPollOptions::default()
                        },
                    )
                    .await,
            ),
            "send regular drops quiz fields" => sent(
                client
                    .send_poll(
                        "me",
                        "Q",
                        options(&["A", "B"]),
                        SendPollOptions {
                            correct_option_ids: Some(vec![1]),
                            explanation: Some("e".into()),
                            explanation_media: Some(photo(path(&dir, "photo.jpg"))),
                            allows_revoting: Some(true),
                            ..SendPollOptions::default()
                        },
                    )
                    .await,
            ),
            "send quiz empty explanation" => sent(
                client
                    .send_poll(
                        "me",
                        "Q",
                        options(&["A", "B"]),
                        SendPollOptions {
                            kind: PollType::Quiz,
                            correct_option_id: Some(1),
                            explanation: Some("<b></b>".into()),
                            explanation_media: Some(photo(photo_id.clone())),
                            ..SendPollOptions::default()
                        },
                    )
                    .await,
            ),
            "send option media" => {
                let with = |text: &str, media: InputMedia| InputPollOption {
                    media: Some(media),
                    ..InputPollOption::new(text)
                };
                let list = vec![
                    with("photo", photo(path(&dir, "photo.jpg"))),
                    with(
                        "video",
                        InputMedia::Video(InputMediaVideo {
                            thumb: Some(path(&dir, "thumb.jpg")),
                            width: 640,
                            height: 480,
                            duration: 5.0,
                            file_name: Some("custom.mp4".into()),
                            supports_streaming: true,
                            ..InputMediaVideo::new(path(&dir, "clip.mp4"))
                        }),
                    ),
                    with(
                        "animation",
                        InputMedia::Animation(InputMediaAnimation {
                            width: 1,
                            height: 2,
                            duration: 3.0,
                            ..InputMediaAnimation::new(path(&dir, "clip.mp4"))
                        }),
                    ),
                    with(
                        "audio",
                        InputMedia::Audio(InputMediaAudio {
                            duration: 9,
                            performer: "P".into(),
                            title: "T".into(),
                            ..InputMediaAudio::new(path(&dir, "track"))
                        }),
                    ),
                    with(
                        "document",
                        InputMedia::Document(InputMediaDocument::new(InputFile::Bytes {
                            data: b"x".to_vec(),
                            name: "mem.pdf".into(),
                        })),
                    ),
                    with("file id", photo(photo_id.clone())),
                    with(
                        "url",
                        InputMedia::Document(InputMediaDocument::new(url(
                            "https://example.com/r.pdf",
                        ))),
                    ),
                    with(
                        "live",
                        InputMedia::Photo(InputMediaPhoto {
                            live_video: Some(path(&dir, "live.mp4")),
                            ..InputMediaPhoto::new(path(&dir, "photo.jpg"))
                        }),
                    ),
                ];
                sent(
                    client
                        .send_poll("me", "Q", list, SendPollOptions::default())
                        .await,
                )
            }
            "send entities" => {
                let list = vec![
                    InputPollOption::from("**a**"),
                    InputPollOption {
                        entities: Some(vec![MessageEntity::new(MessageEntityType::Italic, 0, 1)]),
                        ..InputPollOption::new("b")
                    },
                ];
                sent(
                    client
                        .send_poll(
                            "me",
                            "<b>Q</b> **x**",
                            list,
                            SendPollOptions {
                                question_parse_mode: Some(ParseMode::Html),
                                description: Some("d".into()),
                                description_entities: Some(vec![MessageEntity::new(
                                    MessageEntityType::Bold,
                                    0,
                                    1,
                                )]),
                                ..SendPollOptions::default()
                            },
                        )
                        .await,
                )
            }
            "send business" => sent(
                client
                    .send_poll(
                        "me",
                        "Q",
                        options(&["A", "B"]),
                        SendPollOptions {
                            business_connection_id: Some("bc1".into()),
                            ..SendPollOptions::default()
                        },
                    )
                    .await,
            ),
            "vote one" => client.vote_poll("me", 5, &[1]).await.map(poll),
            "vote many" => client.vote_poll("me", 5, &[0, 2]).await.map(poll),
            "vote none" => client.vote_poll("me", 5, &[]).await.map(poll),
            "stop" => client.stop_poll("me", 5, None, None).await.map(poll),
            "stop markup business" => {
                let markup = ReplyMarkup::InlineKeyboard(InlineKeyboardMarkup {
                    inline_keyboard: vec![vec![InlineKeyboardButton::callback("x", "y")]],
                    force_reply: false,
                });
                client
                    .stop_poll("me", 5, Some(markup), Some("bc1"))
                    .await
                    .map(poll)
            }
            "add option" => client
                .add_poll_option(
                    "me",
                    5,
                    InputPollOption {
                        media: Some(photo(url("https://example.com/a.jpg"))),
                        ..InputPollOption::new("new **opt**")
                    },
                )
                .await
                .map(|b| json!({"value": b})),
            "add plain option" => client
                .add_poll_option("me", 5, "plain")
                .await
                .map(|b| json!({"value": b})),
            "delete option" => client
                .delete_poll_option("me", 5, b"1")
                .await
                .map(|b| json!({"value": b})),
            "statistics" | "statistics dark" => client
                .get_poll_vote_statistics("me", 5, name == "statistics dark")
                .await
                .map(|s| match s.vote_graph {
                    StatisticalGraph::Data {
                        json_data,
                        zoom_token,
                    } => json!({"graph": [json_data, zoom_token]}),
                    other => panic!("{other:?}"),
                }),
            "unread all" => client
                .get_unread_poll_votes("me", None, 0)
                .await
                .map(|m| json!({"messages": m.iter().map(|m| m.id).collect::<Vec<_>>()})),
            "unread one" => client
                .get_unread_poll_votes("me", Some(7), 1)
                .await
                .map(|m| json!({"messages": m.iter().map(|m| m.id).collect::<Vec<_>>()})),
            "read all" => client
                .read_all_chat_poll_votes("me", Some(7))
                .await
                .map(|b| json!({"value": b})),
            other => panic!("no Rust call for {other}"),
        };
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(described(result, name), want, "{name}");
        let got: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| POLL_REQUESTS.contains(&r.constructor_id()))
            .map(|r| hex::encode(normalise(&r.body, true)))
            .collect();
        let want: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(normalise(&hex::decode(r.as_str().unwrap()).unwrap(), false)))
            .collect();
        assert_eq!(got, want, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
        checked += 1;
    }
    assert_eq!(checked, 21);
    client.stop().await;
}

#[tokio::test]
async fn arguments_are_checked() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("poll-methods-arguments");
    let client = started(&server, &dir).await;
    // pyrofork: ValueError before any request.
    let err = client
        .send_poll(
            "me",
            "Q",
            options(&["A", "B"]),
            SendPollOptions {
                explanation_entities: Some(vec![MessageEntity::new(MessageEntityType::Bold, 0, 1)]),
                ..SendPollOptions::default()
            },
        )
        .await
        .unwrap_err();
    assert!(matches!(err, ClientError::InvalidArgument(_)), "{err}");
    client.stop().await;
}
