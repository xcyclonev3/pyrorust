//! The OAuth methods, compared byte for byte with every request pyrofork
//! makes and field by field with what it gives, or its error
//! (tests/vectors/gen_oauth_vectors.py): get_oauth_link_info with pyrofork's
//! link normalization, accept_oauth_request, decline_oauth_request and
//! check_oauth_request_match_code. The fake server gives pyrofork's answers,
//! in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;
mod story_json;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::OauthLinkInfo;
use pyrorust::{rpc_error, ClientError};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{functions, Identifiable};
use serde_json::{json, Value};

use common::{responder, WorkDir};
use story_json::{client, user};

const REQUESTS: [u32; 4] = [
    functions::messages::RequestUrlAuth::CONSTRUCTOR_ID,
    functions::messages::AcceptUrlAuth::CONSTRUCTOR_ID,
    functions::messages::DeclineUrlAuth::CONSTRUCTOR_ID,
    functions::messages::CheckUrlAuthMatchCode::CONSTRUCTOR_ID,
];

fn info(i: &OauthLinkInfo) -> Value {
    json!({
        "url": i.url,
        "domain": i.domain,
        "bot": user(i.bot.as_ref()),
        "user_id": i.user_id,
        "is_from_app": i.is_from_app,
        "verified_app_name": i.verified_app_name,
        "request_write_access": i.request_write_access,
        "request_phone_number_access": i.request_phone_number_access,
        "browser": i.browser,
        "platform": i.platform,
        "ip_address": i.ip_address,
        "location": i.location,
        "match_code_first": i.match_code_first,
        "match_codes": i.match_codes,
    })
}

/// pyrofork's result, its ValueError or its RPC error.
fn result<T>(r: Result<T, ClientError>, ok: impl FnOnce(T) -> Value) -> Value {
    match r {
        Ok(v) => ok(v),
        Err(ClientError::InvalidArgument(e) | ClientError::UnexpectedAnswer(e)) => {
            json!(format!("ValueError: {e}"))
        }
        Err(e) => match rpc_error(&e) {
            Some(r) => json!(format!("error:{}:{}", r.code, r.id)),
            None => panic!("{e:?}"),
        },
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
    let dir = WorkDir::new("oauth-golden");
    let client = client(&server, &dir).await;
    let vectors: Value = serde_json::from_str(include_str!("vectors/pyrofork_oauth.json")).unwrap();
    let links = vectors["links"].as_array().unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 28);
    for case in cases {
        let name = case["case"].as_str().unwrap();
        *queue.lock().unwrap() = case["answers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap().to_string())
            .collect();
        let before = server.requests().len();
        let c = &client;
        let t = "tg://oauth?token=t";
        let got = match name {
            _ if name.starts_with("link ") => {
                let i: usize = name[5..].parse().unwrap();
                let link = links[i].as_str().unwrap();
                result(c.get_oauth_link_info(link, None).await, |i| info(&i))
            }
            "info" => result(
                c.get_oauth_link_info(t, Some("https://app.org")).await,
                |i| info(&i),
            ),
            "info plain" => result(c.get_oauth_link_info(t, Some("")).await, |i| info(&i)),
            "info accepted" | "info default" => {
                result(c.get_oauth_link_info(t, None).await, |i| info(&i))
            }
            "accept" => result(
                c.accept_oauth_request(t, Some("12"), true, true).await,
                |u| json!(u),
            ),
            "accept toast" => result(c.accept_oauth_request(t, None, false, false).await, |u| {
                json!(u)
            }),
            "accept default" => result(
                c.accept_oauth_request("u", Some(""), false, false).await,
                |u| json!(u),
            ),
            "accept request" => {
                result(c.accept_oauth_request("u", None, false, false).await, |u| {
                    json!(u)
                })
            }
            "decline" => json!(c.decline_oauth_request(t).await.unwrap()),
            "match code" => json!(c.check_oauth_request_match_code(t, "34").await.unwrap()),
            "wrong match code" => json!(c.check_oauth_request_match_code("u", "").await.unwrap()),
            other => panic!("unknown case {other}"),
        };
        let sent: Vec<String> = server.requests()[before..]
            .iter()
            .filter(|r| REQUESTS.contains(&r.constructor_id()))
            .map(|r| hex::encode(&r.body))
            .collect();
        assert_eq!(json!(sent), case["requests"], "{name}: requests");
        assert_eq!(got, case["result"], "{name}: result");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}

/// An empty list of match codes is none, as pyrofork's `match_codes or
/// None` (pyrofork never writes one: no golden case).
#[test]
fn empty_match_codes_are_none() {
    let request = pyrorust_tl::types::UrlAuthResultRequest {
        request_write_access: false,
        request_phone_number: false,
        match_codes_first: false,
        is_app: false,
        request_wallet: false,
        bot: pyrorust_tl::types::UserEmpty { id: 5 }.into(),
        domain: "d".into(),
        browser: None,
        platform: None,
        ip: None,
        region: None,
        match_codes: Some(vec![]),
        user_id_hint: None,
        verified_app_name: None,
        tc_session_id: None,
        tc_client_id: None,
    };
    assert_eq!(OauthLinkInfo::from_raw(&request, "u").match_codes, None);
}
