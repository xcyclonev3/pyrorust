//! Inline queries and chosen inline results: parsed as pyrofork's
//! InlineQuery._parse / ChosenInlineResult._parse do
//! (tests/vectors/gen_inline_update_vectors.py), and handed to their handlers.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::HashMap;

use pyrorust::types::{pack_inline_message_id, ChatType, ChosenInlineResult, InlineQuery, User};
use pyrorust::{Handler, RawUpdate, Update};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, Reply};
use pyrorust_tl::{enums, types, Deserializable, Serializable};
use serde_json::{json, Value};

use common::{raw_user, responder, started, WorkDir};

fn parse(case: &Value) -> Update {
    let update =
        enums::Update::from_bytes(&hex::decode(case["update"].as_str().unwrap()).unwrap()).unwrap();
    let users: HashMap<i64, enums::User> = case["users"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            let u = enums::User::from_bytes(&hex::decode(u.as_str().unwrap()).unwrap()).unwrap();
            let enums::User::User(x) = &u else { panic!() };
            (x.id, u)
        })
        .collect();
    let raw = RawUpdate {
        update,
        users,
        chats: HashMap::new(),
    };
    Update::parse(&raw).unwrap()
}

fn user(u: &User) -> Value {
    json!({"id": u.id, "first_name": u.first_name, "username": u.username})
}

fn chat_type(t: Option<ChatType>) -> Value {
    match t {
        None => Value::Null,
        Some(ChatType::Bot) => "BOT".into(),
        Some(ChatType::Private) => "PRIVATE".into(),
        Some(ChatType::Group) => "GROUP".into(),
        Some(ChatType::Supergroup) => "SUPERGROUP".into(),
        Some(ChatType::Channel) => "CHANNEL".into(),
        Some(other) => panic!("{other:?}"),
    }
}

#[test]
fn updates_parse_like_pyrofork() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("vectors/pyrofork_inline_updates.json")).unwrap();
    let mut checked = 0;
    for case in &cases {
        let name = case["case"].as_str().unwrap();
        let location = |l: &Option<pyrorust::types::Location>| match l {
            Some(l) => json!([l.longitude, l.latitude, l.horizontal_accuracy]),
            None => Value::Null,
        };
        match parse(case) {
            Update::InlineQuery(q) => {
                assert_eq!(case["kind"], "inline_query", "{name}");
                assert_eq!(json!(q.id), case["id"], "{name}");
                assert_eq!(user(&q.from_user), case["from_user"], "{name}");
                assert_eq!(json!(q.query), case["query"], "{name}");
                assert_eq!(json!(q.offset), case["offset"], "{name}");
                assert_eq!(chat_type(q.chat_type), case["chat_type"], "{name}");
                assert_eq!(location(&q.location), case["location"], "{name}");
            }
            Update::ChosenInlineResult(r) => {
                assert_eq!(case["kind"], "chosen_inline_result", "{name}");
                assert_eq!(json!(r.result_id), case["result_id"], "{name}");
                assert_eq!(user(&r.from_user), case["from_user"], "{name}");
                assert_eq!(json!(r.query), case["query"], "{name}");
                assert_eq!(location(&r.location), case["location"], "{name}");
                let mut want = case["inline_message_id"].clone();
                if name == "inline message 64" {
                    // pyrofork packs 32-bit ids only; pyrorust both (D65).
                    assert_eq!(want, Value::Null);
                    let id: enums::InputBotInlineMessageID = types::InputBotInlineMessageID64 {
                        dc_id: 4,
                        owner_id: 9,
                        id: 77,
                        access_hash: -5,
                    }
                    .into();
                    want = pack_inline_message_id(&id).into();
                }
                assert_eq!(json!(r.inline_message_id), want, "{name}");
            }
            other => panic!("{name}: {other:?}"),
        }
        checked += 1;
    }
    assert_eq!(checked, 14);
}

#[tokio::test]
async fn handlers_get_their_updates() {
    let server = FakeServer::start(TransportKind::Abridged, responder(|_| None))
        .await
        .unwrap();
    let dir = WorkDir::new("inline-updates-handlers");
    let client = started(&server, &dir).await;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let queries = tx.clone();
    client.add_handler(
        Handler::inline_query(
            move |_client, q: InlineQuery| {
                let tx = queries.clone();
                async move {
                    let _ = tx.send(format!("query {} {}", q.id, q.query));
                    Ok(())
                }
            },
            None,
        ),
        0,
    );
    client.add_handler(
        Handler::chosen_inline_result(
            move |_client, r: ChosenInlineResult| {
                let tx = tx.clone();
                async move {
                    let _ = tx.send(format!("chosen {} {}", r.result_id, r.from_user.id));
                    Ok(())
                }
            },
            None,
        ),
        0,
    );
    let updates: enums::Updates = types::Updates {
        updates: vec![
            types::UpdateBotInlineQuery {
                query_id: 11,
                user_id: 7,
                query: "cats".into(),
                geo: None,
                peer_type: None,
                offset: String::new(),
            }
            .into(),
            types::UpdateBotInlineSend {
                user_id: 7,
                query: "cats".into(),
                geo: None,
                id: "r1".into(),
                msg_id: None,
            }
            .into(),
        ],
        users: vec![raw_user(7, "A", None, false)],
        chats: vec![],
        date: common::DATE,
        seq: 0,
    }
    .into();
    assert!(server.push(Reply::Body(updates.to_bytes())));
    let mut got = vec![common::next(&mut rx).await, common::next(&mut rx).await];
    got.sort();
    assert_eq!(got, ["chosen r1 7", "query 11 cats"]);
    client.stop().await;
}
