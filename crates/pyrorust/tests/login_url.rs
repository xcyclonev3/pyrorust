//! get_login_url_info, get_login_url, get_external_link_info and
//! get_external_link, compared byte for byte with every request pyrofork
//! makes and with what it gives or raises. The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::LoginUrlInfo;
use pyrorust::ClientError;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{functions, Identifiable};
use serde_json::{json, Value};

use common::{raw_user, responder, started, WorkDir};

const BOT: i64 = 7;
const LINK: &str = "https://example.org/start";

const REQUESTS: [u32; 3] = [
    functions::messages::GetMessages::CONSTRUCTOR_ID,
    functions::messages::RequestUrlAuth::CONSTRUCTOR_ID,
    functions::messages::AcceptUrlAuth::CONSTRUCTOR_ID,
];

fn error(e: ClientError) -> Value {
    match e {
        ClientError::InvalidArgument(_) | ClientError::UnexpectedAnswer(_) => {
            json!({"error": "ValueError"})
        }
        e => match e.rpc() {
            Some(r) => json!({"error": r.id}),
            None => panic!("unexpected error {e:?}"),
        },
    }
}

fn info(r: Result<LoginUrlInfo, ClientError>) -> Value {
    match r {
        Ok(LoginUrlInfo::Open {
            url,
            skip_confirmation,
        }) => json!({"open": [url, skip_confirmation]}),
        Ok(LoginUrlInfo::RequestConfirmation {
            url,
            domain,
            bot,
            request_write_access,
            request_phone_number_access,
        }) => json!({"confirm": [
            url,
            domain,
            bot.map(|b| json!([b.id, b.username])),
            request_write_access,
            request_phone_number_access,
        ]}),
        Err(e) => error(e),
        _ => unreachable!("a variant this test doesn't know"),
    }
}

fn url(r: Result<Option<String>, ClientError>) -> Value {
    match r {
        Ok(url) => json!({"url": url}),
        Err(e) => error(e),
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
            Some(answer) => match answer.strip_prefix("error:") {
                Some(error) => {
                    let (code, id) = error.split_once(':').unwrap();
                    Reply::Error(code.parse().unwrap(), id.to_string())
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
    let dir = WorkDir::new("login-url-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(BOT, "Bot", Some("a_bot"), true)], &[])
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_login_url.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 29);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let got = match name {
            "info other button" => info(client.get_login_url_info(BOT, 20, 6).await),
            "info no button" => info(client.get_login_url_info(BOT, 20, 9).await),
            n if n.starts_with("info ") => info(client.get_login_url_info(BOT, 20, 5).await),
            "url accepted" => url(client.get_login_url(BOT, 20, 5, true, false).await),
            "url logged in" => url(client.get_login_url(BOT, 20, 5, true, true).await),
            "url default" => url(client.get_login_url(BOT, 20, 5, false, true).await),
            "url request" => url(client.get_login_url(BOT, 20, 5, false, false).await),
            "url no button" => url(client.get_login_url(BOT, 20, 9, false, false).await),
            n if n.starts_with("external info ") => info(client.get_external_link_info(LINK).await),
            "external url default" => url(client.get_external_link(LINK, false, false).await),
            "external url accepted" => url(client.get_external_link(LINK, true, false).await),
            "external url request" => url(client.get_external_link(LINK, true, true).await),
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
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_str().unwrap().to_string())
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}
