//! Shipping and pre-checkout queries, bought paid media and business bots
//! connected to the account, compared byte for byte with every request
//! pyrofork makes and with what it reads of the updates
//! (tests/vectors/gen_payment_queries_vectors.py). The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use pyrorust::dispatcher::{RawUpdate, Update};
use pyrorust::types::{
    LabeledPrice, PreCheckoutQuery, ShippingAddress, ShippingOption, ShippingQuery, User,
};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{raw_user, responder, started, WorkDir};

const REQUESTS: [u32; 3] = [
    functions::messages::SetBotShippingResults::CONSTRUCTOR_ID,
    functions::messages::SetBotPrecheckoutResults::CONSTRUCTOR_ID,
    functions::account::ConfirmBotConnection::CONSTRUCTOR_ID,
];

/// pyrofork sends an inputPeerUser where the schema wants an inputUser
/// (D47): the same fields.
fn normalise(body: &[u8]) -> Vec<u8> {
    let mut body = body.to_vec();
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id == functions::account::ConfirmBotConnection::CONSTRUCTOR_ID
        && body[4..8] == types::InputPeerUser::CONSTRUCTOR_ID.to_le_bytes()
    {
        body[4..8].copy_from_slice(&types::InputUser::CONSTRUCTOR_ID.to_le_bytes());
    }
    body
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
    let dir = WorkDir::new("payment-queries-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(77, "Helper", None, true)], &[])
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_payment_queries.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 11);
    let options = [
        ShippingOption::new(
            "fast",
            "Fast",
            vec![
                LabeledPrice::new("Courier", 500),
                LabeledPrice::new("Tax", 50),
            ],
        ),
        ShippingOption::new("slow", "Slow", Vec::new()),
    ];
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let value = match name {
            "shipping ok" => {
                client
                    .answer_shipping_query(123, true, &options, None)
                    .await
            }
            "shipping ok with error" => {
                client
                    .answer_shipping_query(128, true, &options[1..], Some("ignored"))
                    .await
            }
            "shipping ok no options" => client.answer_shipping_query(124, true, &[], None).await,
            "shipping error" => {
                client
                    .answer_shipping_query(125, false, &[], Some("Too far"))
                    .await
            }
            "shipping empty error" => {
                client
                    .answer_shipping_query(-126, false, &[], Some(""))
                    .await
            }
            // The queries' own answers.
            "shipping no error" => {
                let query = ShippingQuery {
                    id: 127,
                    ..ShippingQuery::default()
                };
                query.answer(&client, false, &[], None).await
            }
            "pre-checkout ok" => client.answer_pre_checkout_query(200, true, None).await,
            "pre-checkout error" => {
                client
                    .answer_pre_checkout_query(201, false, Some("Sold out"))
                    .await
            }
            "pre-checkout empty error" => {
                client
                    .answer_pre_checkout_query(-202, false, Some(""))
                    .await
            }
            "pre-checkout both" => {
                let query = PreCheckoutQuery {
                    id: 203,
                    ..PreCheckoutQuery::default()
                };
                query.answer(&client, true, Some("x")).await
            }
            "confirm bot" => client.confirm_business_connected_bot(77).await,
            other => panic!("unknown case {other}"),
        };
        assert_eq!(json!(value.unwrap()), case["value"], "{name}");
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

/// pyrofork's payloads: a string when UTF-8, else bytes.
fn payload(p: &[u8]) -> Value {
    match std::str::from_utf8(p) {
        Ok(s) => json!(["str", s]),
        Err(_) => json!(["bytes", hex::encode(p)]),
    }
}

fn address(a: Option<&ShippingAddress>) -> Value {
    json!(a.map(|a| [
        &a.street_line1,
        &a.street_line2,
        &a.city,
        &a.state,
        &a.post_code,
        &a.country_code,
    ]))
}

fn user(u: Option<&User>) -> Value {
    json!(u.map(|u| json!([u.id, u.first_name])))
}

#[test]
fn updates_match_pyrofork() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_payment_queries.json")).unwrap();
    let users: HashMap<i64, enums::User> = [
        (8, raw_user(8, "Bob", Some("bob"), false)),
        (77, raw_user(77, "Helper", None, true)),
    ]
    .into();
    let updates = vectors["updates"].as_array().unwrap();
    assert_eq!(updates.len(), 10);
    for case in updates {
        let name = case["case"].as_str().unwrap();
        let raw = RawUpdate {
            update: enums::Update::from_bytes(
                &hex::decode(case["update"].as_str().unwrap()).unwrap(),
            )
            .unwrap(),
            users: users.clone(),
            chats: HashMap::new(),
        };
        let (key, got) = match Update::parse(&raw) {
            Some(Update::ShippingQuery(q)) => (
                "shipping_query",
                json!([
                    q.id,
                    user(q.from_user.as_ref()),
                    payload(&q.payload),
                    address(q.shipping_address.as_ref()),
                ]),
            ),
            Some(Update::PreCheckoutQuery(q)) => (
                "pre_checkout_query",
                json!([
                    q.id,
                    user(q.from_user.as_ref()),
                    q.currency,
                    q.total_amount,
                    payload(&q.payload),
                    q.shipping_option_id,
                    q.payment_info.as_ref().map(|i| json!([
                        i.name,
                        i.phone_number,
                        i.email,
                        address(i.shipping_address.as_ref()),
                    ])),
                ]),
            ),
            Some(Update::PurchasedPaidMedia(p)) => (
                "purchased_paid_media",
                json!([user(p.from_user.as_ref()), p.payload]),
            ),
            Some(Update::BusinessConnectedBot(b)) => (
                "business_connected_bot",
                json!([
                    user(Some(&b.bot)),
                    b.is_confirmed,
                    b.connection_date,
                    b.device_model,
                    b.location,
                ]),
            ),
            other => panic!("{name}: {other:?}"),
        };
        assert_eq!(got, case[key], "{name}");
    }
}

/// Each update reaches its handler, past its filter.
#[tokio::test]
async fn handlers_get_their_updates() {
    use pyrorust::filters::Filter;
    use pyrorust::{Client, ClientConfig, Dispatcher, Handler};

    type Log = Arc<Mutex<Vec<String>>>;
    let log = Log::default();
    let mut d = Dispatcher::default();
    // Group 0: filters that refuse; group 1: filters that pass.
    for (group, pass) in [(0, false), (1, true)] {
        let l = log.clone();
        d.add_handler(
            Handler::shipping_query(
                move |_, q| {
                    let l = l.clone();
                    async move {
                        l.lock().unwrap().push(format!("shipping {}", q.id));
                        Ok(())
                    }
                },
                Some(Filter::new(move |_| pass)),
            ),
            group,
        );
        let l = log.clone();
        d.add_handler(
            Handler::pre_checkout_query(
                move |_, q| {
                    let l = l.clone();
                    async move {
                        l.lock().unwrap().push(format!("pre-checkout {}", q.id));
                        Ok(())
                    }
                },
                Some(Filter::new(move |_| pass)),
            ),
            group,
        );
        let l = log.clone();
        d.add_handler(
            Handler::purchased_paid_media(
                move |_, p| {
                    let l = l.clone();
                    async move {
                        l.lock().unwrap().push(format!("purchased {}", p.payload));
                        Ok(())
                    }
                },
                Some(Filter::new(move |_| pass)),
            ),
            group,
        );
        let l = log.clone();
        d.add_handler(
            Handler::business_connected_bot(
                move |_, b| {
                    let l = l.clone();
                    async move {
                        l.lock().unwrap().push(format!("bot {}", b.bot.id));
                        Ok(())
                    }
                },
                Some(Filter::new(move |_| pass)),
            ),
            group,
        );
    }
    let client = Client::new(ClientConfig::new("payment-queries", 1, "x"));
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_payment_queries.json")).unwrap();
    for case in vectors["updates"].as_array().unwrap() {
        let raw = RawUpdate {
            update: enums::Update::from_bytes(
                &hex::decode(case["update"].as_str().unwrap()).unwrap(),
            )
            .unwrap(),
            users: HashMap::new(),
            chats: HashMap::new(),
        };
        let parsed = Update::parse(&raw);
        d.dispatch(&client, &raw, parsed.as_ref()).await;
    }
    assert_eq!(
        std::mem::take(&mut *log.lock().unwrap()),
        [
            "shipping 123",
            "shipping -5",
            "shipping 6",
            "pre-checkout 200",
            "pre-checkout -201",
            "pre-checkout 202",
            "purchased p1",
            "purchased ",
            "bot 77",
            "bot 99",
        ]
    );
    assert_eq!(
        format!(
            "{:?}",
            Handler::shipping_query(|_, _| async { Ok(()) }, None)
        ),
        "Handler::ShippingQuery"
    );
}

/// A shipping option read back is the one written.
#[test]
fn shipping_options_are_read() {
    let option = ShippingOption::new(
        "fast",
        "Fast",
        vec![
            LabeledPrice::new("Courier", 500),
            LabeledPrice::new("Tax", 50),
        ],
    );
    let raw: enums::ShippingOption = types::ShippingOption {
        id: "fast".into(),
        title: "Fast".into(),
        prices: vec![
            types::LabeledPrice {
                label: "Courier".into(),
                amount: 500,
            }
            .into(),
            types::LabeledPrice {
                label: "Tax".into(),
                amount: 50,
            }
            .into(),
        ],
    }
    .into();
    assert_eq!(ShippingOption::from_raw(&raw), option);
}
