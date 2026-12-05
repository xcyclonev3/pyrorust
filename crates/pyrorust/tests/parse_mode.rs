//! set_parse_mode: the example of pyrofork's docstring, sent after each
//! `set_parse_mode` and with a parse mode given to the method, compared with
//! what pyrofork's parser makes of it (tests/vectors/gen_parse_mode_vectors.py).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use pyrorust::parser::ParseMode;
use pyrorust::{Client, ClientConfig, SendOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, Reply};
use pyrorust_tl::{enums, functions, types, Identifiable, Serializable};
use serde_json::Value;

use common::{raw_user, responder, sent, started, WorkDir, DATE, USER_ID};

fn mode(name: &str) -> ParseMode {
    match name {
        "DEFAULT" => ParseMode::Default,
        "MARKDOWN" => ParseMode::Markdown,
        "HTML" => ParseMode::Html,
        "DISABLED" => ParseMode::Disabled,
        other => panic!("unknown parse mode {other}"),
    }
}

#[tokio::test]
async fn texts_follow_the_global_parse_mode_as_pyrofork() {
    let server = FakeServer::start(
        TransportKind::Abridged,
        responder(|r| {
            (r.constructor_id() == functions::messages::SendMessage::CONSTRUCTOR_ID).then(|| {
                let sent: enums::Updates = types::UpdateShortSentMessage {
                    out: true,
                    id: 55,
                    pts: 10,
                    pts_count: 1,
                    date: DATE,
                    media: None,
                    entities: None,
                    ttl_period: None,
                }
                .into();
                vec![Reply::Result(sent.to_bytes())]
            })
        }),
    )
    .await
    .unwrap();
    let dir = WorkDir::new("parse-mode");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(USER_ID, "Alice", Some("alice"), false)], &[])
        .unwrap();
    assert_eq!(client.parse_mode(), ParseMode::Default);
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_parse_mode.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 7);
    for (i, case) in cases.iter().enumerate() {
        let global = mode(case["global"].as_str().unwrap());
        // A clone shares the setting.
        client.clone().set_parse_mode(global);
        assert_eq!(client.parse_mode(), global);
        let options = SendOptions {
            parse_mode: case["given"].as_str().map(mode),
            ..SendOptions::default()
        };
        client
            .send_message(USER_ID, case["text"].as_str().unwrap(), options)
            .await
            .unwrap();
        let requests: Vec<functions::messages::SendMessage> = sent(&server);
        let request = &requests[i];
        assert_eq!(request.message, case["message"].as_str().unwrap(), "{case}");
        let entities: Vec<String> = request
            .entities
            .iter()
            .flatten()
            .map(|e| hex::encode(e.to_bytes()))
            .collect();
        let expected: Vec<String> = case["entities"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e.as_str().unwrap().to_string())
            .collect();
        assert_eq!(entities, expected, "{case}");
        assert_eq!(
            request.entities.is_none(),
            case["no_entities"].as_bool().unwrap(),
            "{case}"
        );
    }
    client.stop().await;
}

#[test]
fn the_parse_mode_starts_as_configured() {
    let dir = WorkDir::new("parse-mode-config");
    let client = Client::new(ClientConfig {
        parse_mode: ParseMode::Html,
        workdir: dir.0.clone(),
        ..ClientConfig::new("test", 1, "x")
    });
    assert_eq!(client.parse_mode(), ParseMode::Html);
    client.set_parse_mode(ParseMode::Markdown);
    assert_eq!(client.parse_mode(), ParseMode::Markdown);
    assert_eq!(
        client.config().parse_mode,
        ParseMode::Html,
        "the setting stays"
    );
}
