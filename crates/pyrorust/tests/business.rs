//! Business connections (pyrofork `get_business_connection`, the business
//! routing of `Client.invoke`, `BotBusinessConnectHandler`): requests through
//! a connection go to its data center, the connection is read once for the
//! requests waiting for it, and not again for a minute when Telegram refuses.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use pyrorust::types::BotBusinessConnection;
use pyrorust::{Client, ClientConfig, ClientError, Handler};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

use common::{config, me, raw_user, responder, session_file, test_rsa_key, WorkDir, BOT_ID};

const OWNER: i64 = 4242;

fn raw_connection(id: &str, dc_id: i32, rights: bool) -> enums::BotBusinessConnection {
    types::BotBusinessConnection {
        disabled: false,
        connection_id: id.into(),
        user_id: OWNER,
        dc_id,
        date: common::DATE,
        rights: rights.then(|| {
            types::BusinessBotRights {
                reply: true,
                read_messages: true,
                delete_sent_messages: false,
                delete_received_messages: false,
                edit_name: false,
                edit_bio: false,
                edit_profile_photo: false,
                edit_username: false,
                view_gifts: true,
                sell_gifts: false,
                change_gift_settings: false,
                transfer_and_upgrade_gifts: false,
                transfer_stars: false,
                manage_stories: false,
            }
            .into()
        }),
    }
    .into()
}

fn connect_updates(connections: Vec<enums::BotBusinessConnection>) -> enums::Updates {
    types::Updates {
        updates: connections
            .into_iter()
            .enumerate()
            .map(|(i, connection)| {
                types::UpdateBotBusinessConnect {
                    connection,
                    qts: 1 + i as i32,
                }
                .into()
            })
            .collect(),
        users: vec![raw_user(OWNER, "Owner", Some("owner"), false)],
        chats: vec![],
        date: common::DATE,
        seq: 0,
    }
    .into()
}

/// What the server knows: the connections (by id: data center), whether
/// reading them fails, how long a read takes.
#[derive(Clone, Default)]
struct Known {
    dc_of: Vec<(&'static str, i32)>,
    refuse: bool,
    read_delay: Option<Duration>,
}

async fn start(test: &str, known: Known) -> (Client, FakeServer, WorkDir) {
    let reads = Arc::new(AtomicUsize::new(0));
    let serve = responder(move |r: &ReceivedRequest| match r.constructor_id() {
        functions::account::GetBotBusinessConnection::CONSTRUCTOR_ID => {
            reads.fetch_add(1, Ordering::SeqCst);
            let q = functions::account::GetBotBusinessConnection::from_bytes(&r.body).unwrap();
            if known.refuse {
                return Some(vec![Reply::Error(400, "CONNECTION_ID_INVALID".into())]);
            }
            let dc = known
                .dc_of
                .iter()
                .find(|(id, _)| *id == q.connection_id)
                .map(|(_, dc)| *dc)
                .unwrap();
            // Another connection comes along: only the asked one counts.
            let answer = connect_updates(vec![
                raw_connection("other", 5, false),
                raw_connection(&q.connection_id, dc, true),
            ]);
            let reply = Reply::Result(answer.to_bytes());
            Some(vec![match known.read_delay {
                Some(d) => Reply::After(d, Box::new(reply)),
                None => reply,
            }])
        }
        functions::InvokeWithBusinessConnection::<functions::help::GetConfig>::CONSTRUCTOR_ID => {
            Some(vec![Reply::Result(hex::decode(common::CONFIG).unwrap())])
        }
        functions::auth::ExportAuthorization::CONSTRUCTOR_ID => {
            let e: enums::auth::ExportedAuthorization = types::auth::ExportedAuthorization {
                id: 1,
                bytes: b"x".to_vec(),
            }
            .into();
            Some(vec![Reply::Result(e.to_bytes())])
        }
        functions::auth::ImportAuthorization::CONSTRUCTOR_ID => {
            let a: enums::auth::Authorization = types::auth::Authorization {
                setup_password_required: false,
                otherwise_relogin_days: None,
                tmp_sessions: None,
                future_auth_token: None,
                user: me(),
            }
            .into();
            Some(vec![Reply::Result(a.to_bytes())])
        }
        _ => None,
    });
    let (rsa, d) = test_rsa_key();
    let server =
        FakeServer::start_with_key_exchange(TransportKind::Abridged, serve, rsa.clone(), d)
            .await
            .unwrap();
    let dir = WorkDir::new(test);
    session_file(&dir, Some(BOT_ID));
    let client = Client::new(ClientConfig {
        server_keys: vec![rsa],
        ..config(&server, &dir)
    });
    client.start().await.unwrap();
    (client, server, dir)
}

fn count(server: &FakeServer, id: u32) -> usize {
    server
        .requests()
        .iter()
        .filter(|r| r.constructor_id() == id)
        .count()
}

const READ: u32 = functions::account::GetBotBusinessConnection::CONSTRUCTOR_ID;
const EXPORT: u32 = functions::auth::ExportAuthorization::CONSTRUCTOR_ID;
const THROUGH: u32 =
    functions::InvokeWithBusinessConnection::<functions::help::GetConfig>::CONSTRUCTOR_ID;

#[tokio::test]
async fn a_connection_is_read_and_kept() {
    let known = Known {
        dc_of: vec![("c1", 2)],
        ..Known::default()
    };
    let (client, server, _dir) = start("business-read", known).await;
    let c = client.get_business_connection("c1").await.unwrap();
    assert_eq!(c.bot_connection_id, "c1");
    assert_eq!(
        (c.user.id, c.user.first_name.as_deref()),
        (OWNER, Some("Owner"))
    );
    assert_eq!(c.dc_id, 2);
    assert!(c.can_reply && !c.is_disabled);
    let rights = c.rights.unwrap();
    assert!(rights.can_read_messages && rights.can_view_gifts_and_stars);
    assert!(!rights.can_transfer_stars);
    // Kept: a request through it doesn't read it again.
    client
        .invoke_with_business_connection("c1", &functions::help::GetConfig {})
        .await
        .unwrap();
    assert_eq!(count(&server, READ), 1);
    // On the account's own data center: the client's session.
    assert_eq!(count(&server, EXPORT), 0);
    let through = server
        .requests()
        .into_iter()
        .find(|r| r.constructor_id() == THROUGH)
        .unwrap();
    let q = functions::InvokeWithBusinessConnection::<functions::help::GetConfig>::from_bytes(
        &through.body,
    )
    .unwrap();
    assert_eq!(q.connection_id, "c1");
    client.stop().await;
}

#[tokio::test]
async fn requests_go_to_the_data_center_of_the_connection() {
    let known = Known {
        dc_of: vec![("c4", 4)],
        ..Known::default()
    };
    let (client, server, _dir) = start("business-dc", known).await;
    let through = || client.invoke_with_business_connection("c4", &functions::help::GetConfig {});
    through().await.unwrap();
    let connections = server.connections();
    through().await.unwrap();
    // Read once, one session on data center 4 for both requests.
    assert_eq!(count(&server, READ), 1);
    assert_eq!(count(&server, EXPORT), 1);
    assert_eq!(server.connections(), connections);
    assert_eq!(count(&server, THROUGH), 2);
    client.stop().await;
}

#[tokio::test]
async fn waiting_requests_share_one_read() {
    let known = Known {
        dc_of: vec![("c2", 2)],
        read_delay: Some(Duration::from_millis(200)),
        ..Known::default()
    };
    let (client, server, _dir) = start("business-shared-read", known).await;
    let calls = (0..4).map(|_| {
        let client = client.clone();
        tokio::spawn(async move {
            client
                .invoke_with_business_connection("c2", &functions::help::GetConfig {})
                .await
        })
    });
    for call in calls.collect::<Vec<_>>() {
        call.await.unwrap().unwrap();
    }
    assert_eq!(count(&server, READ), 1);
    assert_eq!(count(&server, THROUGH), 4);
    client.stop().await;
}

#[tokio::test]
async fn an_unreadable_connection_is_not_read_again_for_a_minute() {
    let known = Known {
        refuse: true,
        ..Known::default()
    };
    let (client, server, _dir) = start("business-unreadable", known).await;
    let result = client.get_business_connection("bad").await;
    assert!(
        matches!(result, Err(ClientError::Invocation(_))),
        "{result:?}"
    );
    for _ in 0..2 {
        // The client's session: Telegram answers about the connection.
        client
            .invoke_with_business_connection("bad2", &functions::help::GetConfig {})
            .await
            .unwrap();
    }
    // get_business_connection("bad"), then "bad2" once.
    assert_eq!(count(&server, READ), 2);
    assert_eq!(count(&server, EXPORT), 0);
    client.stop().await;
}

#[tokio::test]
async fn connections_from_updates_reach_handlers_and_are_kept() {
    let (client, server, _dir) = start("business-updates", Known::default()).await;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<BotBusinessConnection>();
    client.add_handler(
        Handler::bot_business_connect(
            move |_client, connection| {
                let tx = tx.clone();
                async move {
                    let _ = tx.send(connection);
                    Ok(())
                }
            },
            None,
        ),
        0,
    );
    let update = connect_updates(vec![raw_connection("pushed", 4, false)]);
    assert!(server.push(Reply::Body(update.to_bytes())));
    let connection = common::next(&mut rx).await;
    assert_eq!(connection.bot_connection_id, "pushed");
    assert_eq!(connection.user.username.as_deref(), Some("owner"));
    assert!(!connection.can_reply && connection.rights.is_none());
    // Kept: requests through it go to data center 4 without reading it.
    client
        .invoke_with_business_connection("pushed", &functions::help::GetConfig {})
        .await
        .unwrap();
    assert_eq!(count(&server, READ), 0);
    assert_eq!(count(&server, EXPORT), 1);
    client.stop().await;
}

#[tokio::test]
async fn business_messages_reach_their_own_handlers() {
    let (client, server, _dir) = start("business-messages", Known::default()).await;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let seen = |kind: &'static str, tx: &tokio::sync::mpsc::UnboundedSender<String>| {
        let tx = tx.clone();
        move |_client: Client, m: pyrorust::types::Message| {
            let tx = tx.clone();
            async move {
                let _ = tx.send(format!(
                    "{kind} {} {:?} {:?}",
                    m.id,
                    m.business_connection_id,
                    m.chat.map(|c| c.id)
                ));
                Ok(())
            }
        }
    };
    client.add_handler(Handler::bot_business_message(seen("new", &tx), None), 0);
    client.add_handler(
        Handler::edited_bot_business_message(seen("edited", &tx), None),
        0,
    );
    let deleted = tx.clone();
    client.add_handler(
        Handler::deleted_bot_business_messages(move |_client, d| {
            let tx = deleted.clone();
            async move {
                let _ = tx.send(format!(
                    "deleted {:?} {} {}",
                    d.ids, d.chat_id, d.business_connection_id
                ));
                Ok(())
            }
        }),
        0,
    );
    // Plain message handlers don't see business messages (another group,
    // so a wrong match would show).
    client.add_handler(Handler::message(seen("plain", &tx), None), 1);
    client.add_handler(Handler::edited_message(seen("plain edited", &tx), None), 2);
    client.add_handler(
        Handler::deleted_messages(move |_client, (ids, _)| {
            let tx = tx.clone();
            async move {
                let _ = tx.send(format!("plain deleted {ids:?}"));
                Ok(())
            }
        }),
        3,
    );
    let message = common::raw_message(5, common::peer_user(OWNER), "hi", false);
    let update = types::Updates {
        updates: vec![
            types::UpdateBotNewBusinessMessage {
                connection_id: "c1".into(),
                message: message.clone(),
                reply_to_message: None,
                qts: 1,
            }
            .into(),
            types::UpdateBotEditBusinessMessage {
                connection_id: "c1".into(),
                message,
                reply_to_message: None,
                qts: 2,
            }
            .into(),
            types::UpdateBotDeleteBusinessMessage {
                connection_id: "c1".into(),
                peer: common::peer_user(OWNER),
                messages: vec![5, 6],
                qts: 3,
            }
            .into(),
        ],
        users: vec![raw_user(OWNER, "Owner", Some("owner"), false)],
        chats: vec![],
        date: common::DATE,
        seq: 0,
    };
    let update: enums::Updates = update.into();
    assert!(server.push(Reply::Body(update.to_bytes())));
    let mut got = Vec::new();
    for _ in 0..3 {
        got.push(common::next(&mut rx).await);
    }
    got.sort();
    assert_eq!(
        got,
        [
            format!("deleted [5, 6] {OWNER} c1"),
            format!("edited 5 Some(\"c1\") Some({OWNER})"),
            format!("new 5 Some(\"c1\") Some({OWNER})"),
        ]
    );
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(
        rx.try_recv().is_err(),
        "a plain handler saw a business update"
    );
    client.stop().await;
}
