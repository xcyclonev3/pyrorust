//! Contacts, locations, venues and dice against the fake server: pyrofork's
//! send_contact / send_location / send_venue / send_dice requests compared
//! byte for byte (tests/vectors/gen_misc_media_vectors.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use pyrorust::methods::media_misc::accuracy_radius;
use pyrorust::types::{InlineKeyboardButton, InlineKeyboardMarkup, ReplyMarkup};
use pyrorust::{
    Client, ContactAttributes, LocationAttributes, SendMediaOptions, VenueAttributes,
    DEFAULT_DICE_EMOJI,
};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_storage::{PeerKind, PeerRecord};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

use common::{peer_user, raw_message, responder, sent, started, updates, WorkDir, BOT_ID};

fn serve() -> pyrorust_session::testing::Responder {
    responder(|r: &ReceivedRequest| match r.constructor_id() {
        functions::messages::SendMedia::CONSTRUCTOR_ID => {
            let update: enums::Update = types::UpdateNewMessage {
                message: raw_message(88, peer_user(777), "", true),
                pts: 2,
                pts_count: 1,
            }
            .into();
            Some(vec![Reply::Result(
                updates(vec![update], vec![]).to_bytes(),
            )])
        }
        _ => None,
    })
}

async fn setup(name: &str) -> (Client, FakeServer, WorkDir) {
    let server = FakeServer::start(TransportKind::Abridged, serve())
        .await
        .unwrap();
    let dir = WorkDir::new(name);
    let client = started(&server, &dir).await;
    client
        .with_storage(|s| {
            s.update_peers(&[PeerRecord {
                id: 777,
                access_hash: 5439,
                kind: PeerKind::User,
                username: None,
                phone_number: None,
            }])
        })
        .unwrap()
        .unwrap();
    (client, server, dir)
}

/// pyrofork replies with an empty `quote_text`; pyrorust leaves it out (D50).
fn without_empty_quote(reply_to: &mut Option<enums::InputReplyTo>) {
    if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = reply_to {
        if r.quote_text.as_deref() == Some("") {
            r.quote_text = None;
        }
    }
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let (client, server, _dir) = setup("misc-media-golden").await;
    let v: serde_json::Value =
        serde_json::from_str(include_str!("vectors/pyrofork_misc_media.json")).unwrap();
    let o = SendMediaOptions::default;
    let point = |a| LocationAttributes {
        horizontal_accuracy: Some(a),
    };
    for case in v["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let result = match name {
            "contact" => {
                let attributes = ContactAttributes {
                    last_name: Some("B".into()),
                    vcard: Some("V".into()),
                };
                let options = SendMediaOptions {
                    disable_notification: true,
                    reply_to_message_id: Some(4),
                    quote_text: Some("**q**".into()),
                    ..o()
                };
                client
                    .send_contact(777, "+123", "A", attributes, options)
                    .await
            }
            "contact_minimal" => {
                client
                    .send_contact("me", "+1", "A", ContactAttributes::default(), o())
                    .await
            }
            "location" => {
                let options = SendMediaOptions {
                    schedule_date: Some(1_700_000_000),
                    protect_content: true,
                    message_effect_id: Some(9),
                    ..o()
                };
                client
                    .send_location("me", 1.5, -2.25, point(12.3), options)
                    .await
            }
            "location_far" => {
                client
                    .send_location("me", 0.0, 0.0, point(5000.0), o())
                    .await
            }
            "location_zero" => client.send_location("me", 0.0, 0.0, point(0.0), o()).await,
            "venue" => {
                let venue = VenueAttributes {
                    title: "T".into(),
                    address: "Addr".into(),
                    foursquare_id: Some("f".into()),
                    foursquare_type: Some("t".into()),
                };
                let options = SendMediaOptions {
                    allow_paid_broadcast: true,
                    ..o()
                };
                client.send_venue("me", 1.0, 2.0, venue, options).await
            }
            "venue_minimal" => {
                let venue = VenueAttributes {
                    title: "T".into(),
                    address: "Addr".into(),
                    ..VenueAttributes::default()
                };
                client.send_venue("me", 1.0, 2.0, venue, o()).await
            }
            "dice" => client.send_dice("me", DEFAULT_DICE_EMOJI, o()).await,
            "dice_story_keyboard" => {
                let keyboard = InlineKeyboardMarkup {
                    inline_keyboard: vec![vec![InlineKeyboardButton::callback("b", "d")]],
                    ..InlineKeyboardMarkup::default()
                };
                let options = SendMediaOptions {
                    reply_to_story_id: Some(3),
                    reply_markup: Some(ReplyMarkup::InlineKeyboard(keyboard)),
                    ..o()
                };
                client.send_dice(777, "\u{1F3AF}", options).await
            }
            other => panic!("no Rust call for {other}"),
        };
        assert_eq!(result.unwrap().id, 88, "{name}");
        let mut got = sent::<functions::messages::SendMedia>(&server)
            .pop()
            .unwrap();
        got.random_id = 0;
        if matches!(&got.peer, enums::InputPeer::InputPeerUser(u) if u.user_id == BOT_ID) {
            got.peer = enums::InputPeer::InputPeerSelf;
        }
        let want = hex::decode(case["request"].as_str().unwrap()).unwrap();
        let mut want = functions::messages::SendMedia::from_bytes(&want).unwrap();
        without_empty_quote(&mut want.reply_to);
        assert_eq!(
            got.to_bytes(),
            want.to_bytes(),
            "{name}:\n got  {got:?}\n want {want:?}"
        );
    }
    client.stop().await;
}

/// pyrofork cannot be given a caption for these: one given in the shared
/// options is not sent.
#[tokio::test]
async fn captions_are_not_sent() {
    let (client, server, _dir) = setup("misc-media-caption").await;
    let options = SendMediaOptions {
        caption: Some("c".into()),
        has_spoiler: true,
        invert_media: true,
        ..SendMediaOptions::default()
    };
    client
        .send_dice("me", DEFAULT_DICE_EMOJI, options)
        .await
        .unwrap();
    let request = sent::<functions::messages::SendMedia>(&server)
        .pop()
        .unwrap();
    assert_eq!(request.message, "");
    assert!(request.entities.is_none() && !request.invert_media);
    client.stop().await;
}

#[test]
fn accuracy_radius_is_pyroforks() {
    assert_eq!(accuracy_radius(None), None);
    assert_eq!(accuracy_radius(Some(0.0)), None);
    assert_eq!(accuracy_radius(Some(-3.0)), None);
    assert_eq!(accuracy_radius(Some(f64::NAN)), None);
    assert_eq!(accuracy_radius(Some(0.1)), Some(1));
    assert_eq!(accuracy_radius(Some(12.0)), Some(12));
    assert_eq!(accuracy_radius(Some(1499.2)), Some(1500));
    assert_eq!(accuracy_radius(Some(f64::INFINITY)), Some(1500));
}
