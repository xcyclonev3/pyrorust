//! Invoices and payment forms, compared byte for byte with every request
//! pyrofork makes and with what it gives
//! (tests/vectors/gen_invoice_vectors.py). The fake server gives pyrofork's
//! answers, in order. The client is a bot, as the generator's.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{
    ExtendedMedia, InlineButtonAction, InlineKeyboardButton, InlineKeyboardMarkup, InputInvoice,
    Invoice, LabeledPrice, Message, MessageMediaType, PaymentForm,
};
use pyrorust::{ClientError, CreateInvoiceLinkOptions, SendInvoiceOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{raw_user, responder, started, WorkDir};

const REQUESTS: [u32; 4] = [
    functions::messages::SendMedia::CONSTRUCTOR_ID,
    functions::payments::ExportInvoice::CONSTRUCTOR_ID,
    functions::payments::GetPaymentForm::CONSTRUCTOR_ID,
    functions::payments::SendStarsForm::CONSTRUCTOR_ID,
];

/// The random id of a sent message is 0, and pyrofork's empty quote is
/// left out (D50).
fn normalise(body: &[u8]) -> Vec<u8> {
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    if id != functions::messages::SendMedia::CONSTRUCTOR_ID {
        return body.to_vec();
    }
    let mut q = functions::messages::SendMedia::from_bytes(body).unwrap();
    assert_ne!(q.random_id, 0);
    q.random_id = 0;
    if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = &mut q.reply_to {
        if r.quote_text.as_deref() == Some("") {
            r.quote_text = None;
        }
    }
    q.to_bytes()
}

fn prices() -> Vec<LabeledPrice> {
    vec![LabeledPrice::new("Item", 10), LabeledPrice::new("Tax", 20)]
}

fn url_button() -> InlineKeyboardButton {
    InlineKeyboardButton::new(
        "Site",
        InlineButtonAction::Url("https://example.com".into()),
    )
}

fn markup(rows: Vec<Vec<InlineKeyboardButton>>) -> Option<InlineKeyboardMarkup> {
    Some(InlineKeyboardMarkup {
        inline_keyboard: rows,
        force_reply: false,
    })
}

fn message(m: Option<Message>) -> Value {
    let Some(m) = m else {
        return json!({"none": true});
    };
    // pyrofork reports no media type for invoices (D42).
    assert_eq!(m.media, Some(MessageMediaType::Invoice));
    let i = m.invoice.as_ref();
    json!({"message": [m.id, null, i.map(|i| json!([
        i.title, i.description, i.currency, i.total_amount, i.start_parameter,
        i.shipping_address_requested, i.test, i.receipt_message_id,
    ]))]})
}

fn form(f: &PaymentForm) -> Value {
    let i = &f.invoice;
    assert_eq!((&i.title, &i.description), (&f.title, &f.description));
    assert_eq!(
        (i.start_parameter.as_str(), i.receipt_message_id),
        ("", None)
    );
    json!({"form": [
        f.id, f.bot.as_ref().map(|u| u.id), f.title, f.description, i.currency, i.total_amount,
        i.shipping_address_requested, i.test, f.provider.as_ref().map(|u| u.id), f.url,
        f.can_save_credentials, f.is_password_missing, f.native_provider,
    ]})
}

fn media(list: Option<Vec<ExtendedMedia>>) -> Value {
    let Some(list) = list else {
        return json!({"none": true});
    };
    json!({"media": list.iter().map(|m| match m {
        ExtendedMedia::Photo(p) => json!([
            "Photo", p.file_id, p.file_unique_id, p.width, p.height, null, null, p.ttl_seconds,
            p.live_video.as_ref().map(|v| json!([v.info.file_id, v.duration, v.ttl_seconds])),
        ]),
        ExtendedMedia::Video(v) => json!([
            "Video", v.info.file_id, v.info.file_unique_id, v.width, v.height, v.duration, v.file_name,
            v.ttl_seconds, null,
        ]),
        other => panic!("unexpected {other:?}"),
    }).collect::<Vec<_>>()})
}

fn invalid<T: std::fmt::Debug>(r: Result<T, ClientError>, error: &str) -> Value {
    assert!(matches!(r, Err(ClientError::InvalidArgument(_))), "{r:?}");
    json!({"error": error})
}

fn link(id: i32) -> InputInvoice {
    InputInvoice::Message {
        chat: 8.into(),
        message_id: id,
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
            Some(answer) => Reply::Result(hex::decode(answer).unwrap()),
            // A request pyrofork doesn't make fails instead of waiting.
            None => Reply::Error(400, format!("UNEXPECTED_{id:08x}")),
        }])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("invoices-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(8, "Bob", None, false)], &[])
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_invoices.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 44);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let price_list = prices();
        let send = |options| client.send_invoice(8, "Item", "An item", "XTR", &price_list, options);
        let url = |r: Result<String, ClientError>| json!({"url": r.unwrap()});
        let got = match name {
            "stars" | "no message" => message(send(SendInvoiceOptions::default()).await.unwrap()),
            "everything" => message(
                client
                    .send_invoice(
                        8,
                        "Item",
                        "An item",
                        "USD",
                        &prices(),
                        SendInvoiceOptions {
                            provider: Some("prov".into()),
                            provider_data: Some(r#"{"a": 1}"#.into()),
                            payload: Some(b"pay".to_vec()),
                            photo_url: Some("https://example.com/p.jpg".into()),
                            photo_size: Some(100),
                            photo_mime_type: Some("image/png".into()),
                            start_parameter: Some("st".into()),
                            reply_to_message_id: Some(5),
                            allow_paid_broadcast: true,
                            message_effect_id: Some(9),
                            ..SendInvoiceOptions::default()
                        },
                    )
                    .await
                    .unwrap(),
            ),
            "empty provider data" => message(
                send(SendInvoiceOptions {
                    provider_data: Some(String::new()),
                    ..SendInvoiceOptions::default()
                })
                .await
                .unwrap(),
            ),
            "photo defaults" => message(
                send(SendInvoiceOptions {
                    photo_url: Some("https://example.com/p.jpg".into()),
                    ..SendInvoiceOptions::default()
                })
                .await
                .unwrap(),
            ),
            "stars button" => message(
                send(SendInvoiceOptions {
                    reply_markup: markup(vec![vec![url_button()]]),
                    ..SendInvoiceOptions::default()
                })
                .await
                .unwrap(),
            ),
            "pay button" => message(
                client
                    .send_invoice(
                        8,
                        "Item",
                        "An item",
                        "EUR",
                        &prices(),
                        SendInvoiceOptions {
                            reply_markup: markup(vec![vec![url_button()], vec![url_button()]]),
                            ..SendInvoiceOptions::default()
                        },
                    )
                    .await
                    .unwrap(),
            ),
            "own buy button" => message(
                send(SendInvoiceOptions {
                    reply_markup: markup(vec![
                        vec![url_button()],
                        vec![InlineKeyboardButton::new(
                            "Buy now",
                            InlineButtonAction::Buy,
                        )],
                    ]),
                    ..SendInvoiceOptions::default()
                })
                .await
                .unwrap(),
            ),
            "empty markup" => message(
                send(SendInvoiceOptions {
                    reply_markup: markup(vec![]),
                    ..SendInvoiceOptions::default()
                })
                .await
                .unwrap(),
            ),
            "quote" => message(
                send(SendInvoiceOptions {
                    reply_to_message_id: Some(5),
                    quote_text: Some("Ite".into()),
                    ..SendInvoiceOptions::default()
                })
                .await
                .unwrap(),
            ),
            "thread" => message(
                send(SendInvoiceOptions {
                    message_thread_id: Some(7),
                    ..SendInvoiceOptions::default()
                })
                .await
                .unwrap(),
            ),
            "link" => url(client
                .create_invoice_link(
                    "Item",
                    "An item",
                    "pay",
                    "XTR",
                    &prices(),
                    CreateInvoiceLinkOptions::default(),
                )
                .await),
            "link everything" => url(client
                .create_invoice_link(
                    "Item",
                    "An item",
                    b"\xffpay".to_vec(),
                    "USD",
                    &prices(),
                    CreateInvoiceLinkOptions {
                        provider_token: Some("tok".into()),
                        start_parameter: Some("st".into()),
                        provider_data: Some(r#"{"a": 1}"#.into()),
                        photo_url: Some("https://example.com/p.jpg".into()),
                        photo_size: Some(100),
                        photo_width: Some(640),
                        photo_height: Some(480),
                        need_name: true,
                        need_phone_number: true,
                        need_email: true,
                        need_shipping_address: true,
                        send_phone_number_to_provider: true,
                        send_email_to_provider: true,
                        is_flexible: true,
                    },
                )
                .await),
            "link flags off" => url(client
                .create_invoice_link(
                    "Item",
                    "An item",
                    "pay",
                    "USD",
                    &prices(),
                    CreateInvoiceLinkOptions::default(),
                )
                .await),
            // pyrofork can't write the photo's missing size: pyrorust refuses it.
            "link photo without size" => invalid(
                client
                    .create_invoice_link(
                        "Item",
                        "An item",
                        "pay",
                        "XTR",
                        &prices(),
                        CreateInvoiceLinkOptions {
                            photo_url: Some("https://example.com/p.jpg".into()),
                            ..CreateInvoiceLinkOptions::default()
                        },
                    )
                    .await,
                "AttributeError",
            ),
            n if n.starts_with("form link ") => {
                // The name holds Python's repr of the link: quoted, `\n` escaped.
                let given = n["form link '".len()..n.len() - 1].replace("\\n", "\n");
                form(
                    &client
                        .get_payment_form(InputInvoice::Link(given))
                        .await
                        .unwrap(),
                )
            }
            // An InputInvoice is a message or a link, never both.
            "form message" | "form message and link" => {
                form(&client.get_payment_form(link(5)).await.unwrap())
            }
            "form chat and link" | "form unknown bot" | "form provider" => form(
                &client
                    .get_payment_form(InputInvoice::Link("abc".into()))
                    .await
                    .unwrap(),
            ),
            "form nothing" => invalid(
                client
                    .get_payment_form(InputInvoice::Link(String::new()))
                    .await,
                "ValueError",
            ),
            "form chat only" => invalid(client.get_payment_form(link(0)).await, "ValueError"),
            // pyrofork reads a star gift form's missing users: pyrorust has no bot.
            "form star gift" => {
                let f = client
                    .get_payment_form(InputInvoice::Link("abc".into()))
                    .await
                    .unwrap();
                assert_eq!(f.id, 3);
                assert_eq!(f.bot, None);
                assert_eq!(
                    f.invoice,
                    Invoice {
                        currency: "XTR".into(),
                        total_amount: 30,
                        shipping_address_requested: true,
                        test: true,
                        ..Invoice::default()
                    }
                );
                json!({"error": "AttributeError"})
            }
            "pay" => media(client.send_payment_form(link(5)).await.unwrap()),
            "pay link" => media(
                client
                    .send_payment_form(InputInvoice::Link("https://t.me/$abc".into()))
                    .await
                    .unwrap(),
            ),
            // pyrofork fails on a bought document without a video attribute:
            // pyrorust skips it.
            "pay document" => {
                let got = client
                    .send_payment_form(InputInvoice::Link("abc".into()))
                    .await
                    .unwrap();
                assert_eq!(got, Some(vec![]));
                json!({"error": "KeyError"})
            }
            "pay round video" | "pay live photo" | "pay nothing" | "pay verification" => media(
                client
                    .send_payment_form(InputInvoice::Link("abc".into()))
                    .await
                    .unwrap(),
            ),
            "pay nothing given" => invalid(
                client
                    .send_payment_form(InputInvoice::Link(String::new()))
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
}

/// The invoice of a received message.
#[test]
fn invoice_messages_are_read() {
    let raw: enums::Message = types::Message {
        out: false,
        mentioned: false,
        media_unread: false,
        silent: false,
        post: false,
        from_scheduled: false,
        legacy: false,
        edit_hide: false,
        pinned: false,
        noforwards: false,
        invert_media: false,
        offline: false,
        video_processing_pending: false,
        paid_suggested_post_stars: false,
        paid_suggested_post_ton: false,
        id: 3,
        from_id: None,
        from_boosts_applied: None,
        from_rank: None,
        peer_id: types::PeerUser { user_id: 8 }.into(),
        saved_peer_id: None,
        fwd_from: None,
        via_bot_id: None,
        via_business_bot_id: None,
        reply_to: None,
        date: 1,
        message: String::new(),
        media: Some(
            types::MessageMediaInvoice {
                shipping_address_requested: true,
                test: false,
                title: "T".into(),
                description: "D".into(),
                photo: None,
                receipt_msg_id: Some(4),
                currency: "XTR".into(),
                total_amount: 7,
                start_param: "s".into(),
                extended_media: None,
            }
            .into(),
        ),
        reply_markup: None,
        entities: None,
        views: None,
        forwards: None,
        replies: None,
        edit_date: None,
        post_author: None,
        grouped_id: None,
        reactions: None,
        restriction_reason: None,
        ttl_period: None,
        quick_reply_shortcut_id: None,
        effect: None,
        factcheck: None,
        report_delivery_until_date: None,
        paid_message_stars: None,
        suggested_post: None,
        schedule_repeat_period: None,
        summary_from_language: None,
        guestchat_via_from: None,
        rich_message: None,
    }
    .into();
    let m = Message::from_raw(&raw, &Default::default(), &Default::default());
    assert_eq!(m.media, Some(MessageMediaType::Invoice));
    assert_eq!(
        m.invoice.as_deref(),
        Some(&Invoice {
            title: "T".into(),
            description: "D".into(),
            currency: "XTR".into(),
            total_amount: 7,
            start_parameter: "s".into(),
            shipping_address_requested: true,
            test: false,
            receipt_message_id: Some(4),
        })
    );
}
