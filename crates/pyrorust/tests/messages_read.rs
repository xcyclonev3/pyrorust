//! Reading messages (pyrofork get_messages, read_messages, parse_messages):
//! port of tests/test_empty_messages.py (the get_messages cases) plus the
//! reply depth and the message cache.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::{Arc, Mutex};

use pyrorust::types::ChatType;
use pyrorust::utils::get_channel_id;
use pyrorust::{Client, GetMessagesOptions, MessageIds};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

use common::{golden, raw_user, responder, started, WorkDir};

const CHANNEL_ID: i64 = 123;
const OTHER_ID: i64 = 456;
const USER_ID: i64 = 7;
const DELETED: i32 = 5;

fn chat_id() -> i64 {
    get_channel_id(CHANNEL_ID)
}

fn channel(id: i64, title: &str, megagroup: bool) -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = id;
    c.access_hash = Some(id * 10);
    c.title = title.into();
    c.megagroup = megagroup;
    c.broadcast = !megagroup;
    enums::Chat::Channel(c)
}

fn in_channel() -> enums::Peer {
    types::PeerChannel {
        channel_id: CHANNEL_ID,
    }
    .into()
}

fn message(id: i32, reply_to: Option<enums::MessageReplyHeader>) -> enums::Message {
    let enums::Message::Message(mut m) =
        common::raw_message(id, in_channel(), &format!("m{id}"), false)
    else {
        unreachable!()
    };
    m.reply_to = reply_to;
    enums::Message::Message(m)
}

fn reply_header(id: i32, peer: Option<enums::Peer>) -> enums::MessageReplyHeader {
    let enums::MessageReplyHeader::MessageReplyHeader(mut h) =
        enums::MessageReplyHeader::from_bytes(&golden("types.messageReplyHeader unset")).unwrap()
    else {
        panic!("not a reply header")
    };
    h.reply_to_msg_id = Some(id);
    h.reply_to_peer_id = peer;
    enums::MessageReplyHeader::MessageReplyHeader(h)
}

fn empty(id: i32) -> enums::Message {
    types::MessageEmpty { id, peer_id: None }.into()
}

/// A channels.getMessages answer.
fn answer(messages: Vec<enums::Message>) -> Vec<u8> {
    let a: enums::messages::Messages = types::messages::ChannelMessages {
        inexact: false,
        pts: 1,
        count: messages.len() as i32,
        offset_id_offset: None,
        messages,
        topics: vec![],
        chats: vec![
            channel(CHANNEL_ID, "group", true),
            channel(OTHER_ID, "other", false),
        ],
        users: vec![raw_user(USER_ID, "u", None, false)],
    }
    .into();
    a.to_bytes()
}

type Reads = Arc<Mutex<Vec<(u32, Vec<enums::InputMessage>)>>>;

/// A started client whose reads are answered by `read(by_id, ids)`.
async fn client(
    read: impl Fn(bool, &[enums::InputMessage]) -> Vec<u8> + Send + Sync + 'static,
) -> (Client, FakeServer, Reads, WorkDir) {
    let reads = Reads::default();
    let log = reads.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r| {
            let ids = match r.constructor_id() {
                functions::channels::GetMessages::CONSTRUCTOR_ID => {
                    functions::channels::GetMessages::from_bytes(&r.body)
                        .unwrap()
                        .id
                }
                functions::messages::GetMessages::CONSTRUCTOR_ID => {
                    functions::messages::GetMessages::from_bytes(&r.body)
                        .unwrap()
                        .id
                }
                _ => return None,
            };
            log.lock().unwrap().push((r.constructor_id(), ids.clone()));
            let by_id = matches!(ids.first(), Some(enums::InputMessage::InputMessageID(_)));
            Some(vec![Reply::Result(read(by_id, &ids))])
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("messages-read");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[raw_user(USER_ID, "u", None, false)],
            &[
                channel(CHANNEL_ID, "group", true),
                channel(OTHER_ID, "other", false),
            ],
        )
        .unwrap();
    (client, server, reads, dir)
}

/// test_a_message_read_by_id_keeps_its_chat_in_a_channel.
#[tokio::test]
async fn an_empty_message_read_by_id_keeps_its_channel() {
    let (client, _server, reads, _dir) = client(|_, _| answer(vec![empty(DELETED)])).await;
    let found = client
        .get_messages(
            chat_id(),
            MessageIds::Ids(vec![DELETED]),
            GetMessagesOptions::default(),
        )
        .await
        .unwrap();
    let [m] = found.as_slice() else {
        panic!("{found:?}")
    };
    assert!(m.empty && m.id == DELETED);
    let chat = m.chat.as_ref().unwrap();
    assert_eq!(
        (chat.id, chat.title.as_deref(), chat.kind),
        (chat_id(), Some("group"), ChatType::Supergroup)
    );
    let first = reads.lock().unwrap()[0].0;
    assert_eq!(first, functions::channels::GetMessages::CONSTRUCTOR_ID);
    client.stop().await;
}

/// test_a_message_read_by_id_keeps_its_chat_in_a_private_chat: outside
/// channels ids are global, so a message of another chat is not this one.
#[tokio::test]
async fn messages_of_other_chats_come_back_empty_in_private_chats() {
    for elsewhere in [
        empty(DELETED),
        common::raw_message(DELETED, common::peer_user(8), "elsewhere", false),
    ] {
        let (client, _server, reads, _dir) = client(move |_, _| {
            let a: enums::messages::Messages = types::messages::Messages {
                messages: vec![elsewhere.clone()],
                topics: vec![],
                chats: vec![],
                users: vec![raw_user(USER_ID, "u", None, false)],
            }
            .into();
            a.to_bytes()
        })
        .await;
        let found = client
            .get_messages(
                USER_ID,
                MessageIds::Ids(vec![DELETED]),
                GetMessagesOptions::default(),
            )
            .await
            .unwrap();
        let m = &found[0];
        assert!(m.empty && m.id == DELETED, "{m:?}");
        let chat = m.chat.as_ref().unwrap();
        assert_eq!(
            (chat.id, chat.kind, chat.first_name.as_deref()),
            (USER_ID, ChatType::Private, Some("u"))
        );
        assert_eq!(
            reads.lock().unwrap()[0].0,
            functions::messages::GetMessages::CONSTRUCTOR_ID
        );
        client.stop().await;
    }
}

/// test_replies_read_with_many_messages_keep_their_chat.
#[tokio::test]
async fn replies_are_read_and_keep_their_chat() {
    let (client, _server, reads, _dir) = client(|by_id, _| {
        if by_id {
            answer(vec![message(10, Some(reply_header(DELETED, None)))])
        } else {
            answer(vec![empty(DELETED)]) // The replied message
        }
    })
    .await;
    let found = client
        .get_messages(
            chat_id(),
            MessageIds::Ids(vec![10]),
            GetMessagesOptions::default(),
        )
        .await
        .unwrap();
    let reply = found[0].reply_to_message.as_ref().unwrap();
    assert!(reply.empty);
    assert_eq!(reply.chat.as_ref().map(|c| c.id), Some(chat_id()));
    let reads = reads.lock().unwrap().clone();
    assert_eq!(reads.len(), 2);
    assert_eq!(
        reads[1].1,
        vec![enums::InputMessage::InputMessageReplyTo(Box::new(
            types::InputMessageReplyTo { id: 10 }
        ))]
    );
    client.stop().await;
}

/// A reply to a message of another chat: the replied message is one of that chat.
#[tokio::test]
async fn a_reply_to_another_chat_keeps_that_chat() {
    let other: enums::Peer = types::PeerChannel {
        channel_id: OTHER_ID,
    }
    .into();
    let (client, _server, _reads, _dir) = client(move |by_id, _| {
        if by_id {
            answer(vec![message(
                10,
                Some(reply_header(DELETED, Some(other.clone()))),
            )])
        } else {
            answer(vec![empty(DELETED)])
        }
    })
    .await;
    let found = client
        .get_messages(
            chat_id(),
            MessageIds::Ids(vec![10]),
            GetMessagesOptions::default(),
        )
        .await
        .unwrap();
    let reply = found[0].reply_to_message.as_ref().unwrap();
    assert_eq!(
        reply.chat.as_ref().map(|c| c.id),
        Some(get_channel_id(OTHER_ID))
    );
    client.stop().await;
}

/// replies = 0 reads no reply; replies = 2 reads the reply of the reply.
#[tokio::test]
async fn the_reply_depth_is_bounded() {
    let (client, _server, reads, _dir) = client(|by_id, ids| {
        if by_id {
            return answer(vec![message(10, Some(reply_header(9, None)))]);
        }
        // Each message replies to the one before it.
        let enums::InputMessage::InputMessageReplyTo(r) = &ids[0] else {
            panic!("{ids:?}")
        };
        answer(vec![message(r.id - 1, Some(reply_header(r.id - 2, None)))])
    })
    .await;
    let none = client
        .get_messages(
            chat_id(),
            MessageIds::Ids(vec![10]),
            GetMessagesOptions {
                replies: 0,
                ..GetMessagesOptions::default()
            },
        )
        .await
        .unwrap();
    assert!(none[0].reply_to_message.is_none());
    assert_eq!(reads.lock().unwrap().len(), 1);
    let two = client
        .get_messages(
            chat_id(),
            MessageIds::Ids(vec![10]),
            GetMessagesOptions {
                replies: 2,
                ..GetMessagesOptions::default()
            },
        )
        .await
        .unwrap();
    let first = two[0].reply_to_message.as_ref().unwrap();
    assert_eq!(first.id, 9);
    let second = first.reply_to_message.as_ref().unwrap();
    assert_eq!(second.id, 8);
    assert!(second.reply_to_message.is_none(), "depth 2");
    assert_eq!(reads.lock().unwrap().len(), 4);
    client.stop().await;
}

#[tokio::test]
async fn read_messages_are_cached() {
    let (client, _server, _reads, _dir) = client(|_, _| answer(vec![message(10, None)])).await;
    assert!(client.cached_message(chat_id(), 10).is_none());
    client
        .get_messages(
            chat_id(),
            MessageIds::Ids(vec![10]),
            GetMessagesOptions::default(),
        )
        .await
        .unwrap();
    assert_eq!(client.cached_message(chat_id(), 10).map(|m| m.id), Some(10));
    assert!(
        client
            .get_messages(
                chat_id(),
                MessageIds::Ids(vec![]),
                GetMessagesOptions::default()
            )
            .await
            .is_err(),
        "pyrofork: ValueError without ids"
    );
    client.stop().await;
}

// ---- Messages of updates (test_empty_messages.py from_update cases, test_update_reads.py flood waits)

/// A started client whose reads are answered by `read`, with a handler
/// sending every new message to the returned channel.
async fn listening(
    read: impl Fn(bool, &[enums::InputMessage]) -> Result<Vec<u8>, (i32, &'static str)>
        + Send
        + Sync
        + 'static,
) -> (
    Client,
    FakeServer,
    Reads,
    WorkDir,
    tokio::sync::mpsc::UnboundedReceiver<pyrorust::types::Message>,
) {
    let reads = Reads::default();
    let log = reads.clone();
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(move |r| {
            if r.constructor_id() != functions::channels::GetMessages::CONSTRUCTOR_ID {
                return None;
            }
            let ids = functions::channels::GetMessages::from_bytes(&r.body)
                .unwrap()
                .id;
            log.lock().unwrap().push((r.constructor_id(), ids.clone()));
            let by_id = matches!(ids.first(), Some(enums::InputMessage::InputMessageID(_)));
            Some(vec![match read(by_id, &ids) {
                Ok(bytes) => Reply::Result(bytes),
                Err((code, message)) => Reply::Error(code, message.into()),
            }])
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("update-reads");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[raw_user(USER_ID, "u", None, false)],
            &[
                channel(CHANNEL_ID, "group", true),
                channel(OTHER_ID, "other", false),
            ],
        )
        .unwrap();
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    client.add_handler(
        pyrorust::Handler::message(
            move |_client, message| {
                let tx = tx.clone();
                async move {
                    let _ = tx.send(message);
                    Ok(())
                }
            },
            None,
        ),
        0,
    );
    (client, server, reads, dir, rx)
}

fn push(server: &FakeServer, message: enums::Message) {
    let update: enums::Updates = types::Updates {
        updates: vec![types::UpdateNewChannelMessage {
            message,
            pts: 1,
            pts_count: 1,
        }
        .into()],
        users: vec![raw_user(USER_ID, "u", None, false)],
        chats: vec![
            channel(CHANNEL_ID, "group", true),
            channel(OTHER_ID, "other", false),
        ],
        date: 1,
        seq: 0,
    }
    .into();
    assert!(server.push(Reply::Body(update.to_bytes())));
}

/// test_a_reply_to_a_deleted_message_keeps_the_chat_of_the_replied_message.
#[tokio::test]
async fn an_update_reads_its_replied_message() {
    let other: enums::Peer = types::PeerChannel {
        channel_id: OTHER_ID,
    }
    .into();
    for (peer, expected_chat) in [(None, chat_id()), (Some(other), get_channel_id(OTHER_ID))] {
        let (client, server, reads, _dir, mut rx) =
            listening(|_, _| Ok(answer(vec![empty(DELETED)]))).await;
        push(&server, message(10, Some(reply_header(DELETED, peer))));
        let got = common::next(&mut rx).await;
        let reply = got.reply_to_message.unwrap();
        assert!(reply.empty);
        assert_eq!(reply.chat.map(|c| c.id), Some(expected_chat));
        assert_eq!(reads.lock().unwrap().len(), 1);
        client.stop().await;
    }
}

/// test_a_deleted_pinned_message_keeps_its_id_and_chat.
#[tokio::test]
async fn a_deleted_pinned_message_keeps_its_id_and_chat() {
    let (client, server, _reads, _dir, mut rx) =
        listening(|_, _| Ok(answer(vec![empty(11)]))).await;
    let enums::Message::MessageService(mut pin) =
        enums::Message::from_bytes(&golden("types.messageService unset")).unwrap()
    else {
        panic!("not a service message")
    };
    pin.id = 11;
    pin.peer_id = in_channel();
    pin.action = enums::MessageAction::MessageActionPinMessage;
    pin.reply_to = Some(reply_header(9, None));
    push(&server, enums::Message::MessageService(pin));
    let got = common::next(&mut rx).await;
    assert_eq!(
        got.service,
        Some(pyrorust::types::MessageServiceType::PinnedMessage)
    );
    let pinned = got.pinned_message.unwrap();
    assert!(pinned.empty);
    assert_eq!((pinned.id, pinned.chat.map(|c| c.id)), (9, Some(chat_id())));
    client.stop().await;
}

/// test_a_to_do_completion_says_its_service_type.
#[tokio::test]
async fn a_to_do_completion_reads_its_list() {
    for (reply_to, reply_id) in [
        (Some(reply_header(DELETED, None)), Some(DELETED)),
        (None, None),
    ] {
        let (client, server, _reads, _dir, mut rx) =
            listening(|_, _| Ok(answer(vec![empty(DELETED)]))).await;
        let enums::Message::MessageService(mut done) =
            enums::Message::from_bytes(&golden("types.messageService unset")).unwrap()
        else {
            panic!("not a service message")
        };
        done.id = 12;
        done.peer_id = in_channel();
        done.reply_to = reply_to;
        done.action = types::MessageActionTodoCompletions {
            completed: vec![1],
            incompleted: vec![],
        }
        .into();
        push(&server, enums::Message::MessageService(done));
        let got = common::next(&mut rx).await;
        assert_eq!(
            got.service,
            Some(pyrorust::types::MessageServiceType::TodoTasksCompletion)
        );
        assert_eq!(got.reply_to_message_id, reply_id);
        let reply = got.reply_to_message.unwrap();
        assert!(reply.empty);
        assert_eq!(reply.chat.map(|c| c.id), Some(chat_id()));
        client.stop().await;
    }
}

/// test_update_reads.py: a long flood wait while reading a related message
/// does not hold the update, and nothing is read until it is over.
#[tokio::test]
async fn a_long_flood_wait_skips_related_reads() {
    let (client, server, reads, _dir, mut rx) =
        listening(|_, _| Err((420, "FLOOD_WAIT_100"))).await;
    push(&server, message(10, Some(reply_header(DELETED, None))));
    let first = common::next(&mut rx).await;
    assert!(
        first.reply_to_message.is_none(),
        "handled without its reply"
    );
    push(&server, message(11, Some(reply_header(DELETED, None))));
    let second = common::next(&mut rx).await;
    assert!(second.reply_to_message.is_none());
    assert_eq!(
        reads.lock().unwrap().len(),
        1,
        "no read during the flood wait"
    );
    client.stop().await;
}

/// The cache answers replies to messages already seen.
#[tokio::test]
async fn replies_to_cached_messages_are_not_read() {
    let (client, server, reads, _dir, mut rx) =
        listening(|_, _| Ok(answer(vec![empty(DELETED)]))).await;
    push(&server, message(20, None));
    common::next(&mut rx).await;
    push(&server, message(21, Some(reply_header(20, None))));
    let got = common::next(&mut rx).await;
    assert_eq!(got.reply_to_message.map(|r| r.id), Some(20));
    assert!(reads.lock().unwrap().is_empty());
    client.stop().await;
}
