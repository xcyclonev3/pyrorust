//! The gift methods, compared byte for byte with every request pyrofork
//! makes and, field by field, with the gifts it reads
//! (tests/vectors/gen_gift_vectors.py). The fake server gives pyrofork's
//! answers, in order. The client is a bot, as the generator's.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{Gift, GiftAttribute, MessageEntity, MessageEntityType, Sticker};
use pyrorust::{ChatGiftsFilter, ClientError, GetChatGiftsOptions, PeerRef, SendGiftOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable};
use serde_json::{json, Value};

use common::{golden, raw_user, responder, started, WorkDir};

const CHANNEL: i64 = -1_000_000_000_400;
const REQUESTS: [u32; 11] = [
    functions::payments::GetStarGifts::CONSTRUCTOR_ID,
    functions::payments::GetPaymentForm::CONSTRUCTOR_ID,
    functions::payments::SendStarsForm::CONSTRUCTOR_ID,
    functions::payments::GetSavedStarGifts::CONSTRUCTOR_ID,
    functions::payments::SaveStarGift::CONSTRUCTOR_ID,
    functions::payments::ConvertStarGift::CONSTRUCTOR_ID,
    functions::payments::UpgradeStarGift::CONSTRUCTOR_ID,
    functions::payments::TransferStarGift::CONSTRUCTOR_ID,
    functions::payments::ToggleStarGiftsPinnedToTop::CONSTRUCTOR_ID,
    functions::payments::GetUniqueStarGift::CONSTRUCTOR_ID,
    functions::payments::GetStarGifts::CONSTRUCTOR_ID,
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

/// `OriginalDetails` → `ORIGINAL_DETAILS`, as pyrofork's enum names.
fn name<T: std::fmt::Debug>(value: T) -> String {
    let mut out = String::new();
    for (i, c) in format!("{value:?}").chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

fn entities(e: &[MessageEntity]) -> Value {
    if e.is_empty() {
        return Value::Null;
    }
    json!(e
        .iter()
        .map(|x| json!([name(x.kind), x.offset, x.length]))
        .collect::<Vec<_>>())
}

fn sticker(s: &Option<Sticker>) -> Value {
    s.as_ref().map_or(Value::Null, |s| {
        json!([
            s.info.file_id,
            s.info.file_unique_id,
            s.width,
            s.height,
            s.emoji,
            s.is_animated,
            s.is_video
        ])
    })
}

fn attribute(a: &GiftAttribute) -> Value {
    json!([
        name(a.kind),
        a.name,
        a.rarity,
        a.date,
        a.caption,
        entities(&a.caption_entities),
        a.from_user.as_ref().map(|u| u.id),
        a.to_user.as_ref().map(|u| u.id),
        sticker(&a.sticker),
        a.center_color,
        a.edge_color,
        a.pattern_color,
        a.text_color,
        a.rarity_type.map(name),
        a.is_crafted,
    ])
}

fn gift(g: &Gift) -> Value {
    let owner = g
        .owner
        .as_ref()
        .map(|c| json!([c.id, name(c.kind), c.title.clone().or(c.first_name.clone())]));
    let attributes = if g.attributes.is_empty() {
        Value::Null
    } else {
        json!(g.attributes.iter().map(attribute).collect::<Vec<_>>())
    };
    json!([
        g.id,
        sticker(&g.sticker),
        g.caption,
        entities(&g.caption_entities),
        g.message_id,
        g.saved_id,
        g.date,
        g.first_sale_date,
        g.last_sale_date,
        g.from_user.as_ref().map(|u| u.id),
        owner,
        g.owner_name,
        g.owner_address,
        g.ton_address,
        g.price,
        g.convert_price,
        g.upgrade_price,
        g.transfer_price,
        g.upgrade_message_id,
        g.name,
        g.title,
        g.collectible_id,
        attributes,
        g.available_amount,
        g.resale_amount,
        g.total_amount,
        g.can_upgrade,
        g.can_export_at,
        g.is_limited,
        g.is_name_hidden,
        g.is_saved,
        g.is_sold_out,
        g.is_converted,
        g.is_upgraded,
        g.is_refunded,
        g.is_transferred,
        g.is_birthday,
        g.regular_gift_id,
        g.is_burned,
        g.is_crafted,
        g.craft_probability_per_mille,
        g.can_craft_at,
        g.link(),
    ])
}

fn gifts(list: Vec<Gift>) -> Value {
    json!({"gifts": list.iter().map(gift).collect::<Vec<_>>()})
}

fn invalid<T: std::fmt::Debug>(r: Result<T, ClientError>, error: &str) -> Value {
    assert!(matches!(r, Err(ClientError::InvalidArgument(_))), "{r:?}");
    json!({"error": error})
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
    let dir = WorkDir::new("gifts-golden");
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
    let vectors: Value = serde_json::from_str(include_str!("vectors/pyrofork_gifts.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 37);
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
        let filter = ChatGiftsFilter::default;
        let got = match name {
            "available" | "available empty" => gifts(client.get_available_gifts().await.unwrap()),
            "send" => value(client.send_gift(8, 1, SendGiftOptions::default()).await),
            "send text" => value(
                client
                    .send_gift(
                        8,
                        2,
                        SendGiftOptions {
                            text: Some("**Hi** there".into()),
                            hide_my_name: true,
                            pay_for_upgrade: true,
                            ..SendGiftOptions::default()
                        },
                    )
                    .await,
            ),
            "send entities" => value(
                client
                    .send_gift(
                        CHANNEL,
                        3,
                        SendGiftOptions {
                            text: Some("Hi".into()),
                            entities: Some(vec![MessageEntity::new(
                                MessageEntityType::Italic,
                                0,
                                2,
                            )]),
                            ..SendGiftOptions::default()
                        },
                    )
                    .await,
            ),
            "send empty text" => value(
                client
                    .send_gift(
                        8,
                        4,
                        SendGiftOptions {
                            text: Some(String::new()),
                            ..SendGiftOptions::default()
                        },
                    )
                    .await,
            ),
            "chat gifts"
            | "chat gifts end"
            | "chat gifts empty page"
            | "chat gifts empty offset" => gifts(
                client
                    .get_chat_gifts(8, GetChatGiftsOptions::default())
                    .await
                    .unwrap(),
            ),
            "chat gifts limit" => gifts(
                client
                    .get_chat_gifts(
                        CHANNEL,
                        GetChatGiftsOptions {
                            limit: 3,
                            offset: "o".into(),
                            ..GetChatGiftsOptions::default()
                        },
                    )
                    .await
                    .unwrap(),
            ),
            "chat gifts negative limit" => gifts(
                client
                    .get_chat_gifts(
                        8,
                        GetChatGiftsOptions {
                            limit: -2,
                            ..GetChatGiftsOptions::default()
                        },
                    )
                    .await
                    .unwrap(),
            ),
            "chat gifts flags" => gifts(
                client
                    .get_chat_gifts(
                        PeerRef::Me,
                        GetChatGiftsOptions {
                            filter: ChatGiftsFilter {
                                exclude_unsaved: true,
                                exclude_saved: true,
                                exclude_unlimited: true,
                                exclude_upgraded: true,
                                exclude_upgradable: true,
                                exclude_unupgradable: true,
                                ..filter()
                            },
                            sort_by_value: true,
                            ..GetChatGiftsOptions::default()
                        },
                    )
                    .await
                    .unwrap(),
            ),
            "chat gifts limited" => gifts(
                client
                    .get_chat_gifts(
                        8,
                        GetChatGiftsOptions {
                            filter: ChatGiftsFilter {
                                exclude_limited: true,
                                ..filter()
                            },
                            ..GetChatGiftsOptions::default()
                        },
                    )
                    .await
                    .unwrap(),
            ),
            "count" => json!({"count": client.get_chat_gifts_count(8, filter()).await.unwrap()}),
            "count flags" => json!({"count": client.get_chat_gifts_count(CHANNEL, ChatGiftsFilter {
                exclude_unsaved: true,
                exclude_saved: true,
                exclude_unlimited: true,
                exclude_limited: true,
                exclude_upgraded: true,
                ..filter()
            }).await.unwrap()}),
            "count upgradable" => {
                json!({"count": client.get_chat_gifts_count(PeerRef::Me, ChatGiftsFilter {
                exclude_upgradable: true,
                ..filter()
            }).await.unwrap()})
            }
            "hide" => value(client.hide_gift(31).await),
            "show" => value(client.show_gift(31).await),
            "convert" => value(client.convert_gift(31).await),
            "upgrade" | "upgrade paid" => value(client.upgrade_gift(31, false).await),
            "upgrade keep" => value(client.upgrade_gift(31, true).await),
            "transfer" => value(client.transfer_gift(31, 8).await),
            "transfer self" => value(client.transfer_gift(31, PeerRef::Me).await),
            "transfer paid" => value(client.transfer_gift(31, 9).await),
            "transfer channel" => invalid(client.transfer_gift(31, CHANNEL).await, "ValueError"),
            "pinned" => value(
                client
                    .set_pinned_gifts(8, &["31", "8_7", "https://t.me/nft/Cake-5", "t.me/+Pie-1"])
                    .await,
            ),
            "pinned none" => value(client.set_pinned_gifts(CHANNEL, &[]).await),
            "pinned negative" => value(client.set_pinned_gifts(8, &["-100400_7", " +5 "]).await),
            "pinned bad" => invalid(client.set_pinned_gifts(8, &["Cake-5"]).await, "ValueError"),
            "pinned too big" => invalid(
                client.set_pinned_gifts(8, &["4294967296"]).await,
                "OverflowError",
            ),
            // The ids are strings in pyrorust's signature.
            "pinned not a str" => json!({"error": "ValueError"}),
            "upgraded" => {
                json!({"gift": gift(&client.get_upgraded_gift("https://t.me/nft/Cake-5").await.unwrap())})
            }
            "upgraded not a link" => {
                json!({"gift": gift(&client.get_upgraded_gift("see t.me/nft/Cake-5").await.unwrap())})
            }
            "upgraded slug" => {
                json!({"gift": gift(&client.get_upgraded_gift("Cake 5").await.unwrap())})
            }
            // pyrofork reads the owner chat from chats it doesn't pass: pyrorust reads it.
            "upgraded channel" => {
                let g = client.get_upgraded_gift("Cake-5").await.unwrap();
                let owner = g.owner.unwrap();
                assert_eq!((owner.id, owner.title.as_deref()), (CHANNEL, Some("Super")));
                json!({"error": "AttributeError"})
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
            .map(|r| hex::encode(&r.body))
            .collect();
        let expected: Vec<&str> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap())
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}

#[test]
fn python_ints_are_read() {
    for (text, want) in [
        ("31", Some(31)),
        (" +5 ", Some(5)),
        ("-100400_7", Some(-1_004_007)),
        ("1__0", None),
        ("_1", None),
        ("1_", None),
        ("", None),
        ("-", None),
        ("abc", None),
        ("0x10", None),
    ] {
        assert_eq!(pyrorust::utils::python_int(text), want, "{text:?}");
    }
}
