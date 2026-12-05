//! Guest queries, compared field by field with pyrofork's
//! (tests/vectors/gen_guest_query_vectors.py): updateBotGuestChatQuery as
//! its dispatcher parses it, with its handler, and the request and result
//! of its `answer`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod story_json;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use pyrorust::dispatcher::{RawUpdate, Update};
use pyrorust::filters::Filter;
use pyrorust::types::{
    GuestQuery, InlineQueryResult, InlineQueryResultArticle, InputTextMessageContent, Message,
};
use pyrorust::{Client, ClientConfig, Dispatcher, Handler};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{responder, WorkDir};
use story_json::{chat, client, user};

fn decode<T: Deserializable>(hex_bytes: &Value) -> T {
    T::from_bytes(&hex::decode(hex_bytes.as_str().unwrap()).unwrap()).unwrap()
}

fn message(m: &Message) -> Value {
    json!([
        m.id,
        chat(m.chat.as_deref()),
        user(m.from_user.as_ref()),
        m.text,
        m.reply_to_message_id
    ])
}

fn guest_query(q: &GuestQuery) -> Value {
    json!({
        "id": q.id.to_string(),
        "message": message(&q.message),
        "reference_messages": q.reference_messages.as_ref().map(|r| r.iter().map(message).collect::<Vec<_>>()),
    })
}

#[tokio::test]
async fn queries_match_pyrofork() {
    let serve = responder(|r: &ReceivedRequest| {
        (r.constructor_id() == functions::messages::SetBotGuestChatResult::CONSTRUCTOR_ID).then(
            || {
                let id: enums::InputBotInlineMessageID = types::InputBotInlineMessageID64 {
                    dc_id: 2,
                    owner_id: 5,
                    id: 6,
                    access_hash: -7,
                }
                .into();
                vec![Reply::Result(id.to_bytes())]
            },
        )
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("guest-queries");
    let client = client(&server, &dir).await;
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_guest_queries.json")).unwrap();
    let users: HashMap<i64, enums::User> = vectors["users"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            let enums::User::User(user) = decode(u) else {
                panic!("not a user")
            };
            (user.id, enums::User::User(user))
        })
        .collect();
    let chats: HashMap<i64, enums::Chat> = vectors["chats"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let enums::Chat::Channel(chat) = decode(c) else {
                panic!("not a channel")
            };
            (chat.id, enums::Chat::Channel(chat))
        })
        .collect();
    let article: InlineQueryResult = InlineQueryResultArticle {
        id: Some("7".into()),
        title: "Title".into(),
        input_message_content: Some(InputTextMessageContent::new("**hi**").into()),
        description: Some("d".into()),
        ..InlineQueryResultArticle::default()
    }
    .into();
    let cases = vectors["updates"].as_array().unwrap();
    assert_eq!(cases.len(), 3);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        let raw = RawUpdate {
            update: decode(&case["update"]),
            users: users.clone(),
            chats: chats.clone(),
        };
        let Some(Update::GuestQuery(q)) = client.parse_update(&raw).await else {
            panic!("{name}: not a guest query");
        };
        assert_eq!(case["handler"], "GuestQueryHandler", "{name}: handler");
        assert_eq!(guest_query(&q), case["result"], "{name}: result");
        let before = server.requests().len();
        assert_eq!(
            q.answer(&client, &article).await.unwrap(),
            case["answer"],
            "{name}: answer"
        );
        let sent: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| {
                r.constructor_id() == functions::messages::SetBotGuestChatResult::CONSTRUCTOR_ID
            })
            .map(|r| hex::encode(&r.body))
            .collect();
        assert_eq!(json!(sent), case["requests"], "{name}: requests");
    }
}

/// A query reaches its handlers, past their filter, and no other one.
#[tokio::test]
async fn handlers_get_their_queries() {
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let mut d = Dispatcher::default();
    let l = log.clone();
    d.add_handler(
        Handler::guest_query(
            move |_, q| {
                let l = l.clone();
                async move {
                    l.lock().unwrap().push(format!("guest {}", q.id));
                    Ok(())
                }
            },
            Some(Filter::new(|q: &GuestQuery| q.id > 0)),
        ),
        0,
    );
    let l = log.clone();
    d.add_handler(
        Handler::widget_query(
            move |_, q| {
                let l = l.clone();
                async move {
                    l.lock().unwrap().push(format!("widget {}", q.id));
                    Ok(())
                }
            },
            None,
        ),
        1,
    );
    let client = Client::new(ClientConfig::new("guest-handlers", 1, "x"));
    let raw = RawUpdate {
        update: enums::Update::UpdateConfig,
        users: HashMap::new(),
        chats: HashMap::new(),
    };
    for id in [0, 3] {
        let query = Update::GuestQuery(Box::new(GuestQuery {
            id,
            message: Message::default(),
            reference_messages: None,
        }));
        d.dispatch(&client, &raw, Some(&query)).await;
    }
    assert_eq!(*log.lock().unwrap(), ["guest 3"]);
    assert_eq!(
        format!("{:?}", Handler::guest_query(|_, _| async { Ok(()) }, None)),
        "Handler::GuestQuery"
    );
}
