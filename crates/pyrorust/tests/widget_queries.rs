//! Widget queries, compared field by field with pyrofork's: the three updates as its
//! dispatcher parses them, with their handler, and the requests of their
//! `answer`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod story_json;
mod wallet_json;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use pyrorust::dispatcher::{RawUpdate, Update};
use pyrorust::filters::Filter;
use pyrorust::types::{SharedWidgetQuery, WidgetQuery, WidgetQueryType, WidgetQueryWallet};
use pyrorust::{Client, ClientConfig, Dispatcher, Handler};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{raw_user, responder, WorkDir};
use story_json::{channel, chat, client, user};
use wallet_json as w;

fn wallet(wallet: &WidgetQueryWallet) -> Value {
    json!({
        "address": wallet.address,
        "amount": wallet.amount,
        "public_key": wallet.public_key,
        "state_init": wallet.state_init,
    })
}

fn query_type(t: &WidgetQueryType) -> Value {
    match t {
        WidgetQueryType::Data(d) => json!({"wallet_card": w::card(d.wallet_card.as_ref())}),
        WidgetQueryType::SignData(s) => {
            json!({"wallet": wallet(&s.wallet), "sign_data": s.sign_data})
        }
        WidgetQueryType::SentTransaction(s) => {
            json!({"wallet": wallet(&s.wallet), "msg_hash": s.msg_hash})
        }
        _ => unreachable!("a variant this test doesn't know"),
    }
}

/// pyrofork's data: text when it is UTF-8, else bytes (hex here).
fn data(bytes: &[u8], text: Option<&str>) -> Value {
    json!(text.map_or_else(|| hex::encode(bytes), str::to_string))
}

fn widget_query(q: &WidgetQuery) -> Value {
    json!({
        "id": q.id.to_string(),
        "from_user": user(q.from_user.as_ref()),
        "chat_instance": q.chat_instance.to_string(),
        "type": query_type(&q.r#type),
        "data": data(&q.data, q.data_str()),
        "chat": chat(q.chat.as_ref()),
        "message_id": q.message_id,
        "inline_message_id": q.inline_message_id,
        "chat_type": q.chat_type,
        "widget_id": q.widget_id,
    })
}

fn shared_widget_query(q: &SharedWidgetQuery) -> Value {
    json!({
        "id": q.id.to_string(),
        "from_user": user(q.from_user.as_ref()),
        "type": query_type(&q.r#type),
        "data": data(&q.data, q.data_str()),
        "widget_id": q.widget_id,
    })
}

#[tokio::test]
async fn queries_match_pyrofork() {
    let serve = responder(|r: &ReceivedRequest| {
        (r.constructor_id() == functions::messages::SetBotWidgetQueryAnswer::CONSTRUCTOR_ID)
            .then(|| vec![Reply::Result(true.to_bytes())])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("widget-queries");
    let client = client(&server, &dir).await;
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_widget_queries.json")).unwrap();
    let cases = vectors["updates"].as_array().unwrap();
    assert_eq!(cases.len(), 11);
    let users = HashMap::from([
        (8, raw_user(8, "Bob", Some("bob"), false)),
        (9, raw_user(9, "Cid", None, false)),
    ]);
    let mut stories = channel(400, 4);
    if let enums::Chat::Channel(c) = &mut stories {
        c.title = "Stories".into();
        c.broadcast = true;
        c.megagroup = false;
    }
    let chats = HashMap::from([(400, stories)]);
    for (case, answers) in cases.iter().zip(vectors["answers"].as_array().unwrap()) {
        let name = case["case"].as_str().unwrap();
        let raw = RawUpdate {
            update: enums::Update::from_bytes(
                &hex::decode(case["update"].as_str().unwrap()).unwrap(),
            )
            .unwrap(),
            users: users.clone(),
            chats: chats.clone(),
        };
        let before = server.requests().len();
        let (handler, got) = match client.parse_update(&raw).await {
            Some(Update::WidgetQuery(q)) => {
                assert!(q.answer(&client, Some(name)).await.unwrap());
                assert!(q.answer(&client, None).await.unwrap());
                ("WidgetQueryHandler", widget_query(&q))
            }
            Some(Update::SharedWidgetQuery(q)) => {
                assert!(q.answer(&client, Some(name)).await.unwrap());
                assert!(q.answer(&client, None).await.unwrap());
                ("SharedWidgetQueryHandler", shared_widget_query(&q))
            }
            other => panic!("{name}: {other:?}"),
        };
        assert_eq!(handler, case["handler"], "{name}: handler");
        assert_eq!(got, case["result"], "{name}: result");
        let sent: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| {
                r.constructor_id() == functions::messages::SetBotWidgetQueryAnswer::CONSTRUCTOR_ID
            })
            .map(|r| hex::encode(&r.body))
            .collect();
        assert_eq!(json!(sent), *answers, "{name}: answers");
    }
}

/// Each query reaches its handlers, past their filter, and no other one.
#[tokio::test]
async fn handlers_get_their_queries() {
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let mut d = Dispatcher::default();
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
            Some(Filter::new(|q: &WidgetQuery| q.id > 0)),
        ),
        0,
    );
    let l = log.clone();
    d.add_handler(
        Handler::shared_widget_query(
            move |_, q| {
                let l = l.clone();
                async move {
                    l.lock().unwrap().push(format!("shared {}", q.id));
                    Ok(())
                }
            },
            Some(Filter::new(|q: &SharedWidgetQuery| q.id > 0)),
        ),
        1,
    );
    let client = Client::new(ClientConfig::new("widget-handlers", 1, "x"));
    let raw = RawUpdate {
        update: enums::Update::UpdateConfig,
        users: HashMap::new(),
        chats: HashMap::new(),
    };
    for id in [0, 3] {
        let widget = Update::WidgetQuery(Box::new(WidgetQuery {
            id,
            ..WidgetQuery::default()
        }));
        let shared = Update::SharedWidgetQuery(Box::new(SharedWidgetQuery {
            id: id * 2,
            ..SharedWidgetQuery::default()
        }));
        d.dispatch(&client, &raw, Some(&widget)).await;
        d.dispatch(&client, &raw, Some(&shared)).await;
    }
    assert_eq!(*log.lock().unwrap(), ["widget 3", "shared 6"]);
    assert_eq!(
        format!("{:?}", Handler::widget_query(|_, _| async { Ok(()) }, None)),
        "Handler::WidgetQuery"
    );
    assert_eq!(
        format!(
            "{:?}",
            Handler::shared_widget_query(|_, _| async { Ok(()) }, None)
        ),
        "Handler::SharedWidgetQuery"
    );
}
