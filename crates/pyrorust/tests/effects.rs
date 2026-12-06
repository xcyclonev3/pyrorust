//! get_available_effects, get_custom_emoji_stickers, get_stake_dice_state
//! and send_stake_dice, compared byte for byte with every request pyrofork
//! makes and with what it gives or raises. The fake server gives pyrofork's
//! answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::parser::ParseMode;
use pyrorust::types::{Message, Sticker};
use pyrorust::{ClientError, SendStakeDiceOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_000_000_000_400;
const REQUESTS: [u32; 4] = [
    functions::messages::GetAvailableEffects::CONSTRUCTOR_ID,
    functions::messages::GetCustomEmojiDocuments::CONSTRUCTOR_ID,
    functions::messages::GetEmojiGameInfo::CONSTRUCTOR_ID,
    functions::messages::SendMedia::CONSTRUCTOR_ID,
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

/// The random id and client seed of 0, and pyrofork's empty quote.
fn normalise(body: &[u8]) -> Vec<u8> {
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id != functions::messages::SendMedia::CONSTRUCTOR_ID {
        return body.to_vec();
    }
    let mut q = functions::messages::SendMedia::from_bytes(body).unwrap();
    assert_ne!(q.random_id, 0);
    q.random_id = 0;
    let enums::InputMedia::InputMediaStakeDice(m) = &mut q.media else {
        panic!("not a stake dice")
    };
    assert_eq!(m.client_seed.len(), 32);
    assert_ne!(m.client_seed, [0; 32]);
    m.client_seed = vec![0; 32];
    if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = &mut q.reply_to {
        if r.quote_text.as_deref() == Some("") {
            r.quote_text = None;
        }
    }
    q.to_bytes()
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

fn sent(r: Result<Option<Message>, ClientError>) -> Value {
    let m = r.unwrap();
    json!({"message": m.map(|m| json!([
        m.id,
        m.chat.as_ref().map(|c| c.id),
        m.dice.as_ref().map(|d| d.value),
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
    let dir = WorkDir::new("effects-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(8, "Bob", None, false)], &[supergroup()])
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_effects.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 10);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let stickers = |ids: &[i64]| {
            let client = &client;
            let ids = ids.to_vec();
            async move {
                match client.get_custom_emoji_stickers(&ids).await {
                    Ok(s) => json!({"stickers": s.iter().map(sticker).collect::<Vec<_>>()}),
                    Err(ClientError::UnexpectedAnswer(_)) => json!({"error": "KeyError"}),
                    Err(e) => panic!("unexpected error {e:?}"),
                }
            }
        };
        let got = match name {
            "effects" => {
                let effects = client.get_available_effects().await.unwrap();
                json!({"effects": effects.iter().map(|e| json!([
                    e.id,
                    e.emoji,
                    e.effect_sticker_id,
                    e.sticker.as_ref().map(sticker),
                    e.is_premium,
                    e.static_icon_id,
                    e.effect_animation_id,
                ])).collect::<Vec<_>>()})
            }
            "custom emojis" => stickers(&[200, 201, 202, 100]).await,
            "custom emoji" => stickers(&[200]).await,
            "custom emoji not a sticker" => stickers(&[203]).await,
            "stake dice state" | "stake dice state short" | "stake dice unavailable" => {
                let s = client.get_stake_dice_state().await.unwrap();
                json!({"state": [
                    s.state_hash,
                    s.stake_gram_amount,
                    s.current_streak,
                    s.prize_per_mille,
                    s.streak_prize_per_mille,
                    s.plays_left,
                ]})
            }
            "stake dice" => sent(
                client
                    .send_stake_dice(8, "h1", 1_000_000_000, SendStakeDiceOptions::default())
                    .await,
            ),
            "stake dice every option" => sent(
                client
                    .send_stake_dice(
                        SUPERGROUP,
                        "h2",
                        5,
                        SendStakeDiceOptions {
                            disable_notification: true,
                            message_thread_id: Some(3),
                            reply_to_message_id: Some(4),
                            quote_text: Some("**q**".into()),
                            parse_mode: Some(ParseMode::Html),
                            protect_content: true,
                            message_effect_id: Some(77),
                            ..SendStakeDiceOptions::default()
                        },
                    )
                    .await,
            ),
            "stake dice no message" => sent(
                client
                    .send_stake_dice(8, "h1", 1, SendStakeDiceOptions::default())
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

/// pyrofork's Dice._parse: a stake dice gives the staked and won amounts of its game outcome, any
/// other dice none.
#[test]
fn stake_dice_amounts_come_from_the_game_outcome() {
    let dice = |game_outcome: Option<enums::messages::EmojiGameOutcome>| {
        let enums::Message::Message(mut m) =
            common::raw_message(7, common::peer_user(common::USER_ID), "", false)
        else {
            unreachable!()
        };
        m.media = Some(
            pyrorust_tl::types::MessageMediaDice {
                value: 6,
                emoticon: "🎲".into(),
                game_outcome,
            }
            .into(),
        );
        let message = Message::from_raw(
            &enums::Message::Message(m),
            &Default::default(),
            &Default::default(),
        );
        let d = message.dice.unwrap();
        (d.emoji, d.value, d.stake_gram_amount, d.prize_gram_amount)
    };
    let outcome = pyrorust_tl::types::messages::EmojiGameOutcome {
        seed: vec![1, 2, 3],
        stake_ton_amount: 1_000_000_000,
        ton_amount: 2_500_000_000,
    };
    assert_eq!(
        dice(Some(outcome.into())),
        ("🎲".into(), 6, Some(1_000_000_000), Some(2_500_000_000))
    );
    assert_eq!(dice(None), ("🎲".into(), 6, None, None));
}
