//! send_game, set_game_score and get_game_high_scores, compared byte for
//! byte with every request pyrofork makes and with what it gives, Game and
//! GameHighScore included (tests/vectors/gen_game_vectors.py). The fake
//! server gives pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::parser::ParseMode;
use pyrorust::types::{
    Game, InlineKeyboardButton, InlineKeyboardMarkup, Message, MessageMediaType, ReplyMarkup,
};
use pyrorust::{PeerRef, SendGameOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_001_234_567_890;

const REQUESTS: [u32; 3] = [
    functions::messages::SendMedia::CONSTRUCTOR_ID,
    functions::messages::SetGameScore::CONSTRUCTOR_ID,
    functions::messages::GetGameHighScores::CONSTRUCTOR_ID,
];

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

/// The generator's random_id of 0; pyrofork's inputPeerUser in the
/// player's InputUser (D47, same fields, other constructor id).
fn normalise(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    if body[..4] == functions::messages::SendMedia::CONSTRUCTOR_ID.to_le_bytes() {
        let mut q = functions::messages::SendMedia::from_bytes(body).unwrap();
        q.random_id = 0;
        return q.to_bytes();
    }
    let mut out = body.to_vec();
    for i in 0..body.len().saturating_sub(3) {
        if body[i..i + 4] == INPUT_PEER_USER {
            out[i..i + 4].copy_from_slice(&INPUT_USER);
        }
    }
    out
}

fn game(g: &Option<Game>) -> Value {
    let Some(g) = g else { return Value::Null };
    json!([
        g.id,
        g.title,
        g.short_name,
        g.description,
        g.photo.as_ref().map(|p| p.file_id.clone()),
        g.animation.as_ref().map(|a| json!([
            a.info.file_id,
            a.info.file_unique_id,
            a.file_name,
            a.width,
            a.height,
            a.duration,
            a.info.mime_type,
        ])),
    ])
}

fn message(m: Option<Message>) -> Value {
    json!({"message": m.map(|m| json!([
        m.id,
        m.chat.as_ref().map(|c| c.id),
        m.media.map(|k| {
            assert_eq!(k, MessageMediaType::Game);
            "GAME"
        }),
        m.scheduled,
        game(&m.game.map(|g| *g)),
    ]))})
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
    let dir = WorkDir::new("games-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[
                raw_user(7, "Ann", None, false),
                raw_user(9, "Bob", None, false),
            ],
            &[channel(1_234_567_890, 99)],
        )
        .unwrap();
    let vectors: Value = serde_json::from_str(include_str!("vectors/pyrofork_games.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 7);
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
            "send" | "send no message" => message(
                client
                    .send_game(SUPERGROUP, "tetris", SendGameOptions::default())
                    .await
                    .unwrap(),
            ),
            "send every option" => message(
                client
                    .send_game(
                        SUPERGROUP,
                        "snake",
                        SendGameOptions {
                            disable_notification: true,
                            message_thread_id: Some(3),
                            reply_to_message_id: Some(4),
                            protect_content: true,
                            allow_paid_broadcast: true,
                            message_effect_id: Some(77),
                            reply_markup: Some(ReplyMarkup::InlineKeyboard(InlineKeyboardMarkup {
                                inline_keyboard: vec![vec![InlineKeyboardButton::callback(
                                    "Play", "play",
                                )]],
                                ..InlineKeyboardMarkup::default()
                            })),
                            reply_to_chat_id: Some(PeerRef::from(SUPERGROUP)),
                            quote_text: Some("q".into()),
                            parse_mode: Some(ParseMode::Markdown),
                            schedule_date: Some(1_800_000_000),
                            ..SendGameOptions::default()
                        },
                    )
                    .await
                    .unwrap(),
            ),
            "score" => message(
                client
                    .set_game_score(7, 100, false, false, SUPERGROUP, 40)
                    .await
                    .unwrap(),
            ),
            "forced score" => {
                let edited = client
                    .set_game_score(9, 5, true, true, SUPERGROUP, 40)
                    .await
                    .unwrap();
                assert!(edited.is_none());
                json!({"value": true})
            }
            "high scores" | "no high scores" => {
                let (user, id) = if name == "high scores" {
                    (7, 40)
                } else {
                    (9, 41)
                };
                let scores = client
                    .get_game_high_scores(user, SUPERGROUP, id)
                    .await
                    .unwrap();
                json!({"scores": scores.iter().map(|s| json!([
                    s.user.as_ref().map(|u| u.id),
                    s.user.as_ref().and_then(|u| u.first_name.clone()),
                    s.score,
                    s.position,
                ])).collect::<Vec<_>>()})
            }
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
