//! `ClientConfig::method_sleep_threshold`: the fixed flood wait thresholds of paged reads and
//! file transfers follow the config when it is set.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::time::Duration;

use pyrorust::{
    Client, ClientConfig, ClientError, CopyOptions, GetChatHistoryOptions, GetChatMembersOptions,
    GetMessagesOptions, MessageIds, UploadSource,
};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

use common::{config, raw_user, responder, session_file, WorkDir};

const WAIT_LIMIT: Duration = Duration::from_secs(5);

fn is_flood_wait(error: &ClientError) -> bool {
    format!("{error:?}").contains("FLOOD_WAIT")
}

fn empty_page() -> Vec<u8> {
    let page: enums::messages::Messages = types::messages::Messages {
        messages: vec![],
        topics: vec![],
        chats: vec![],
        users: vec![],
    }
    .into();
    page.to_bytes()
}

/// A started client whose server answers the first request `id` with the flood wait `flood`, and
/// the next ones with an empty page (history) or `true`.
async fn client(
    threshold: Option<i64>,
    id: u32,
    flood: &'static str,
) -> (Client, FakeServer, WorkDir) {
    let first = std::sync::atomic::AtomicBool::new(true);
    let serve = responder(move |r: &ReceivedRequest| {
        if r.constructor_id() != id {
            return None;
        }
        if first.swap(false, std::sync::atomic::Ordering::SeqCst) {
            return Some(vec![Reply::Error(420, flood.into())]);
        }
        Some(vec![Reply::Result(
            if id == functions::messages::GetHistory::CONSTRUCTOR_ID {
                empty_page()
            } else {
                true.to_bytes()
            },
        )])
    });
    let server = FakeServer::start(TransportKind::Abridged, serve)
        .await
        .unwrap();
    let dir = WorkDir::new("method-sleep-threshold");
    session_file(&dir, Some(common::BOT_ID));
    let client = Client::new(ClientConfig {
        method_sleep_threshold: threshold,
        ..config(&server, &dir)
    });
    client.start().await.unwrap();
    client
        .fetch_peers(&[raw_user(8, "Bob", None, false)], &[])
        .unwrap();
    (client, server, dir)
}

#[tokio::test]
async fn history_page_flood_wait_uses_config() {
    let (client, _server, _dir) = client(
        Some(5),
        functions::messages::GetHistory::CONSTRUCTOR_ID,
        "FLOOD_WAIT_30",
    )
    .await;
    let outcome = tokio::time::timeout(
        WAIT_LIMIT,
        client.get_chat_history(8, GetChatHistoryOptions::default()),
    )
    .await
    .expect("the flood wait of 30 s was waited out");
    let error = outcome.expect_err("a flood wait over the threshold fails");
    assert!(is_flood_wait(&error), "{error:?}");
    client.stop().await;
}

#[tokio::test]
async fn history_default_still_waits_short_floods() {
    let (client, server, _dir) = client(
        None,
        functions::messages::GetHistory::CONSTRUCTOR_ID,
        "FLOOD_WAIT_2",
    )
    .await;
    let messages = client
        .get_chat_history(8, GetChatHistoryOptions::default())
        .await
        .unwrap();
    assert!(messages.is_empty());
    assert_eq!(
        common::sent::<functions::messages::GetHistory>(&server).len(),
        2
    );
    client.stop().await;
}

#[tokio::test]
async fn transfer_part_uses_config() {
    let (client, _server, _dir) = client(
        Some(0),
        functions::upload::SaveFilePart::CONSTRUCTOR_ID,
        "FLOOD_WAIT_3",
    )
    .await;
    let outcome = tokio::time::timeout(
        WAIT_LIMIT,
        client.save_file(
            UploadSource::Bytes {
                data: vec![7; 1000],
                name: "a.bin".into(),
            },
            None,
        ),
    )
    .await
    .expect("the flood wait of 3 s was waited out");
    let error = outcome.expect_err("a flood wait over the threshold fails");
    assert!(is_flood_wait(&error), "{error:?}");
    client.stop().await;
}

#[tokio::test]
async fn get_chat_members_page_flood_wait_uses_config() {
    let (client, _server, _dir) = client(
        Some(5),
        functions::channels::GetParticipants::CONSTRUCTOR_ID,
        "FLOOD_WAIT_30",
    )
    .await;
    let enums::Chat::Channel(mut channel) =
        enums::Chat::from_bytes(&common::golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    channel.id = 1_234_567_890;
    channel.access_hash = Some(99);
    channel.megagroup = true;
    client
        .fetch_peers(&[], &[enums::Chat::Channel(channel)])
        .unwrap();
    let outcome = tokio::time::timeout(
        WAIT_LIMIT,
        client.get_chat_members(-1_001_234_567_890, GetChatMembersOptions::default()),
    )
    .await
    .expect("the flood wait of 30 s was waited out");
    let error = outcome.expect_err("a flood wait over the threshold fails");
    assert!(is_flood_wait(&error), "{error:?}");
    client.stop().await;
}

#[tokio::test]
async fn get_messages_default_follows_method_sleep_threshold() {
    let (client, _server, _dir) = client(
        Some(5),
        functions::messages::GetMessages::CONSTRUCTOR_ID,
        "FLOOD_WAIT_30",
    )
    .await;
    let outcome = tokio::time::timeout(
        WAIT_LIMIT,
        client.get_messages(8, MessageIds::Ids(vec![1]), GetMessagesOptions::default()),
    )
    .await
    .expect("the flood wait of 30 s was waited out");
    let error = outcome.expect_err("a flood wait over the threshold fails");
    assert!(is_flood_wait(&error), "{error:?}");
    client.stop().await;
}

#[tokio::test]
async fn copy_message_follows_method_sleep_threshold() {
    let (client, _server, _dir) = client(
        Some(5),
        functions::messages::GetMessages::CONSTRUCTOR_ID,
        "FLOOD_WAIT_30",
    )
    .await;
    let outcome = tokio::time::timeout(
        WAIT_LIMIT,
        client.copy_message(8, 8, 1, CopyOptions::default()),
    )
    .await
    .expect("the flood wait of 30 s was waited out");
    let error = outcome.expect_err("a flood wait over the threshold fails");
    assert!(is_flood_wait(&error), "{error:?}");
    client.stop().await;
}

#[tokio::test]
async fn get_messages_explicit_threshold_wins_over_config() {
    let (client, server, _dir) = client(
        Some(0),
        functions::messages::GetMessages::CONSTRUCTOR_ID,
        "FLOOD_WAIT_1",
    )
    .await;
    let options = GetMessagesOptions {
        sleep_threshold: 5,
        ..GetMessagesOptions::default()
    };
    let _ = client
        .get_messages(8, MessageIds::Ids(vec![1]), options)
        .await;
    assert_eq!(
        common::sent::<functions::messages::GetMessages>(&server).len(),
        2
    );
    client.stop().await;
}
