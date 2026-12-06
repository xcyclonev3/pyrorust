//! The Telegram Stars methods, paid reactions, currency rates and boosts,
//! compared byte for byte with every request pyrofork makes and with what it
//! gives. The fake server gives
//! pyrofork's answers, in order. The client is a bot, as the generator's.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use pyrorust::types::{
    ChatBoost, ChatBoostSource, InputStarsTransaction, MessageReactions, StarsAmount, StarsStatus,
    StarsTransaction, User,
};
use pyrorust::{ClientError, GetStarsTransactionsOptions, PeerRef};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const CHANNEL: i64 = -1_000_000_000_400;
const REQUESTS: [u32; 8] = [
    functions::payments::GetStarsStatus::CONSTRUCTOR_ID,
    functions::payments::GetStarsTransactions::CONSTRUCTOR_ID,
    functions::payments::GetStarsTransactionsByID::CONSTRUCTOR_ID,
    functions::payments::RefundStarsCharge::CONSTRUCTOR_ID,
    functions::payments::BotCancelStarsSubscription::CONSTRUCTOR_ID,
    functions::messages::SendPaidReaction::CONSTRUCTOR_ID,
    functions::payments::GetCurrencyRates::CONSTRUCTOR_ID,
    functions::premium::GetUserBoosts::CONSTRUCTOR_ID,
];

fn channel(id: i64, access_hash: i64) -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = id;
    c.access_hash = Some(access_hash);
    c.megagroup = true;
    c.title = "Super".into();
    enums::Chat::Channel(c)
}

/// pyrofork's inputPeerUser where the schema wants an InputUser, and
/// the random id of a paid reaction of 0.
fn normalise(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id == functions::messages::SendPaidReaction::CONSTRUCTOR_ID {
        let mut q = functions::messages::SendPaidReaction::from_bytes(body).unwrap();
        assert_ne!(q.random_id, 0);
        q.random_id = 0;
        return q.to_bytes();
    }
    let at = match id {
        functions::payments::RefundStarsCharge::CONSTRUCTOR_ID => 4,
        functions::payments::BotCancelStarsSubscription::CONSTRUCTOR_ID => 8,
        // After the inputPeerChannel.
        functions::premium::GetUserBoosts::CONSTRUCTOR_ID => 24,
        _ => return body.to_vec(),
    };
    let mut out = body.to_vec();
    if out[at..at + 4] == INPUT_PEER_USER {
        out[at..at + 4].copy_from_slice(&INPUT_USER);
    }
    out
}

fn status(s: &StarsStatus) -> Value {
    let (kind, nanos) = match s.balance {
        StarsAmount::Stars { nanos, .. } => ("StarsAmount", Some(nanos)),
        StarsAmount::Ton { .. } => ("StarsTonAmount", None),
        _ => unreachable!("a variant this test doesn't know"),
    };
    json!({"status": [kind, s.balance.amount(), nanos, s.history.len()]})
}

fn reactions(r: Option<MessageReactions>) -> Value {
    let Some(r) = r else {
        return json!({"none": true});
    };
    json!({
        "reactions": r.reactions.iter().map(|x| json!([
            format!("ReactionType.{:?}", x.kind).to_uppercase().replace("REACTIONTYPE", "ReactionType"),
            x.count,
            x.chosen_order,
        ])).collect::<Vec<_>>(),
        "top": r.top_reactors.iter().map(|t| json!([
            t.amount, t.from_user.as_ref().map(|u| u.id), t.is_top, t.is_my, t.is_anonymous,
        ])).collect::<Vec<_>>(),
    })
}

fn user(u: &User) -> Value {
    json!([u.id, u.first_name, u.username])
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
    let dir = WorkDir::new("stars-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(8, "Bob", None, false)], &[channel(400, 4)])
        .unwrap();
    let vectors: Value = serde_json::from_str(include_str!("vectors/pyrofork_stars.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 20);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let value = |r: Result<bool, ClientError>| json!({"value": r.unwrap()});
        let tx = |id: &str, is_refund| InputStarsTransaction {
            id: id.into(),
            is_refund,
        };
        let got = match name {
            "balance" => json!({"balance": client.get_stars_balance(None).await.unwrap()}),
            "balance chat" => {
                json!({"balance": client.get_stars_balance(Some(CHANNEL.into())).await.unwrap()})
            }
            "balance ton" => {
                json!({"balance": client.get_stars_balance(Some(8.into())).await.unwrap()})
            }
            "transactions empty" => status(
                &client
                    .get_stars_transactions(PeerRef::Me, GetStarsTransactionsOptions::default())
                    .await
                    .unwrap(),
            ),
            // pyrofork reads `stars`, a field this layer doesn't have: pyrorust
            // reads `amount` (tested below).
            "transactions" => {
                let s = client
                    .get_stars_transactions(
                        CHANNEL,
                        GetStarsTransactionsOptions {
                            limit: 5,
                            offset: "o".into(),
                            is_inbound: true,
                            is_ascending: true,
                            ..GetStarsTransactionsOptions::default()
                        },
                    )
                    .await
                    .unwrap();
                assert_eq!(s.history.len(), 1);
                json!({"error": "AttributeError: 'StarsTransaction' object has no attribute 'stars'"})
            }
            "transactions read" => {
                let s = client
                    .get_stars_transactions(PeerRef::Me, GetStarsTransactionsOptions::default())
                    .await
                    .unwrap();
                let t = &s.history[0];
                assert_eq!(t.id, "t1");
                assert_eq!(
                    t.stars,
                    StarsAmount::Stars {
                        amount: 50,
                        nanos: 0
                    }
                );
                assert_eq!(t.chat.as_ref().map(|u| u.id), Some(8));
                json!({"error": "AttributeError: 'StarsTransaction' object has no attribute 'stars'"})
            }
            "transactions outbound" => status(
                &client
                    .get_stars_transactions(
                        PeerRef::Me,
                        GetStarsTransactionsOptions {
                            is_outbound: true,
                            ..GetStarsTransactionsOptions::default()
                        },
                    )
                    .await
                    .unwrap(),
            ),
            "by id" => status(
                &client
                    .get_stars_transactions_by_id(&[tx("t1", false)], PeerRef::Me)
                    .await
                    .unwrap(),
            ),
            "by ids" => status(
                &client
                    .get_stars_transactions_by_id(&[tx("t1", true), tx("t2", false)], 8)
                    .await
                    .unwrap(),
            ),
            "refund" => value(client.refund_star_payment(8, "charge").await),
            "cancel subscription" => {
                value(client.edit_user_star_subscription(8, "charge", true).await)
            }
            "restore subscription" => {
                value(client.edit_user_star_subscription(8, "charge", false).await)
            }
            "paid reaction" => reactions(
                client
                    .send_paid_reaction(CHANNEL, 5, 10, None)
                    .await
                    .unwrap(),
            ),
            "paid reaction nothing" => {
                reactions(client.send_paid_reaction(8, 5, 1, None).await.unwrap())
            }
            // pyrofork can't send a bool as the PaidReactionPrivacy.
            "paid reaction anonymous" | "paid reaction not anonymous" => json!({
                "error": "AttributeError: 'bool' object has no attribute 'write'"
            }),
            "rates" | "rates empty" => {
                let rates = client.get_currency_exchange_rates().await.unwrap();
                json!({"rates": rates.iter().map(|r| json!([r.currency, r.rate])).collect::<Vec<_>>()})
            }
            "boosts" | "boosts empty" => {
                let boosts = client.get_user_chat_boosts(CHANNEL, 8).await.unwrap();
                json!({"boosts": boosts.iter().map(|b| {
                    let (kind, u, message, stars, unclaimed) = match &b.source {
                        ChatBoostSource::Premium { user: u } => ("ChatBoostSourcePremium", Some(user(u)), None, None, None),
                        ChatBoostSource::GiftCode { user: u } => ("ChatBoostSourceGiftCode", Some(user(u)), None, None, None),
                        ChatBoostSource::Giveaway { giveaway_message_id, user: u, prize_star_count, is_unclaimed } => (
                            "ChatBoostSourceGiveaway",
                            u.as_ref().map(user),
                            Some(*giveaway_message_id),
                            *prize_star_count,
                            Some(*is_unclaimed),
                        ),
                        _ => unreachable!("a variant this test doesn't know"),
                    };
                    json!([b.boost_id, f64::from(b.add_date), f64::from(b.expiration_date), kind, u, message, stars, unclaimed])
                }).collect::<Vec<_>>()})
            }
            other => panic!("unknown case {other}"),
        };
        let mut want = case.clone();
        for key in ["case", "requests", "answers"] {
            want.as_object_mut().unwrap().remove(key);
        }
        assert_eq!(got, want, "{name}");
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

    // The privacy pyrofork can't send: anonymous or not.
    let no_updates: enums::Updates = types::Updates {
        updates: vec![],
        users: vec![],
        chats: vec![],
        date: 0,
        seq: 0,
    }
    .into();
    for (anonymous, privacy) in [
        (
            true,
            enums::PaidReactionPrivacy::PaidReactionPrivacyAnonymous,
        ),
        (
            false,
            enums::PaidReactionPrivacy::PaidReactionPrivacyDefault,
        ),
    ] {
        queue
            .lock()
            .unwrap()
            .push_back(hex::encode(no_updates.to_bytes()));
        let before = server.requests().len();
        assert_eq!(
            client
                .send_paid_reaction(8, 5, 1, Some(anonymous))
                .await
                .unwrap(),
            None
        );
        let sent: Vec<_> = server.requests()[before..]
            .iter()
            .filter(|r| r.constructor_id() == functions::messages::SendPaidReaction::CONSTRUCTOR_ID)
            .map(|r| functions::messages::SendPaidReaction::from_bytes(&r.body).unwrap())
            .collect();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].private, Some(privacy));
        assert_eq!((sent[0].msg_id, sent[0].count), (5, 1));
    }

    // The reactions of an updatesCombined answer.
    let combined: enums::Updates = types::UpdatesCombined {
        updates: vec![types::UpdateMessageReactions {
            peer: types::PeerUser { user_id: 8 }.into(),
            msg_id: 5,
            top_msg_id: None,
            saved_peer_id: None,
            reactions: types::MessageReactions {
                min: false,
                can_see_list: false,
                reactions_as_tags: false,
                results: vec![],
                recent_reactions: None,
                top_reactors: None,
            }
            .into(),
        }
        .into()],
        users: vec![],
        chats: vec![],
        date: 0,
        seq_start: 0,
        seq: 0,
    }
    .into();
    queue
        .lock()
        .unwrap()
        .push_back(hex::encode(combined.to_bytes()));
    assert!(client
        .send_paid_reaction(8, 5, 1, None)
        .await
        .unwrap()
        .is_some());

    // A channel is no user: refused before anything is sent.
    let before = server.requests().len();
    assert!(matches!(
        client.refund_star_payment(CHANNEL, "charge").await,
        Err(ClientError::InvalidArgument(_))
    ));
    assert_eq!(server.requests().len(), before);
}

/// The transactions pyrofork can't read with this layer, read from its
/// fields (`amount` for pyrofork's `stars`).
#[test]
fn transactions_are_read() {
    let users = HashMap::from([(8, raw_user(8, "Bob", Some("bob"), false))]);
    let raw = |peer: enums::StarsTransactionPeer, payload: Option<Vec<u8>>| {
        enums::StarsTransaction::from(types::StarsTransaction {
            refund: true,
            pending: false,
            failed: true,
            gift: false,
            reaction: false,
            stargift_upgrade: false,
            business_transfer: false,
            stargift_resale: false,
            posts_search: false,
            stargift_prepaid_upgrade: false,
            stargift_drop_original_details: false,
            phonegroup_message: false,
            stargift_auction_bid: false,
            offer: false,
            id: "t9".into(),
            amount: types::StarsTonAmount { amount: 7 }.into(),
            date: 11,
            peer,
            title: Some("Title".into()),
            description: Some("About".into()),
            photo: None,
            transaction_date: Some(12),
            transaction_url: Some("https://t.me/x".into()),
            bot_payload: payload,
            msg_id: Some(4),
            extended_media: None,
            subscription_period: None,
            giveaway_post_id: None,
            stargift: None,
            floodskip_number: None,
            starref_commission_permille: None,
            starref_peer: None,
            starref_amount: None,
            paid_messages: None,
            premium_gift_months: None,
            ads_proceeds_from_date: None,
            ads_proceeds_to_date: None,
        })
    };
    let user_peer: enums::StarsTransactionPeer = types::StarsTransactionPeer {
        peer: types::PeerUser { user_id: 8 }.into(),
    }
    .into();
    let t = StarsTransaction::from_raw(&raw(user_peer.clone(), Some(b"pay".to_vec())), &users);
    assert_eq!(
        t,
        StarsTransaction {
            id: "t9".into(),
            stars: StarsAmount::Ton { amount: 7 },
            date: 11,
            chat: Some(User::from_raw(&users[&8]).unwrap()),
            is_refund: true,
            is_pending: false,
            is_failed: true,
            title: Some("Title".into()),
            description: Some("About".into()),
            transaction_date: Some(12),
            transaction_url: Some("https://t.me/x".into()),
            payload: Some(b"pay".to_vec()),
            message_id: Some(4),
        }
    );
    // An unknown user, and the peers that are no user.
    let unknown: enums::StarsTransactionPeer = types::StarsTransactionPeer {
        peer: types::PeerUser { user_id: 9 }.into(),
    }
    .into();
    assert_eq!(
        StarsTransaction::from_raw(&raw(unknown, None), &users).chat,
        None
    );
    let fragment = enums::StarsTransactionPeer::StarsTransactionPeerFragment;
    let t = StarsTransaction::from_raw(&raw(fragment, None), &users);
    assert_eq!((t.chat, t.payload), (None, None));
}

/// pyrofork `ChatBoostSource._parse`: a user id or Stars of 0 are none, and
/// a boost without its user (but a giveaway's) is left out.
#[test]
fn boosts_without_user_or_stars() {
    let users = HashMap::new();
    let boost = |giveaway: bool, user_id: Option<i64>, stars: Option<i64>| {
        enums::Boost::from(types::Boost {
            gift: false,
            giveaway,
            unclaimed: false,
            id: "b".into(),
            user_id,
            giveaway_msg_id: giveaway.then_some(3),
            date: 1,
            expires: 2,
            used_gift_slug: None,
            multiplier: None,
            stars,
        })
    };
    let source = |b| ChatBoost::from_raw(&b, &users).map(|b| b.source);
    assert_eq!(
        source(boost(true, Some(0), Some(0))),
        Some(ChatBoostSource::Giveaway {
            giveaway_message_id: 3,
            user: None,
            prize_star_count: None,
            is_unclaimed: false,
        })
    );
    assert_eq!(source(boost(false, Some(0), None)), None);
    assert_eq!(source(boost(false, None, None)), None);
    assert_eq!(
        source(boost(false, Some(5), None)),
        Some(ChatBoostSource::Premium {
            user: User {
                id: 5,
                ..User::default()
            }
        })
    );
}
