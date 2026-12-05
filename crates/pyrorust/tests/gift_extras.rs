//! Gift resale and crafting, gift codes and Premium gifts, compared byte
//! for byte with every request pyrofork makes and, field by field, with
//! what it reads; and the gift, gift code and gifted Premium of service
//! messages (tests/vectors/gen_gift_extras_vectors.py). The fake server
//! gives pyrofork's answers, in order. The client is a bot.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod gift_json;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use pyrorust::types::{
    premium_month_count, CraftGiftResult, GiftForResaleOrder, Message, UpgradedGiftAttributeId,
};
use pyrorust::{ClientError, GiftTextOptions, SearchGiftsForResaleOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{raw_user, responder, started, WorkDir};
use gift_json::{channel, gift, gifts, invalid, name};

const CHANNEL: i64 = -1_000_000_000_400;
const REQUESTS: [u32; 10] = [
    functions::payments::GetResaleStarGifts::CONSTRUCTOR_ID,
    functions::payments::GetPaymentForm::CONSTRUCTOR_ID,
    functions::payments::SendStarsForm::CONSTRUCTOR_ID,
    functions::payments::UpdateStarGiftPrice::CONSTRUCTOR_ID,
    functions::payments::GetCraftStarGifts::CONSTRUCTOR_ID,
    functions::payments::CraftStarGift::CONSTRUCTOR_ID,
    functions::payments::CheckGiftCode::CONSTRUCTOR_ID,
    functions::payments::ApplyGiftCode::CONSTRUCTOR_ID,
    functions::payments::GetResaleStarGifts::CONSTRUCTOR_ID,
    functions::payments::GetCraftStarGifts::CONSTRUCTOR_ID,
];

/// pyrofork's inputPeerUser where a Premium gift invoice wants an
/// InputUser (D47).
fn normalise(body: &[u8]) -> Vec<u8> {
    const PREMIUM: [u8; 4] = 0xdaba_b2ef_u32.to_le_bytes();
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    let mut out = body.to_vec();
    if let Some(at) = out.windows(4).position(|w| w == PREMIUM) {
        // The invoice's flags, then its user.
        let user = at + 8;
        if out[user..user + 4] == INPUT_PEER_USER {
            out[user..user + 4].copy_from_slice(&INPUT_USER);
        }
    }
    out
}

fn craft(r: Option<CraftGiftResult>) -> Value {
    let Some(r) = r else {
        return json!({"none": true});
    };
    json!({"craft": [name(r.kind), r.gift.as_deref().map(gift), r.owned_gift_id, r.retry_after]})
}

fn text(text: &str) -> GiftTextOptions {
    GiftTextOptions {
        text: Some(text.into()),
        ..GiftTextOptions::default()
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
            Some(answer) => match answer.strip_prefix("rpc_error ") {
                Some(error) => {
                    let (code, message) = error.split_once(' ').unwrap();
                    Reply::Error(code.parse().unwrap(), message.to_string())
                }
                None => Reply::Result(hex::decode(answer).unwrap()),
            },
            // A request pyrofork doesn't make fails instead of waiting.
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("gift-extras-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[
                raw_user(8, "Bob", Some("bob"), false),
                raw_user(9, "Cid", None, false),
            ],
            &[channel(400, 4)],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_gift_extras.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 43);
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
        let message = |r: Result<Option<Message>, ClientError>| match r.unwrap() {
            None => json!({"none": true}),
            Some(m) => json!({"message": [
                m.id, m.service.map(gift_json::name), m.gift.as_deref().map(gift),
            ]}),
        };
        let resale = SearchGiftsForResaleOptions::default;
        let got = match name {
            "resale" | "resale empty page" | "resale empty offset" => {
                gifts(client.search_gifts_for_resale(1, resale()).await.unwrap())
            }
            "resale price" => gifts(
                client
                    .search_gifts_for_resale(
                        1,
                        SearchGiftsForResaleOptions {
                            order: GiftForResaleOrder::Price,
                            limit: 1,
                            offset: "o".into(),
                            for_crafting: true,
                            for_stars: true,
                            ..resale()
                        },
                    )
                    .await
                    .unwrap(),
            ),
            "resale number" => gifts(
                client
                    .search_gifts_for_resale(
                        1,
                        SearchGiftsForResaleOptions {
                            order: GiftForResaleOrder::Number,
                            ..resale()
                        },
                    )
                    .await
                    .unwrap(),
            ),
            "resale negative limit" => gifts(
                client
                    .search_gifts_for_resale(
                        2,
                        SearchGiftsForResaleOptions {
                            limit: -3,
                            ..resale()
                        },
                    )
                    .await
                    .unwrap(),
            ),
            "resell" => message(
                client
                    .send_resold_gift(
                        "https://t.me/nft/Cake-5",
                        8,
                        false,
                        GiftTextOptions::default(),
                    )
                    .await,
            ),
            "resell private text" => message(
                client
                    .send_resold_gift("t.me/nft/Cake-5", CHANNEL, true, text("**Yours**"))
                    .await,
            ),
            "resell public" | "resell verification" => message(
                client
                    .send_resold_gift("t.me/nft/Cake-5", 9, false, GiftTextOptions::default())
                    .await,
            ),
            "resell empty text" => message(
                client
                    .send_resold_gift("t.me/nft/Cake-5", 9, false, text(""))
                    .await,
            ),
            "resell bad link" => invalid(
                client
                    .send_resold_gift("Cake-5", 9, false, GiftTextOptions::default())
                    .await,
                "ValueError",
            ),
            "resale price set" => value(client.set_gift_resale_price("31", 100).await),
            "resale price chat" => value(client.set_gift_resale_price("-1000000000400_7", 0).await),
            "resale price positive chat" => value(client.set_gift_resale_price("8_7", 5).await),
            "resale price link" => value(
                client
                    .set_gift_resale_price("https://t.me/nft/Cake-5", 5)
                    .await,
            ),
            "resale price not an int" => {
                invalid(client.set_gift_resale_price("Cake", 5).await, "ValueError")
            }
            "crafting" => gifts(
                client
                    .get_gifts_for_crafting(1, 0, String::new())
                    .await
                    .unwrap(),
            ),
            "crafting limit" => gifts(
                client
                    .get_gifts_for_crafting(1, 1, "o".into())
                    .await
                    .unwrap(),
            ),
            "craft" => craft(
                client
                    .craft_gift(&["31", "-1000000000400_7", "8_9", "t.me/nft/Cake-5", "32"])
                    .await
                    .unwrap(),
            ),
            "craft other error" => {
                let e = client.craft_gift(&["31"]).await.unwrap_err();
                assert_eq!(e.rpc().unwrap().message, "STARGIFT_INVALID");
                json!({"error": "RPCError"})
            }
            n if n.starts_with("craft ") => craft(client.craft_gift(&["31"]).await.unwrap()),
            "check code" | "check code plain" | "check code slug" => {
                let link = match name {
                    "check code" => "https://t.me/giftcode/abc",
                    "check code plain" => "t.me/+abc-d",
                    _ => "abc",
                };
                let c = client.check_gift_code(link).await.unwrap();
                json!({"code": [
                    c.date, c.months, c.days, c.via_giveaway,
                    c.from_chat.as_ref().map(|x| json!([x.id, gift_json::name(x.kind), x.title.clone().or(x.first_name.clone())])),
                    c.winner.as_ref().map(|u| u.id), c.giveaway_message_id, c.used_date,
                ]})
            }
            "apply code" => value(
                client
                    .apply_gift_code("https://telegram.me/giftcode/abc")
                    .await,
            ),
            "premium" | "premium gift form" => value(
                client
                    .gift_premium_subscription(8, 3, 1500, GiftTextOptions::default())
                    .await,
            ),
            "premium text" => value(
                client
                    .gift_premium_subscription(
                        8,
                        6,
                        1500,
                        text("**Hi** __you__ `code` [link](https://example.com)"),
                    )
                    .await,
            ),
            "premium empty text" => {
                value(client.gift_premium_subscription(8, 3, 1500, text("")).await)
            }
            "premium wrong price" => invalid(
                client
                    .gift_premium_subscription(8, 3, 1000, GiftTextOptions::default())
                    .await,
                "ValueError",
            ),
            "premium money form" | "premium usd" => invalid(
                client
                    .gift_premium_subscription(8, 3, 1500, GiftTextOptions::default())
                    .await,
                "ValueError",
            ),
            "premium no months" => invalid(
                client
                    .gift_premium_subscription(8, 0, 1500, GiftTextOptions::default())
                    .await,
                "ValueError",
            ),
            "premium zero stars" => invalid(
                client
                    .gift_premium_subscription(8, 3, 0, GiftTextOptions::default())
                    .await,
                "ValueError",
            ),
            "premium blank text" => value(
                client
                    .gift_premium_subscription(8, 3, 1500, text("  "))
                    .await,
            ),
            "premium no stars" => invalid(
                client
                    .gift_premium_subscription(8, 3, -1, GiftTextOptions::default())
                    .await,
                "ValueError",
            ),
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

    // The attributes pyrofork can't send (it names a type it doesn't have).
    let empty =
        enums::payments::ResaleStarGifts::from(pyrorust_tl::types::payments::ResaleStarGifts {
            count: 0,
            gifts: vec![],
            next_offset: None,
            attributes: None,
            attributes_hash: None,
            chats: vec![],
            counters: None,
            users: vec![],
        });
    queue
        .lock()
        .unwrap()
        .push_back(hex::encode(empty.to_bytes()));
    let before = server.requests().len();
    let attributes = vec![
        UpgradedGiftAttributeId::Model(1),
        UpgradedGiftAttributeId::Symbol(2),
        UpgradedGiftAttributeId::Backdrop(3),
    ];
    client
        .search_gifts_for_resale(
            1,
            SearchGiftsForResaleOptions {
                attributes,
                ..SearchGiftsForResaleOptions::default()
            },
        )
        .await
        .unwrap();
    let sent = functions::payments::GetResaleStarGifts::from_bytes(
        &server.requests()[before..]
            .iter()
            .find(|r| r.constructor_id() == functions::payments::GetResaleStarGifts::CONSTRUCTOR_ID)
            .unwrap()
            .body,
    )
    .unwrap();
    assert_eq!(
        sent.attributes,
        Some(vec![
            pyrorust_tl::types::StarGiftAttributeIdModel { document_id: 1 }.into(),
            pyrorust_tl::types::StarGiftAttributeIdPattern { document_id: 2 }.into(),
            pyrorust_tl::types::StarGiftAttributeIdBackdrop { backdrop_id: 3 }.into(),
        ])
    );
    assert_eq!(sent.attributes_hash, None);
}

/// The gift, gift code and gifted Premium of service messages.
#[test]
fn service_messages_match_pyrofork() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_gift_extras.json")).unwrap();
    let users: HashMap<i64, enums::User> = [
        (8, raw_user(8, "Bob", Some("bob"), false)),
        (9, raw_user(9, "Cid", None, false)),
    ]
    .into();
    let chats: HashMap<i64, enums::Chat> = [(400, channel(400, 4))].into();
    let messages = vectors["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 10);
    for case in messages {
        let raw =
            enums::Message::from_bytes(&hex::decode(case["message"].as_str().unwrap()).unwrap())
                .unwrap();
        let m = Message::from_raw(&raw, &users, &chats);
        let code = m.gift_code.as_deref().map(|c| {
            json!([
                c.months,
                c.days,
                c.slug,
                c.is_giveaway,
                c.is_unclaimed,
                c.boosted_chat
                    .as_ref()
                    .map(|x| json!([x.id, name(x.kind), x.title])),
                c.currency,
                c.amount,
                c.crypto_currency,
                c.crypto_amount,
            ])
        });
        let premium = m.gifted_premium.as_deref().map(|p| {
            json!([
                p.gifter_user_id,
                p.currency,
                p.amount,
                p.cryptocurrency,
                p.cryptocurrency_amount,
                p.month_count,
                p.day_count,
            ])
        });
        let got = json!({
            "case": case["case"],
            "message": case["message"],
            "service": m.service.map(name),
            "gift": m.gift.as_deref().map(gift),
            "gift_code": code,
            "gifted_premium": premium,
        });
        assert_eq!(&got, case, "{}", case["case"]);
    }
}

#[test]
fn premium_months_match_pyrofork() {
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_gift_extras.json")).unwrap();
    let months = vectors["months"].as_object().unwrap();
    assert_eq!(months.len(), 800);
    for (days, want) in months {
        assert_eq!(
            i64::from(premium_month_count(days.parse().unwrap())),
            want.as_i64().unwrap(),
            "{days}"
        );
    }
}
