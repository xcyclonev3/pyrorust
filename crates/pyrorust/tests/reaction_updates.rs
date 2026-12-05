//! Reaction updates, compared field by field with pyrofork's
//! (tests/vectors/gen_reaction_update_vectors.py): updateBotMessageReaction
//! and updateBotMessageReactions as its dispatcher parses them, with their
//! handler, or dropped where its parser fails.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod story_json;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use pyrorust::dispatcher::{RawUpdate, Update};
use pyrorust::filters::Filter;
use pyrorust::types::{
    Chat, ChatType, MessageReactionCountUpdated, MessageReactionUpdated, Reaction, ReactionType,
};
use pyrorust::{Client, ClientConfig, Dispatcher, Handler};
use pyrorust_tl::{enums, Deserializable};
use serde_json::{json, Value};

use story_json::{chat, user};

fn decode<T: Deserializable>(hex_bytes: &Value) -> T {
    T::from_bytes(&hex::decode(hex_bytes.as_str().unwrap()).unwrap()).unwrap()
}

fn reactions(reactions: &[Reaction]) -> Value {
    json!(reactions
        .iter()
        .map(|r| json!({
            "type": match r.kind {
                ReactionType::Emoji => "EMOJI",
                ReactionType::CustomEmoji => "CUSTOM_EMOJI",
                ReactionType::Paid => "PAID",
                _ => "OTHER",
            },
            "emoji": r.emoji,
            "custom_emoji_id": r.custom_emoji_id,
            "count": r.count,
            "chosen_order": r.chosen_order,
        }))
        .collect::<Vec<_>>())
}

fn updated(u: &MessageReactionUpdated) -> Value {
    json!({
        "id": u.id,
        "from_user": user(u.from_user.as_ref()),
        "actor_chat": chat(u.actor_chat.as_ref()),
        "date": u.date,
        "chat": chat(Some(&u.chat)),
        "old_reaction": reactions(&u.old_reaction),
        "new_reaction": reactions(&u.new_reaction),
    })
}

fn count_updated(u: &MessageReactionCountUpdated) -> Value {
    json!({
        "chat": chat(Some(&u.chat)),
        "message_id": u.message_id,
        "date": u.date,
        "reactions": reactions(&u.reactions),
    })
}

#[tokio::test]
async fn updates_match_pyrofork() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_reaction_updates.json")).unwrap();
    let users: HashMap<i64, enums::User> = vectors["users"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            let user: enums::User = decode(u);
            let id = match &user {
                enums::User::User(u) => u.id,
                enums::User::UserEmpty(u) => u.id,
            };
            (id, user)
        })
        .collect();
    let chats: HashMap<i64, enums::Chat> = vectors["chats"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let chat: enums::Chat = decode(c);
            let id = match &chat {
                enums::Chat::Chat(c) => c.id,
                enums::Chat::Channel(c) => c.id,
                other => panic!("{other:?}"),
            };
            (id, chat)
        })
        .collect();
    let cases = vectors["updates"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
    let client = Client::new(ClientConfig::new("reaction-updates", 1, "x"));
    for case in cases {
        let name = case["case"].as_str().unwrap();
        let raw = RawUpdate {
            update: decode(&case["update"]),
            users: users.clone(),
            chats: chats.clone(),
        };
        let got = match client.parse_update(&raw).await {
            None => Value::Null,
            Some(Update::MessageReactionUpdated(u)) => json!({
                "handler": "MessageReactionUpdatedHandler",
                "result": updated(&u),
            }),
            Some(Update::MessageReactionCountUpdated(u)) => json!({
                "handler": "MessageReactionCountUpdatedHandler",
                "result": count_updated(&u),
            }),
            other => panic!("{name}: {other:?}"),
        };
        assert_eq!(got, case["parsed"], "{name}");
    }
}

/// pyrofork keeps an empty reaction among a user's reactions as `None`;
/// pyrorust leaves it out (D143).
#[test]
fn empty_reactions_are_left_out() {
    let update = pyrorust_tl::types::UpdateBotMessageReaction {
        peer: pyrorust_tl::types::PeerUser { user_id: 8 }.into(),
        msg_id: 1,
        date: 2,
        actor: pyrorust_tl::types::PeerUser { user_id: 8 }.into(),
        old_reactions: vec![enums::Reaction::ReactionEmpty],
        new_reactions: vec![
            enums::Reaction::ReactionEmpty,
            enums::Reaction::ReactionPaid,
        ],
        qts: 3,
    };
    let users = HashMap::from([(8, common::raw_user(8, "Bob", None, false))]);
    let u = MessageReactionUpdated::from_raw(&update, &users, &HashMap::new()).unwrap();
    assert!(u.old_reaction.is_empty());
    assert_eq!(reactions(&u.new_reaction)[0]["type"], "PAID");
    assert_eq!(u.new_reaction.len(), 1);
}

/// Each update reaches its handlers, past their filter, and no other one.
#[tokio::test]
async fn handlers_get_their_updates() {
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let mut d = Dispatcher::default();
    let l = log.clone();
    d.add_handler(
        Handler::message_reaction_updated(
            move |_, u| {
                let l = l.clone();
                async move {
                    l.lock().unwrap().push(format!("reaction {}", u.id));
                    Ok(())
                }
            },
            Some(Filter::new(|u: &MessageReactionUpdated| u.id > 0)),
        ),
        0,
    );
    let l = log.clone();
    d.add_handler(
        Handler::message_reaction_count_updated(
            move |_, u| {
                let l = l.clone();
                async move {
                    l.lock().unwrap().push(format!("count {}", u.message_id));
                    Ok(())
                }
            },
            Some(Filter::new(|u: &MessageReactionCountUpdated| {
                u.message_id > 0
            })),
        ),
        1,
    );
    let client = Client::new(ClientConfig::new("reaction-handlers", 1, "x"));
    let raw = RawUpdate {
        update: enums::Update::UpdateConfig,
        users: HashMap::new(),
        chats: HashMap::new(),
    };
    for id in [0, 3] {
        let reaction = Update::MessageReactionUpdated(Box::new(MessageReactionUpdated {
            id,
            from_user: None,
            actor_chat: None,
            date: None,
            chat: Chat::new(8, ChatType::Private),
            old_reaction: vec![],
            new_reaction: vec![],
        }));
        let count = Update::MessageReactionCountUpdated(Box::new(MessageReactionCountUpdated {
            chat: Chat::new(8, ChatType::Private),
            message_id: id * 2,
            date: None,
            reactions: vec![],
        }));
        d.dispatch(&client, &raw, Some(&reaction)).await;
        d.dispatch(&client, &raw, Some(&count)).await;
    }
    assert_eq!(*log.lock().unwrap(), ["reaction 3", "count 6"]);
    assert_eq!(
        format!(
            "{:?}",
            Handler::message_reaction_updated(|_, _| async { Ok(()) }, None)
        ),
        "Handler::MessageReactionUpdated"
    );
    assert_eq!(
        format!(
            "{:?}",
            Handler::message_reaction_count_updated(|_, _| async { Ok(()) }, None)
        ),
        "Handler::MessageReactionCountUpdated"
    );
}
