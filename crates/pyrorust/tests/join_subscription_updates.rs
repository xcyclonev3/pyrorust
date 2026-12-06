//! Chat join results and user subscription updates, compared field by field
//! with pyrofork's:
//! updateJoinChatWebViewDecision and updateBotStarsSubscription as its
//! dispatcher parses them, with their handler.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod story_json;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use pyrorust::dispatcher::{RawUpdate, Update};
use pyrorust::filters::Filter;
use pyrorust::types::{
    Chat, ChatJoinResult, ChatJoinResultType, ChatType, User, UserSubscriptionUpdated,
};
use pyrorust::{Client, ClientConfig, Dispatcher, Handler};
use pyrorust_tl::{enums, Deserializable};
use serde_json::{json, Value};

use story_json::{chat, user};

fn decode<T: Deserializable>(hex_bytes: &Value) -> T {
    T::from_bytes(&hex::decode(hex_bytes.as_str().unwrap()).unwrap()).unwrap()
}

fn join_result(r: &ChatJoinResult) -> Value {
    json!({
        "chat": chat(Some(&r.chat)),
        "query_id": r.query_id,
        "type": match r.r#type {
            ChatJoinResultType::Approved => "APPROVED",
            ChatJoinResultType::Declined => "DECLINED",
            ChatJoinResultType::Queued => "QUEUED",
            ChatJoinResultType::WebApp => "WEB_APP",
            _ => unreachable!("a variant this test doesn't know"),
        },
        "url": r.url,
    })
}

fn subscription(s: &UserSubscriptionUpdated) -> Value {
    json!({
        "user": user(Some(&s.user)),
        // pyrofork's payload: text when it is UTF-8, else bytes (hex here).
        "payload": s.payload_str().map_or_else(|| hex::encode(&s.payload), str::to_string),
        "is_canceled": s.is_canceled,
        "is_restored": s.is_restored,
        "is_payment_failed": s.is_payment_failed,
    })
}

#[tokio::test]
async fn updates_match_pyrofork() {
    let vectors: Value = serde_json::from_str(include_str!(
        "vectors/pyrofork_join_subscription_updates.json"
    ))
    .unwrap();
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
    assert_eq!(cases.len(), 10);
    let client = Client::new(ClientConfig::new("join-subscription-updates", 1, "x"));
    for case in cases {
        let name = case["case"].as_str().unwrap();
        let raw = RawUpdate {
            update: decode(&case["update"]),
            users: users.clone(),
            chats: chats.clone(),
        };
        let (handler, got) = match client.parse_update(&raw).await {
            Some(Update::ChatJoinResult(r)) => ("ChatJoinResultHandler", join_result(&r)),
            Some(Update::UserSubscriptionUpdated(s)) => {
                ("UserSubscriptionUpdatedHandler", subscription(&s))
            }
            other => panic!("{name}: {other:?}"),
        };
        assert_eq!(handler, case["handler"], "{name}: handler");
        assert_eq!(got, case["result"], "{name}: result");
    }
}

/// Each update reaches its handlers, past their filter, and no other one.
#[tokio::test]
async fn handlers_get_their_updates() {
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let mut d = Dispatcher::default();
    let l = log.clone();
    d.add_handler(
        Handler::chat_join_result(
            move |_, r| {
                let l = l.clone();
                async move {
                    l.lock().unwrap().push(format!("join {}", r.query_id));
                    Ok(())
                }
            },
            Some(Filter::new(|r: &ChatJoinResult| r.query_id > 0)),
        ),
        0,
    );
    let l = log.clone();
    d.add_handler(
        Handler::user_subscription_updated(
            move |_, s| {
                let l = l.clone();
                async move {
                    l.lock()
                        .unwrap()
                        .push(format!("subscription {}", s.user.id));
                    Ok(())
                }
            },
            Some(Filter::new(|s: &UserSubscriptionUpdated| s.user.id > 0)),
        ),
        1,
    );
    let client = Client::new(ClientConfig::new("join-subscription-handlers", 1, "x"));
    let raw = RawUpdate {
        update: enums::Update::UpdateConfig,
        users: HashMap::new(),
        chats: HashMap::new(),
    };
    for id in [0, 3] {
        let join = Update::ChatJoinResult(Box::new(ChatJoinResult {
            chat: Chat::new(-12, ChatType::Group),
            query_id: id,
            r#type: ChatJoinResultType::Queued,
            url: None,
        }));
        let subscription = Update::UserSubscriptionUpdated(Box::new(UserSubscriptionUpdated {
            user: User {
                id: id * 2,
                ..User::default()
            },
            payload: vec![],
            is_canceled: true,
            is_restored: false,
            is_payment_failed: false,
        }));
        d.dispatch(&client, &raw, Some(&join)).await;
        d.dispatch(&client, &raw, Some(&subscription)).await;
    }
    assert_eq!(*log.lock().unwrap(), ["join 3", "subscription 6"]);
    assert_eq!(
        format!(
            "{:?}",
            Handler::chat_join_result(|_, _| async { Ok(()) }, None)
        ),
        "Handler::ChatJoinResult"
    );
    assert_eq!(
        format!(
            "{:?}",
            Handler::user_subscription_updated(|_, _| async { Ok(()) }, None)
        ),
        "Handler::UserSubscriptionUpdated"
    );
}
