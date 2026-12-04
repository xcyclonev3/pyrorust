//! Inline message edits off the golden path (the requests themselves are
//! compared with pyrofork's in tests/input_media.rs): the session on the
//! inline message's data center, MEDIA_EMPTY tries and malformed ids.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use pyrorust::types::{pack_inline_message_id, InputMediaPhoto};
use pyrorust::{Client, ClientConfig, ClientError, InputFile};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Identifiable, Serializable};

use common::{config, me, responder, session_file, test_rsa_key, WorkDir, BOT_ID};

fn inline_id(dc_id: i32) -> String {
    pack_inline_message_id(
        &types::InputBotInlineMessageID64 {
            dc_id,
            owner_id: BOT_ID,
            id: 77,
            access_hash: -5,
        }
        .into(),
    )
}

/// Answers the authorization transfer and the edits: `edit` gives the
/// answer of the n-th edit (from 1).
async fn start(
    test: &str,
    edit: impl Fn(usize) -> Reply + Send + Sync + 'static,
) -> (Client, FakeServer, WorkDir) {
    let edits = Arc::new(AtomicUsize::new(0));
    let serve = responder(move |r: &ReceivedRequest| match r.constructor_id() {
        functions::messages::EditInlineBotMessage::CONSTRUCTOR_ID => {
            Some(vec![edit(edits.fetch_add(1, Ordering::SeqCst) + 1)])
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

#[tokio::test]
async fn another_data_center_gets_its_own_session_once() {
    let (client, server, _dir) = start("inline-other-dc", |_| Reply::Result(true.to_bytes())).await;
    let id = inline_id(4);
    assert!(client.edit_inline_reply_markup(&id, None).await.unwrap());
    assert!(client
        .edit_inline_text(&id, "t", Default::default())
        .await
        .unwrap());
    // The authorization went to data center 4 once; both edits ran there.
    assert_eq!(
        count(
            &server,
            functions::auth::ExportAuthorization::CONSTRUCTOR_ID
        ),
        1
    );
    assert_eq!(
        count(
            &server,
            functions::auth::ImportAuthorization::CONSTRUCTOR_ID
        ),
        1
    );
    assert_eq!(
        count(
            &server,
            functions::messages::EditInlineBotMessage::CONSTRUCTOR_ID
        ),
        2
    );
    // On the account's own data center, no other session (nor connection).
    let connections = server.connections();
    assert!(client
        .edit_inline_reply_markup(&inline_id(2), None)
        .await
        .unwrap());
    assert_eq!(server.connections(), connections);
    assert_eq!(
        count(
            &server,
            functions::auth::ExportAuthorization::CONSTRUCTOR_ID
        ),
        1
    );
    client.stop().await;
}

fn photo() -> InputMediaPhoto {
    InputMediaPhoto::new(InputFile::Url("https://example.com/a.jpg".into()))
}

#[tokio::test]
async fn media_empty_is_tried_again() {
    let (client, server, _dir) = start("inline-media-empty", |n| match n {
        1 => Reply::Error(400, "MEDIA_EMPTY".into()),
        _ => Reply::Result(true.to_bytes()),
    })
    .await;
    assert!(client
        .edit_inline_media(&inline_id(2), photo(), None)
        .await
        .unwrap());
    assert_eq!(
        count(
            &server,
            functions::messages::EditInlineBotMessage::CONSTRUCTOR_ID
        ),
        2
    );
    client.stop().await;
}

#[tokio::test]
async fn media_empty_is_tried_three_times_and_other_errors_once() {
    let (client, server, _dir) = start("inline-media-errors", |_| {
        Reply::Error(400, "MEDIA_EMPTY".into())
    })
    .await;
    let result = client.edit_inline_media(&inline_id(2), photo(), None).await;
    assert!(
        matches!(result, Err(ClientError::Invocation(_))),
        "{result:?}"
    );
    assert_eq!(
        count(
            &server,
            functions::messages::EditInlineBotMessage::CONSTRUCTOR_ID
        ),
        3
    );
    client.stop().await;

    let (client, server, _dir) = start("inline-not-modified", |_| {
        Reply::Error(400, "MESSAGE_NOT_MODIFIED".into())
    })
    .await;
    let result = client.edit_inline_media(&inline_id(2), photo(), None).await;
    assert!(
        matches!(result, Err(ClientError::Invocation(_))),
        "{result:?}"
    );
    assert_eq!(
        count(
            &server,
            functions::messages::EditInlineBotMessage::CONSTRUCTOR_ID
        ),
        1
    );
    client.stop().await;
}

#[tokio::test]
async fn a_malformed_inline_message_id_is_refused() {
    let (client, server, _dir) =
        start("inline-malformed", |_| Reply::Result(true.to_bytes())).await;
    for result in [
        client
            .edit_inline_text("not base64!", "t", Default::default())
            .await,
        client.edit_inline_reply_markup("AAAA", None).await,
        client.edit_inline_media("", photo(), None).await,
    ] {
        assert!(
            matches!(result, Err(ClientError::InvalidArgument(_))),
            "{result:?}"
        );
    }
    assert_eq!(
        count(
            &server,
            functions::messages::EditInlineBotMessage::CONSTRUCTOR_ID
        ),
        0
    );
    client.stop().await;
}
