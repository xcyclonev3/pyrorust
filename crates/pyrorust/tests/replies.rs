//! What sent messages reply to (pyrofork `utils.get_reply_to`): replies,
//! quotes, threads, other chats, stories, monoforums and poll options, in
//! send_message / send_photo / send_cached_media / send_media_group requests
//! compared byte for byte with pyrofork's (tests/vectors/gen_reply_vectors.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use pyrorust::parser::ParseMode;
use pyrorust::types::{InputMediaPhoto, MessageEntity, MessageEntityType};
use pyrorust::{InputFile, PeerRef, SendMediaGroupOptions, SendMediaOptions, SendOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_storage::{PeerKind, PeerRecord};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

use common::{peer_user, raw_message, responder, sent, started, updates, WorkDir, USER_ID};

fn new_messages(count: usize) -> Vec<Reply> {
    let list = (0..count)
        .map(|i| {
            types::UpdateNewMessage {
                message: raw_message(100 + i as i32, peer_user(USER_ID), "", true),
                pts: 2 + i as i32,
                pts_count: 1,
            }
            .into()
        })
        .collect();
    vec![Reply::Result(updates(list, vec![]).to_bytes())]
}

fn serve() -> pyrorust_session::testing::Responder {
    responder(|r: &ReceivedRequest| match r.constructor_id() {
        functions::messages::SendMessage::CONSTRUCTOR_ID
        | functions::messages::SendMedia::CONSTRUCTOR_ID => Some(new_messages(1)),
        functions::messages::SendMultiMedia::CONSTRUCTOR_ID => {
            let q = functions::messages::SendMultiMedia::from_bytes(&r.body).unwrap();
            Some(new_messages(q.multi_media.len()))
        }
        _ => None,
    })
}

/// pyrofork sends an empty `quote_text` when there is no quote; pyrorust
/// leaves it out (D50).
fn without_empty_quote(reply_to: &mut Option<enums::InputReplyTo>) {
    if let Some(enums::InputReplyTo::InputReplyToMessage(r)) = reply_to {
        if r.quote_text.as_deref() == Some("") {
            r.quote_text = None;
        }
    }
}

/// The send requests so far (updates.getDifference and other requests the
/// client makes on its own are not counted).
fn sends(server: &FakeServer) -> usize {
    server
        .requests()
        .iter()
        .filter(|r| {
            [
                functions::messages::SendMessage::CONSTRUCTOR_ID,
                functions::messages::SendMedia::CONSTRUCTOR_ID,
                functions::messages::SendMultiMedia::CONSTRUCTOR_ID,
            ]
            .contains(&r.constructor_id())
        })
        .count()
}

fn self_peer(peer: &mut enums::InputPeer) {
    // The bot itself is "me" in the generator.
    if matches!(peer, enums::InputPeer::InputPeerUser(u) if u.user_id == common::BOT_ID) {
        *peer = enums::InputPeer::InputPeerSelf;
    }
}

#[tokio::test]
async fn replies_match_pyrofork() {
    let server = FakeServer::start(TransportKind::Abridged, serve())
        .await
        .unwrap();
    let dir = WorkDir::new("replies-golden");
    let client = started(&server, &dir).await;
    client
        .with_storage(|s| {
            s.update_peers(&[
                PeerRecord {
                    id: 777,
                    access_hash: 5439,
                    kind: PeerKind::User,
                    username: None,
                    phone_number: None,
                },
                PeerRecord {
                    id: -1000000001234,
                    access_hash: 8638,
                    kind: PeerKind::Channel,
                    username: None,
                    phone_number: None,
                },
            ])
        })
        .unwrap()
        .unwrap();
    let v: serde_json::Value =
        serde_json::from_str(include_str!("vectors/pyrofork_replies.json")).unwrap();
    let photo_id = v["photo"].as_str().unwrap().to_string();
    let photo = || InputFile::FileId(photo_id.clone());
    let album = || -> Vec<pyrorust::types::InputMedia> {
        vec![
            InputMediaPhoto::new(photo()).into(),
            InputMediaPhoto::new(photo()).into(),
        ]
    };
    let msg = SendOptions::default;
    let media = SendMediaOptions::default;
    let group = SendMediaGroupOptions::default;
    let bold = vec![MessageEntity::new(MessageEntityType::Bold, 0, 1)];
    let user = || Some(PeerRef::Id(777));
    let mut checked = 0;
    for case in v["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let before = sends(&server);
        let me = PeerRef::Me;
        match name {
            "message_reply" => {
                let o = SendOptions {
                    reply_to_message_id: Some(42),
                    ..msg()
                };
                client.send_message(me, "t", o).await.map(|_| ())
            }
            "message_quote" => {
                let o = SendOptions {
                    reply_to_message_id: Some(42),
                    quote_text: Some("**q** x".into()),
                    ..msg()
                };
                client.send_message(me, "t", o).await.map(|_| ())
            }
            "message_quote_entities" => {
                let o = SendOptions {
                    reply_to_message_id: Some(42),
                    quote_text: Some("q".into()),
                    quote_entities: Some(bold.clone()),
                    ..msg()
                };
                client.send_message(me, "t", o).await.map(|_| ())
            }
            "message_quote_parse_mode" => {
                let o = SendOptions {
                    reply_to_message_id: Some(42),
                    quote_text: Some("<b>q</b> **r**".into()),
                    parse_mode: Some(ParseMode::Markdown),
                    quote_parse_mode: Some(ParseMode::Html),
                    ..msg()
                };
                client.send_message(me, "**t**", o).await.map(|_| ())
            }
            "message_quote_follows_parse_mode" => {
                let o = SendOptions {
                    reply_to_message_id: Some(42),
                    quote_text: Some("**q**".into()),
                    parse_mode: Some(ParseMode::Disabled),
                    ..msg()
                };
                client.send_message(me, "t", o).await.map(|_| ())
            }
            "message_thread" => {
                let o = SendOptions {
                    message_thread_id: Some(7),
                    ..msg()
                };
                client.send_message(me, "t", o).await.map(|_| ())
            }
            "message_thread_reply" => {
                let o = SendOptions {
                    message_thread_id: Some(7),
                    reply_to_message_id: Some(42),
                    ..msg()
                };
                client.send_message(me, "t", o).await.map(|_| ())
            }
            "message_other_chat" => {
                let o = SendOptions {
                    reply_to_message_id: Some(42),
                    reply_to_chat_id: user(),
                    ..msg()
                };
                client.send_message(me, "t", o).await.map(|_| ())
            }
            "message_story" => {
                let o = SendOptions {
                    reply_to_story_id: Some(3),
                    ..msg()
                };
                client.send_message(777, "t", o).await.map(|_| ())
            }
            "message_zero_id_story" => {
                let o = SendOptions {
                    reply_to_message_id: Some(0),
                    reply_to_story_id: Some(3),
                    ..msg()
                };
                client.send_message(777, "t", o).await.map(|_| ())
            }
            "message_monoforum" => {
                let o = SendOptions {
                    reply_to_monoforum_id: user(),
                    reply_to_message_id: Some(42),
                    ..msg()
                };
                client
                    .send_message(-1000000001234, "t", o)
                    .await
                    .map(|_| ())
            }
            "message_poll_option" => {
                let o = SendOptions {
                    reply_to_message_id: Some(42),
                    reply_to_poll_option: Some(vec![1]),
                    ..msg()
                };
                client.send_message(me, "t", o).await.map(|_| ())
            }
            "photo_quote_thread" => {
                let o = SendMediaOptions {
                    caption: Some("<b>c</b>".into()),
                    parse_mode: Some(ParseMode::Html),
                    reply_to_message_id: Some(42),
                    quote_text: Some("<i>q</i> **r**".into()),
                    message_thread_id: Some(7),
                    ..media()
                };
                client.send_photo(me, photo(), o).await.map(|_| ())
            }
            "photo_story" => {
                let o = SendMediaOptions {
                    reply_to_story_id: Some(5),
                    ..media()
                };
                client.send_photo(777, photo(), o).await.map(|_| ())
            }
            "cached_quote_parse_mode" => {
                let o = SendMediaOptions {
                    reply_to_message_id: Some(42),
                    quote_text: Some("**q**".into()),
                    quote_parse_mode: Some(ParseMode::Disabled),
                    ..media()
                };
                client.send_cached_media(me, &photo_id, o).await.map(|_| ())
            }
            "cached_monoforum" => {
                let o = SendMediaOptions {
                    reply_to_monoforum_id: user(),
                    ..media()
                };
                client
                    .send_cached_media(-1000000001234, &photo_id, o)
                    .await
                    .map(|_| ())
            }
            "group_quote_other_chat" => {
                let o = SendMediaGroupOptions {
                    reply_to_message_id: Some(42),
                    quote_text: Some("<b>q</b> **r**".into()),
                    parse_mode: Some(ParseMode::Html),
                    reply_to_chat_id: user(),
                    ..group()
                };
                client.send_media_group(me, album(), o).await.map(|_| ())
            }
            "group_story" => {
                let o = SendMediaGroupOptions {
                    reply_to_story_id: Some(9),
                    ..group()
                };
                client.send_media_group(777, album(), o).await.map(|_| ())
            }
            "group_thread" => {
                let o = SendMediaGroupOptions {
                    message_thread_id: Some(7),
                    ..group()
                };
                client.send_media_group(me, album(), o).await.map(|_| ())
            }
            other => panic!("no Rust call for {other}"),
        }
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(sends(&server), before + 1, "{name}: one request");
        let want = hex::decode(case["request"].as_str().unwrap()).unwrap();
        let (got, want) = if name.starts_with("message") {
            let mut got = sent::<functions::messages::SendMessage>(&server)
                .pop()
                .unwrap();
            let mut want = functions::messages::SendMessage::from_bytes(&want).unwrap();
            got.random_id = 0;
            self_peer(&mut got.peer);
            without_empty_quote(&mut want.reply_to);
            assert_eq!(got.to_bytes(), want.to_bytes(), "{name}");
            (format!("{got:?}"), format!("{want:?}"))
        } else if name.starts_with("group") {
            let mut got = sent::<functions::messages::SendMultiMedia>(&server)
                .pop()
                .unwrap();
            let mut want = functions::messages::SendMultiMedia::from_bytes(&want).unwrap();
            for single in &mut got.multi_media {
                let enums::InputSingleMedia::InputSingleMedia(s) = single;
                s.random_id = 0;
            }
            self_peer(&mut got.peer);
            without_empty_quote(&mut want.reply_to);
            assert_eq!(got.to_bytes(), want.to_bytes(), "{name}");
            (format!("{got:?}"), format!("{want:?}"))
        } else {
            let mut got = sent::<functions::messages::SendMedia>(&server)
                .pop()
                .unwrap();
            let mut want = functions::messages::SendMedia::from_bytes(&want).unwrap();
            got.random_id = 0;
            self_peer(&mut got.peer);
            without_empty_quote(&mut want.reply_to);
            assert_eq!(got.to_bytes(), want.to_bytes(), "{name}");
            (format!("{got:?}"), format!("{want:?}"))
        };
        assert_eq!(got, want, "{name}");
        checked += 1;
    }
    assert_eq!(checked, 19);
    client.stop().await;
}

/// pyrofork parses what send_message returns with `replies=1`: the replied
/// message is read (messages.getMessages with inputMessageReplyTo), and a
/// scheduled message is marked so.
#[tokio::test]
async fn sent_messages_come_with_the_replied_message() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(|r: &ReceivedRequest| match r.constructor_id() {
            functions::messages::SendMessage::CONSTRUCTOR_ID => {
                let q = functions::messages::SendMessage::from_bytes(&r.body).unwrap();
                let enums::Message::Message(mut sent) =
                    raw_message(100, peer_user(USER_ID), "t", true)
                else {
                    unreachable!()
                };
                let update: enums::Update = if q.schedule_date.is_some() {
                    types::UpdateNewScheduledMessage {
                        message: enums::Message::Message(sent),
                    }
                    .into()
                } else {
                    sent.reply_to = Some(
                        types::MessageReplyHeader {
                            reply_to_scheduled: false,
                            forum_topic: false,
                            quote: false,
                            reply_to_ephemeral: false,
                            reply_to_msg_id: Some(42),
                            reply_to_peer_id: None,
                            reply_from: None,
                            reply_media: None,
                            reply_to_top_id: None,
                            quote_text: None,
                            quote_entities: None,
                            quote_offset: None,
                            todo_item_id: None,
                            poll_option: None,
                            quote_rich: None,
                        }
                        .into(),
                    );
                    types::UpdateNewMessage {
                        message: enums::Message::Message(sent),
                        pts: 2,
                        pts_count: 1,
                    }
                    .into()
                };
                let user = common::raw_user(USER_ID, "U", None, false);
                Some(vec![Reply::Result(
                    updates(vec![update], vec![user]).to_bytes(),
                )])
            }
            functions::messages::GetMessages::CONSTRUCTOR_ID => {
                let q = functions::messages::GetMessages::from_bytes(&r.body).unwrap();
                assert!(matches!(
                    q.id.as_slice(),
                    [enums::InputMessage::InputMessageReplyTo(m)] if m.id == 100
                ));
                let messages: enums::messages::Messages = types::messages::Messages {
                    messages: vec![raw_message(42, peer_user(USER_ID), "replied", false)],
                    topics: vec![],
                    chats: vec![],
                    users: vec![common::raw_user(USER_ID, "U", None, false)],
                }
                .into();
                Some(vec![Reply::Result(messages.to_bytes())])
            }
            _ => None,
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("sent-replies");
    let client = started(&server, &dir).await;
    client
        .with_storage(|s| {
            s.update_peers(&[PeerRecord {
                id: USER_ID,
                access_hash: 1,
                kind: PeerKind::User,
                username: None,
                phone_number: None,
            }])
        })
        .unwrap()
        .unwrap();
    let options = SendOptions {
        reply_to_message_id: Some(42),
        ..SendOptions::default()
    };
    let sent = client.send_message(USER_ID, "t", options).await.unwrap();
    let replied = sent.reply_to_message.expect("the replied message");
    assert_eq!((replied.id, replied.text.as_deref()), (42, Some("replied")));
    assert!(!sent.scheduled);

    let options = SendOptions {
        schedule_date: Some(common::DATE + 60),
        ..SendOptions::default()
    };
    let scheduled = client.send_message(USER_ID, "t", options).await.unwrap();
    assert!(scheduled.scheduled);
    client.stop().await;
}
