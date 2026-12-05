//! Pending messages, stopped message drafts and managed bot updates,
//! compared field by field with pyrofork's
//! (tests/vectors/gen_draft_managed_vectors.py): updateUserTyping and
//! updateManagedBot as its dispatcher parses them, with their handler, or
//! none.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod story_json;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use pyrorust::dispatcher::{RawUpdate, Update};
use pyrorust::filters::Filter;
use pyrorust::types::{
    Chat, ChatType, ManagedBotUpdated, MessageDraftStopped, MessageEntity, PendingMessage, User,
};
use pyrorust::{Client, ClientConfig, Dispatcher, Handler};
use pyrorust_tl::{enums, Deserializable};
use serde_json::{json, Value};

use story_json::{upper, user};

fn decode<T: Deserializable>(hex_bytes: &Value) -> T {
    T::from_bytes(&hex::decode(hex_bytes.as_str().unwrap()).unwrap()).unwrap()
}

fn entities(entities: Option<&Vec<MessageEntity>>) -> Value {
    json!(entities.map(|e| e
        .iter()
        .map(|e| json!([
            upper(format!("{:?}", e.kind)),
            e.offset,
            e.length,
            e.user_id
        ]))
        .collect::<Vec<_>>()))
}

fn chat(c: &Chat) -> Value {
    let kind = match c.kind {
        ChatType::Private => "PRIVATE",
        ChatType::Bot => "BOT",
        _ => "OTHER",
    };
    json!([c.id, kind, c.username])
}

fn pending(m: &PendingMessage) -> Value {
    json!({
        "chat": chat(&m.chat),
        "draft_id": m.draft_id,
        "text": m.text,
        "entities": entities(m.entities.as_ref()),
        "message_thread_id": m.message_thread_id,
        "can_stop": m.can_stop,
        "keep_on_stop": m.keep_on_stop,
        "rich_message": m.rich_message.as_ref().map(|r| json!([r.blocks.len(), r.is_rtl, r.is_full])),
    })
}

fn stopped(s: &MessageDraftStopped) -> Value {
    json!({
        "chat": chat(&s.chat),
        "draft_id": s.draft_id,
        "message_thread_id": s.message_thread_id,
    })
}

#[tokio::test]
async fn updates_match_pyrofork() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_draft_managed_updates.json")).unwrap();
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
    let cases = vectors["updates"].as_array().unwrap();
    assert_eq!(cases.len(), 10);
    let client = Client::new(ClientConfig::new("draft-managed-updates", 1, "x"));
    for case in cases {
        let name = case["case"].as_str().unwrap();
        let raw = RawUpdate {
            update: decode(&case["update"]),
            users: users.clone(),
            chats: HashMap::new(),
        };
        let got = match client.parse_update(&raw).await {
            None => Value::Null,
            Some(Update::PendingMessage(m)) => {
                json!({"handler": "PendingMessageHandler", "result": pending(&m)})
            }
            Some(Update::MessageDraftStopped(s)) => {
                json!({"handler": "MessageDraftStoppedHandler", "result": stopped(&s)})
            }
            Some(Update::ManagedBotUpdated(u)) => json!({
                "handler": "ManagedBotUpdatedHandler",
                "result": {"user": user(Some(&u.user)), "bot": user(Some(&u.bot))},
            }),
            other => panic!("{name}: {other:?}"),
        };
        assert_eq!(got, case["parsed"], "{name}");
    }
}

/// Each update reaches its handlers, past their filter, and no other one.
#[tokio::test]
async fn handlers_get_their_updates() {
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let mut d = Dispatcher::default();
    let l = log.clone();
    d.add_handler(
        Handler::managed_bot_updated(
            move |_, u| {
                let l = l.clone();
                async move {
                    l.lock().unwrap().push(format!("managed {}", u.bot.id));
                    Ok(())
                }
            },
            Some(Filter::new(|u: &ManagedBotUpdated| u.bot.id > 0)),
        ),
        0,
    );
    let l = log.clone();
    d.add_handler(
        Handler::pending_message(
            move |_, m| {
                let l = l.clone();
                async move {
                    l.lock().unwrap().push(format!("pending {}", m.draft_id));
                    Ok(())
                }
            },
            Some(Filter::new(|m: &PendingMessage| m.draft_id > 0)),
        ),
        1,
    );
    let l = log.clone();
    d.add_handler(
        Handler::message_draft_stopped(
            move |_, s| {
                let l = l.clone();
                async move {
                    l.lock().unwrap().push(format!("stopped {}", s.draft_id));
                    Ok(())
                }
            },
            Some(Filter::new(|s: &MessageDraftStopped| s.draft_id > 0)),
        ),
        2,
    );
    let client = Client::new(ClientConfig::new("draft-managed-handlers", 1, "x"));
    let raw = RawUpdate {
        update: enums::Update::UpdateConfig,
        users: HashMap::new(),
        chats: HashMap::new(),
    };
    let chat = Chat::new(8, ChatType::Private);
    for id in [0, 3] {
        let managed = Update::ManagedBotUpdated(Box::new(ManagedBotUpdated {
            user: User::default(),
            bot: User {
                id,
                ..User::default()
            },
        }));
        let pending = Update::PendingMessage(Box::new(PendingMessage {
            chat: chat.clone(),
            draft_id: id * 2,
            text: String::new(),
            entities: None,
            message_thread_id: None,
            can_stop: false,
            keep_on_stop: false,
            rich_message: None,
        }));
        let stopped = Update::MessageDraftStopped(Box::new(MessageDraftStopped {
            chat: chat.clone(),
            draft_id: id * 3,
            message_thread_id: None,
        }));
        for update in [&managed, &pending, &stopped] {
            d.dispatch(&client, &raw, Some(update)).await;
        }
    }
    assert_eq!(
        *log.lock().unwrap(),
        ["managed 3", "pending 6", "stopped 9"]
    );
    let names = [
        Handler::managed_bot_updated(|_, _| async { Ok(()) }, None),
        Handler::pending_message(|_, _| async { Ok(()) }, None),
        Handler::message_draft_stopped(|_, _| async { Ok(()) }, None),
    ]
    .iter()
    .map(|h| format!("{h:?}"))
    .collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            "Handler::ManagedBotUpdated",
            "Handler::PendingMessage",
            "Handler::MessageDraftStopped"
        ]
    );
}
