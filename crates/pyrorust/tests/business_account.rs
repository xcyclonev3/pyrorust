//! The business account methods (pyrofork delete_business_messages,
//! read_business_message, set_business_account_name / bio / username,
//! remove_business_account_profile_photo, get_business_account_star_balance,
//! transfer_business_account_stars), compared byte for byte with every
//! request pyrofork makes (tests/vectors/gen_business_account_vectors.py),
//! and their argument checks.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

use pyrorust::{Client, ClientError};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Identifiable, Serializable};

use common::{raw_user, responder, started, updates, WorkDir, BOT_ID};

const OWNER: i64 = 4242;
const WRAP: u32 =
    functions::InvokeWithBusinessConnection::<functions::help::GetConfig>::CONSTRUCTOR_ID;
const READ: u32 = functions::account::GetBotBusinessConnection::CONSTRUCTOR_ID;

fn vectors() -> serde_json::Value {
    serde_json::from_str(include_str!("vectors/pyrofork_business_account.json")).unwrap()
}

/// The query of an invokeWithBusinessConnection of "bc1" (a short string).
fn query_of(body: &[u8]) -> &[u8] {
    assert_eq!(&body[4..8], &[3, b'b', b'c', b'1'], "connection");
    &body[8..]
}

fn query_id(query: &[u8]) -> u32 {
    u32::from_le_bytes(query[..4].try_into().unwrap())
}

/// Answers as the generator does; `price` is the payment form's.
async fn setup(name: &str, price: Arc<AtomicI64>) -> (Client, FakeServer, WorkDir) {
    let serve = responder(move |r: &ReceivedRequest| {
        let affected = || -> enums::messages::AffectedMessages {
            types::messages::AffectedMessages {
                pts: 1,
                pts_count: 2,
            }
            .into()
        };
        let answer = match r.constructor_id() {
            READ => {
                let connection = types::BotBusinessConnection {
                    disabled: false,
                    connection_id: "bc1".into(),
                    user_id: OWNER,
                    dc_id: 2,
                    date: common::DATE,
                    rights: None,
                };
                let update: enums::Update = types::UpdateBotBusinessConnect {
                    connection: connection.into(),
                    qts: 1,
                }
                .into();
                let owner = raw_user(OWNER, "Owner", None, false);
                updates(vec![update], vec![owner]).to_bytes()
            }
            WRAP => match query_id(query_of(&r.body)) {
                functions::messages::DeleteMessages::CONSTRUCTOR_ID
                | functions::messages::ReadHistory::CONSTRUCTOR_ID => affected().to_bytes(),
                functions::payments::GetStarsStatus::CONSTRUCTOR_ID => {
                    let status: enums::payments::StarsStatus = types::payments::StarsStatus {
                        balance: types::StarsAmount {
                            amount: 50,
                            nanos: 0,
                        }
                        .into(),
                        subscriptions: None,
                        subscriptions_next_offset: None,
                        subscriptions_missing_balance: None,
                        history: None,
                        next_offset: None,
                        chats: vec![],
                        users: vec![],
                    }
                    .into();
                    status.to_bytes()
                }
                functions::payments::GetPaymentForm::CONSTRUCTOR_ID => {
                    let form: enums::payments::PaymentForm = types::payments::PaymentFormStars {
                        form_id: 9,
                        bot_id: BOT_ID,
                        title: String::new(),
                        description: String::new(),
                        photo: None,
                        invoice: types::Invoice {
                            test: false,
                            name_requested: false,
                            phone_requested: false,
                            email_requested: false,
                            shipping_address_requested: false,
                            flexible: false,
                            phone_to_provider: false,
                            email_to_provider: false,
                            recurring: false,
                            currency: "XTR".into(),
                            prices: vec![types::LabeledPrice {
                                label: String::new(),
                                amount: price.load(Ordering::SeqCst),
                            }
                            .into()],
                            max_tip_amount: None,
                            suggested_tip_amounts: None,
                            terms_url: None,
                            subscription_period: None,
                        }
                        .into(),
                        users: vec![],
                    }
                    .into();
                    form.to_bytes()
                }
                functions::payments::SendStarsForm::CONSTRUCTOR_ID => {
                    let result: enums::payments::PaymentResult = types::payments::PaymentResult {
                        updates: updates(vec![], vec![]),
                    }
                    .into();
                    result.to_bytes()
                }
                functions::photos::UpdateProfilePhoto::CONSTRUCTOR_ID => {
                    let photo: enums::photos::Photo = types::photos::Photo {
                        photo: types::PhotoEmpty { id: 0 }.into(),
                        users: vec![],
                    }
                    .into();
                    photo.to_bytes()
                }
                _ => raw_user(OWNER, "Owner", None, false).to_bytes(),
            },
            _ => return None,
        };
        Some(vec![Reply::Result(answer)])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new(name);
    let client = started(&server, &dir).await;
    (client, server, dir)
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let (client, server, _dir) = setup("business-account-golden", Arc::new(50.into())).await;
    // pyrofork's resolve_peer knows the owner: read the connection, and with
    // it the owner, first.
    client.get_business_connection("bc1").await.unwrap();
    let v = vectors();
    let mut checked = 0;
    for case in v["cases"].as_array().unwrap() {
        let name = case["case"].as_str().unwrap();
        let before = server.requests().len();
        let result: serde_json::Value = match name {
            "delete" => client
                .delete_business_messages("bc1", vec![5, 6])
                .await
                .unwrap()
                .into(),
            "delete_one" => client
                .delete_business_messages("bc1", vec![7])
                .await
                .unwrap()
                .into(),
            "read" => client
                .read_business_message("bc1", OWNER, 9)
                .await
                .unwrap()
                .into(),
            "name" => client
                .set_business_account_name("bc1", "Ann", Some("Lee"))
                .await
                .unwrap()
                .into(),
            "name_first_only" => client
                .set_business_account_name("bc1", "Ann", None)
                .await
                .unwrap()
                .into(),
            "bio" => client
                .set_business_account_bio("bc1", Some("about me"))
                .await
                .unwrap()
                .into(),
            "bio_remove" => client
                .set_business_account_bio("bc1", None)
                .await
                .unwrap()
                .into(),
            "username" => client
                .set_business_account_username("bc1", Some("annlee"))
                .await
                .unwrap()
                .into(),
            "username_remove" => client
                .set_business_account_username("bc1", None)
                .await
                .unwrap()
                .into(),
            "photo_remove" => client
                .remove_business_account_profile_photo("bc1", false)
                .await
                .unwrap()
                .into(),
            "photo_remove_public" => client
                .remove_business_account_profile_photo("bc1", true)
                .await
                .unwrap()
                .into(),
            "star_balance" => client
                .get_business_account_star_balance("bc1")
                .await
                .unwrap()
                .into(),
            "transfer" => client
                .transfer_business_account_stars("bc1", 50)
                .await
                .unwrap()
                .into(),
            other => panic!("no Rust call for {other}"),
        };
        assert_eq!(result, case["result"], "{name}");
        let got: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| matches!(r.constructor_id(), WRAP | READ))
            .map(|r| hex::encode(&r.body))
            .collect();
        let want: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                hex::encode(common::input_users(
                    &hex::decode(r.as_str().unwrap()).unwrap(),
                ))
            })
            .collect();
        assert_eq!(got, want, "{name}");
        checked += 1;
    }
    assert_eq!(checked, 13);
    client.stop().await;
}

#[tokio::test]
async fn arguments_are_checked() {
    let price = Arc::new(AtomicI64::new(49));
    let (client, server, _dir) = setup("business-account-errors", price.clone()).await;
    client.get_business_connection("bc1").await.unwrap();
    let invalid = |r: Result<bool, ClientError>| {
        assert!(matches!(r, Err(ClientError::InvalidArgument(_))), "{r:?}");
    };
    // No request for these.
    let before = server.requests().len();
    invalid(client.read_business_message("bc1", OWNER, 0).await);
    invalid(client.read_business_message("bc1", -100, 5).await);
    invalid(
        client
            .set_business_account_name("bc1", " ", Some("x"))
            .await,
    );
    invalid(client.set_business_account_name("bc1", "", None).await);
    assert_eq!(server.requests().len(), before);
    // Telegram's price isn't the one asked: the form isn't paid.
    invalid(client.transfer_business_account_stars("bc1", 50).await);
    let pays = |server: &FakeServer| {
        server
            .requests()
            .iter()
            .filter(|r| r.constructor_id() == WRAP)
            .filter(|r| {
                query_id(query_of(&r.body)) == functions::payments::SendStarsForm::CONSTRUCTOR_ID
            })
            .count()
    };
    assert_eq!(pays(&server), 0);
    price.store(50, Ordering::SeqCst);
    assert!(client
        .transfer_business_account_stars("bc1", 50)
        .await
        .unwrap());
    assert_eq!(pays(&server), 1);
    client.stop().await;
}
