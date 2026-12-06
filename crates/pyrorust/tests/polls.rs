//! Polls: parsed as pyrofork's Poll._parse (a message's poll) and
//! Poll._parse_update (updateMessagePoll) do,
//! and handed to the poll handler.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::HashMap;

use pyrorust::types::{Chat, ChatType, Message, MessageEntity, Poll, PollMedia, PollType};
use pyrorust::{Handler, RawUpdate, Update};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, Reply};
use pyrorust_tl::{enums, types, Deserializable, Serializable};
use serde_json::{json, Value};

use common::{peer_user, raw_message, responder, started, WorkDir};

fn decode<T: Deserializable>(hex_str: &Value) -> T {
    T::from_bytes(&hex::decode(hex_str.as_str().unwrap()).unwrap()).unwrap()
}

/// pyrofork's enum names: the Rust variant in SCREAMING_SNAKE_CASE.
fn screaming(debug: String) -> String {
    let mut out = String::new();
    for (i, c) in debug.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

fn entities(es: &[MessageEntity]) -> Value {
    es.iter()
        .map(|e| json!([screaming(format!("{:?}", e.kind)), e.offset, e.length]))
        .collect()
}

fn media(m: &Option<PollMedia>) -> Value {
    let Some(m) = m else { return Value::Null };
    match m {
        PollMedia::Photo(p) => json!(["Photo", p.file_id, p.file_unique_id, p.ttl_seconds]),
        PollMedia::Location(l) => json!(["Location", l.longitude, l.latitude]),
        PollMedia::Venue(v) => json!(["Venue", v.title, v.address]),
        PollMedia::Animation(x) => json!(["Animation", x.info.file_id, x.info.file_unique_id]),
        PollMedia::Sticker(x) => json!(["Sticker", x.info.file_id, x.info.file_unique_id]),
        PollMedia::Video(x) => json!(["Video", x.info.file_id, x.info.file_unique_id]),
        PollMedia::Voice(x) => json!(["Voice", x.info.file_id, x.info.file_unique_id]),
        PollMedia::Audio(x) => json!(["Audio", x.info.file_id, x.info.file_unique_id]),
        PollMedia::Document(x) => json!(["Document", x.info.file_id, x.info.file_unique_id]),
        other => panic!("{other:?}"),
    }
}

fn chat(c: &Option<Chat>) -> Value {
    let Some(c) = c else { return Value::Null };
    let kind = match c.kind {
        ChatType::Private => "PRIVATE",
        ChatType::Group => "GROUP",
        ChatType::Channel => "CHANNEL",
        other => panic!("{other:?}"),
    };
    json!([c.id, kind])
}

fn poll(p: &Poll) -> Value {
    let options: Vec<Value> = p
        .options
        .iter()
        .map(|o| {
            json!({
                "text": o.text, "voter_count": o.voter_count,
                "data": o.data.as_ref().map(hex::encode), "entities": entities(&o.entities),
                "media": media(&o.media), "author": chat(&o.author),
                "addition_date": o.addition_date,
            })
        })
        .collect();
    json!({
        "id": p.id, "question": p.question, "options": options,
        "question_entities": entities(&p.question_entities),
        "total_voter_count": p.total_voter_count, "is_closed": p.is_closed,
        "is_anonymous": p.is_anonymous,
        "type": p.kind.map(|k| match k {
            PollType::Regular => "REGULAR",
            PollType::Quiz => "QUIZ",
            _ => unreachable!("a variant this test doesn't know"),
        }),
        "allows_multiple_answers": p.allows_multiple_answers,
        "chosen_option_id": p.chosen_option_id, "correct_option_id": p.correct_option_id,
        "explanation": p.explanation,
        "explanation_entities": p.explanation_entities.as_deref().map(entities),
        "open_period": p.open_period, "close_date": p.close_date,
        "recent_voters": p.recent_voters.as_ref().map(|v| v.iter().map(|u| u.id).collect::<Vec<_>>()),
        "media": media(&p.media), "correct_option_ids": p.correct_option_ids,
        "explanation_media": media(&p.explanation_media),
        "allows_revoting": p.allows_revoting,
        "allows_adding_options": p.allows_adding_options,
        "shuffle_options": p.shuffle_options,
        "hide_results_until_closes": p.hide_results_until_closes,
        "members_only": p.members_only, "country_codes": p.country_codes,
        "is_creator": p.is_creator, "has_unread_votes": p.has_unread_votes,
        "can_view_statistics": p.can_view_statistics,
    })
}

/// What pyrofork gives, in pyrorust's shape: no entities are an empty list, and
/// a voter missing from the users is left out instead of kept as `None`.
fn normalized(mut want: Value) -> Value {
    if want["question_entities"].is_null() {
        want["question_entities"] = json!([]);
    }
    for o in want["options"].as_array_mut().unwrap() {
        if o["entities"].is_null() {
            o["entities"] = json!([]);
        }
    }
    if let Some(voters) = want["recent_voters"].as_array_mut() {
        voters.retain(|v| !v.is_null());
    }
    want
}

#[test]
fn polls_parse_like_pyrofork() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("vectors/pyrofork_polls.json")).unwrap();
    for case in &cases {
        let name = case["case"].as_str().unwrap();
        let users: HashMap<i64, enums::User> = case["users"]
            .as_array()
            .unwrap()
            .iter()
            .map(|u| {
                let u: enums::User = decode(u);
                let enums::User::User(x) = &u else { panic!() };
                (x.id, u)
            })
            .collect();
        let chats: HashMap<i64, enums::Chat> = case["chats"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                let c: enums::Chat = decode(c);
                let id = match &c {
                    enums::Chat::Chat(x) => x.id,
                    enums::Chat::Channel(x) => x.id,
                    other => panic!("{other:?}"),
                };
                (id, c)
            })
            .collect();
        let got = match case["kind"].as_str().unwrap() {
            "media" => {
                let enums::Message::Message(mut m) = raw_message(1, peer_user(7), "", false) else {
                    panic!()
                };
                m.media = Some(decode(&case["raw"]));
                let message = Message::from_raw(&enums::Message::Message(m), &users, &chats);
                assert_eq!(
                    message.media,
                    Some(pyrorust::types::MessageMediaType::Poll),
                    "{name}"
                );
                *message.poll.expect(name)
            }
            _ => {
                let raw = RawUpdate {
                    update: decode(&case["raw"]),
                    users,
                    chats,
                };
                match Update::parse(&raw).unwrap() {
                    Update::Poll(p) => *p,
                    other => panic!("{name}: {other:?}"),
                }
            }
        };
        assert_eq!(poll(&got), normalized(case["poll"].clone()), "{name}");
    }
    assert_eq!(cases.len(), 13);
}

#[tokio::test]
async fn the_handler_gets_poll_updates() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("poll-handler");
    let client = started(&server, &dir).await;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    client.add_handler(
        Handler::poll(
            move |_client, p: Poll| {
                let tx = tx.clone();
                async move {
                    let _ = tx.send(format!("poll {} {:?}", p.id, p.total_voter_count));
                    Ok(())
                }
            },
            None,
        ),
        0,
    );
    let updates: enums::Updates = types::Updates {
        updates: vec![types::UpdateMessagePoll {
            peer: None,
            msg_id: None,
            top_msg_id: None,
            poll_id: 42,
            poll: None,
            results: types::PollResults {
                min: false,
                has_unread_votes: false,
                can_view_stats: false,
                results: None,
                total_voters: Some(3),
                recent_voters: None,
                solution: None,
                solution_entities: None,
                solution_media: None,
            }
            .into(),
        }
        .into()],
        users: vec![],
        chats: vec![],
        date: common::DATE,
        seq: 0,
    }
    .into();
    assert!(server.push(Reply::Body(updates.to_bytes())));
    assert_eq!(common::next(&mut rx).await, "poll 42 Some(3)");
    client.stop().await;
}

/// Empty vectors that pyrofork reads as `None` (`or None`, `if entities`):
/// Telegram may send them, pyrofork never writes them.
#[test]
fn empty_vectors_are_none() {
    let raw_poll: enums::Poll = types::Poll {
        id: 1,
        closed: false,
        public_voters: false,
        multiple_choice: false,
        quiz: true,
        open_answers: false,
        revoting_disabled: false,
        shuffle_answers: false,
        hide_results_until_close: false,
        creator: false,
        subscribers_only: false,
        question: types::TextWithEntities {
            text: "Q".into(),
            entities: vec![],
        }
        .into(),
        answers: vec![],
        close_period: None,
        close_date: None,
        countries_iso2: Some(vec![]),
        hash: 0,
    }
    .into();
    let results: enums::PollResults = types::PollResults {
        min: false,
        has_unread_votes: false,
        can_view_stats: false,
        results: Some(vec![]),
        total_voters: None,
        recent_voters: Some(vec![]),
        solution: Some(String::new()),
        solution_entities: Some(vec![]),
        solution_media: None,
    }
    .into();
    let p = Poll::from_raw(&raw_poll, &results, None, &HashMap::new(), &HashMap::new());
    assert_eq!(p.country_codes, None);
    assert_eq!(p.explanation_entities, None);
    assert_eq!(p.recent_voters, None);
    assert_eq!(p.explanation.as_deref(), Some(""));
}
