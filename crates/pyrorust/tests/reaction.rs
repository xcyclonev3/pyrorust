//! send_reaction, compared byte for byte with every request pyrofork makes
//! and with what it gives or raises, MessageReactions included
//! (tests/vectors/gen_reaction_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{MessageReactions, ReactionEmoji, ReactionType};
use pyrorust::{ClientError, SendReactionOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{raw_user, responder, started, WorkDir};

const REQUESTS: [u32; 2] = [
    functions::messages::SendReaction::CONSTRUCTOR_ID,
    functions::stories::SendReaction::CONSTRUCTOR_ID,
];

fn described(r: Result<Option<MessageReactions>, ClientError>, story: bool) -> Value {
    let reactions = match r {
        Ok(_) if story => return json!({"value": true}),
        Ok(reactions) => reactions,
        Err(ClientError::InvalidArgument(_)) => return json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
    };
    let Some(reactions) = reactions else {
        return json!({"reactions": null});
    };
    json!({
        "reactions": reactions.reactions.iter().map(|x| json!([
            match x.kind {
                ReactionType::Emoji => "EMOJI",
                ReactionType::CustomEmoji => "CUSTOM_EMOJI",
                ReactionType::Paid => "PAID",
                _ => panic!("unknown kind"),
            },
            x.emoji,
            x.custom_emoji_id,
            x.count,
            x.chosen_order,
        ])).collect::<Vec<_>>(),
        "top_reactors": reactions.top_reactors.iter().map(|t| json!([
            t.amount,
            t.is_top,
            t.is_my,
            t.is_anonymous,
            t.from_user.as_ref().map(|u| u.id),
            t.sender_chat.as_ref().map(|c| c.id),
        ])).collect::<Vec<_>>(),
    })
}

fn options(name: &str) -> SendReactionOptions {
    let thumbs = || ReactionEmoji::from("👍");
    let o = SendReactionOptions {
        message_id: Some(40),
        ..SendReactionOptions::default()
    };
    match name {
        "emoji" => SendReactionOptions {
            emoji: vec![thumbs()],
            ..o
        },
        "custom emoji" => SendReactionOptions {
            emoji: vec![ReactionEmoji::from(5)],
            big: true,
            add_to_recent: true,
            ..o
        },
        "several" => SendReactionOptions {
            message_id: Some(41),
            emoji: vec![thumbs(), ReactionEmoji::from(5)],
            ..o
        },
        "two reaction updates" => SendReactionOptions {
            message_id: Some(42),
            emoji: vec![thumbs()],
            ..o
        },
        "remove" | "remove empty list" => o,
        "message and story" => SendReactionOptions {
            story_id: Some(3),
            emoji: vec![thumbs()],
            ..o
        },
        "story" => SendReactionOptions {
            message_id: None,
            story_id: Some(3),
            emoji: vec![ReactionEmoji::from("🔥")],
            add_to_recent: true,
            ..o
        },
        "neither" => SendReactionOptions {
            emoji: vec![thumbs()],
            ..SendReactionOptions::default()
        },
        other => panic!("unknown case {other}"),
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
    let dir = WorkDir::new("reaction-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(8, "Bob", None, false)], &[])
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_reaction.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 9);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let got = described(
            client.send_reaction(8, options(name)).await,
            name == "story",
        );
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

/// A story reaction without an emoji removes the reaction (reactionEmpty):
/// pyrofork fails to write it (D104). More than one is refused.
#[tokio::test]
async fn story_reactions_without_one_emoji() {
    let serve = responder(|r: &ReceivedRequest| {
        (r.constructor_id() == functions::stories::SendReaction::CONSTRUCTOR_ID).then(|| {
            let answer: enums::Updates = types::Updates {
                updates: vec![],
                users: vec![],
                chats: vec![],
                date: 0,
                seq: 0,
            }
            .into();
            vec![Reply::Result(answer.to_bytes())]
        })
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("reaction-story");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(8, "Bob", None, false)], &[])
        .unwrap();
    let story = SendReactionOptions {
        story_id: Some(3),
        ..SendReactionOptions::default()
    };
    assert_eq!(client.send_reaction(8, story.clone()).await.unwrap(), None);
    let sent = server
        .requests()
        .into_iter()
        .rfind(|r| r.constructor_id() == functions::stories::SendReaction::CONSTRUCTOR_ID)
        .unwrap();
    let expected = functions::stories::SendReaction {
        add_to_recent: false,
        peer: types::InputPeerUser {
            user_id: 8,
            access_hash: 56,
        }
        .into(),
        story_id: 3,
        reaction: enums::Reaction::ReactionEmpty,
    };
    assert_eq!(sent.body, expected.to_bytes());
    let before = server.requests().len();
    let two = SendReactionOptions {
        emoji: vec![ReactionEmoji::from("👍"), ReactionEmoji::from(5)],
        ..story
    };
    let r = client.send_reaction(8, two).await;
    assert!(matches!(r, Err(ClientError::InvalidArgument(_))), "{r:?}");
    assert_eq!(server.requests().len(), before);
}
