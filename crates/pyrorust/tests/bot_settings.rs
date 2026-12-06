//! get_bot_info, set_bot_info, get_bot_default_privileges,
//! set_bot_default_privileges, get_chat_menu_button and
//! set_chat_menu_button, compared byte for byte with every request pyrofork
//! makes and with what it gives. The fake server gives
//! pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::methods::bots::SetBotInfoOptions;
use pyrorust::types::{ChatPrivileges, MenuButton, WebAppInfo};
use pyrorust::{ClientError, PeerRef};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{functions, Identifiable};
use serde_json::{json, Value};

use common::{raw_user, responder, started, WorkDir};

const REQUESTS: [u32; 7] = [
    functions::bots::GetBotInfo::CONSTRUCTOR_ID,
    functions::bots::SetBotInfo::CONSTRUCTOR_ID,
    functions::users::GetFullUser::CONSTRUCTOR_ID,
    functions::bots::SetBotGroupDefaultAdminRights::CONSTRUCTOR_ID,
    functions::bots::SetBotBroadcastDefaultAdminRights::CONSTRUCTOR_ID,
    functions::bots::GetBotMenuButton::CONSTRUCTOR_ID,
    functions::bots::SetBotMenuButton::CONSTRUCTOR_ID,
];

/// pyrofork puts `resolve_peer`'s inputPeerUser and inputPeerSelf where the
/// schema wants an InputUser; pyrorust sends the inputUser. Same
/// fields, other constructor ids.
fn schema_user(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    const INPUT_PEER_SELF: [u8; 4] = 0x7da0_7ec9_u32.to_le_bytes();
    const INPUT_USER_SELF: [u8; 4] = 0xf7c1_b13f_u32.to_le_bytes();
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    // The user follows the constructor, or the flags.
    let at = if id == functions::bots::GetBotInfo::CONSTRUCTOR_ID
        || id == functions::bots::SetBotInfo::CONSTRUCTOR_ID
    {
        8
    } else if id == functions::bots::GetBotMenuButton::CONSTRUCTOR_ID
        || id == functions::bots::SetBotMenuButton::CONSTRUCTOR_ID
    {
        4
    } else {
        return body.to_vec();
    };
    let mut out = body.to_vec();
    match body.get(at..at + 4) {
        Some(c) if c == INPUT_PEER_USER => out[at..at + 4].copy_from_slice(&INPUT_USER),
        Some(c) if c == INPUT_PEER_SELF => out[at..at + 4].copy_from_slice(&INPUT_USER_SELF),
        _ => {}
    }
    out
}

fn privileges(p: &ChatPrivileges) -> Value {
    json!({
        "can_manage_chat": p.can_manage_chat, "can_delete_messages": p.can_delete_messages,
        "can_manage_video_chats": p.can_manage_video_chats,
        "can_restrict_members": p.can_restrict_members,
        "can_promote_members": p.can_promote_members, "can_change_info": p.can_change_info,
        "can_post_messages": p.can_post_messages, "can_edit_messages": p.can_edit_messages,
        "can_invite_users": p.can_invite_users, "can_pin_messages": p.can_pin_messages,
        "can_manage_topics": p.can_manage_topics, "can_post_stories": p.can_post_stories,
        "can_edit_stories": p.can_edit_stories, "can_delete_stories": p.can_delete_stories,
        "is_anonymous": p.is_anonymous,
        "can_manage_direct_messages": p.can_manage_direct_messages,
        "can_manage_tags": p.can_manage_tags,
        "can_send_welcome_messages": p.can_send_welcome_messages,
        "can_edit_chat_list": p.can_edit_chat_list,
    })
}

fn menu_button(b: Option<MenuButton>) -> Value {
    match b {
        None => json!({"none": true}),
        Some(MenuButton::Commands) => json!({"menu_button": ["commands"]}),
        Some(MenuButton::Default) => json!({"menu_button": ["default"]}),
        Some(MenuButton::WebApp { text, web_app }) => {
            json!({"menu_button": ["web_app", text, web_app.url]})
        }
        _ => unreachable!("a variant this test doesn't know"),
    }
}

fn value(r: Result<bool, ClientError>) -> Value {
    json!({"value": r.unwrap()})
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
    let dir = WorkDir::new("bot-settings-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[raw_user(7, "A", None, true), raw_user(9, "B", None, false)],
            &[],
        )
        .unwrap();
    let every = ChatPrivileges {
        can_manage_chat: true,
        can_delete_messages: true,
        can_manage_video_chats: true,
        can_restrict_members: true,
        can_promote_members: true,
        can_change_info: true,
        can_post_messages: true,
        can_edit_messages: true,
        can_invite_users: true,
        can_pin_messages: true,
        can_manage_topics: true,
        can_post_stories: true,
        can_edit_stories: true,
        can_delete_stories: true,
        is_anonymous: true,
        can_manage_direct_messages: true,
        can_manage_tags: true,
        can_send_welcome_messages: true,
        can_edit_chat_list: true,
    };
    let some = ChatPrivileges {
        can_manage_chat: false,
        can_delete_messages: true,
        can_invite_users: true,
        can_manage_tags: true,
        can_edit_chat_list: true,
        ..ChatPrivileges::default()
    };
    let web_app = MenuButton::WebApp {
        text: "Open".into(),
        web_app: WebAppInfo {
            url: "https://app.org/x".into(),
        },
    };
    let user = |id: i64| Some(PeerRef::from(id));
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_bot_settings.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 23);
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
            "info" | "info of a bot" => {
                let bot = if name == "info" { None } else { user(7) };
                let lang = if name == "info" { "en" } else { "" };
                let i = client.get_bot_info(lang, bot).await.unwrap();
                json!({"info": [i.name, i.about, i.description, i.privacy_policy_url]})
            }
            "set name" => value(
                client
                    .set_bot_info(
                        "en",
                        SetBotInfoOptions {
                            name: Some("Bot".into()),
                            ..SetBotInfoOptions::default()
                        },
                    )
                    .await,
            ),
            "set every field" => value(
                client
                    .set_bot_info(
                        "",
                        SetBotInfoOptions {
                            bot: user(7),
                            name: Some("N".into()),
                            about: Some("A".into()),
                            description: Some("D".into()),
                        },
                    )
                    .await,
            ),
            "set empty about" => value(
                client
                    .set_bot_info(
                        "de",
                        SetBotInfoOptions {
                            about: Some(String::new()),
                            ..SetBotInfoOptions::default()
                        },
                    )
                    .await,
            ),
            "group privileges"
            | "channel privileges"
            | "no channel privileges"
            | "no group privileges" => {
                match client
                    .get_bot_default_privileges(name.contains("channel"))
                    .await
                    .unwrap()
                {
                    Some(p) => json!({"privileges": privileges(&p)}),
                    None => json!({"none": true}),
                }
            }
            "set every privilege" => {
                value(client.set_bot_default_privileges(Some(&every), false).await)
            }
            "set some channel privileges" => {
                value(client.set_bot_default_privileges(Some(&some), true).await)
            }
            "set no privileges" => value(client.set_bot_default_privileges(None, false).await),
            "set no channel privileges" => {
                value(client.set_bot_default_privileges(None, true).await)
            }
            "menu button web app" => {
                menu_button(client.get_chat_menu_button(user(7)).await.unwrap())
            }
            "menu button commands" => {
                menu_button(client.get_chat_menu_button(user(9)).await.unwrap())
            }
            "default menu button" | "default menu button web app" | "no default menu button" => {
                menu_button(client.get_chat_menu_button(None).await.unwrap())
            }
            "set default menu button" => value(client.set_chat_menu_button(None, None).await),
            "set web app" => value(client.set_chat_menu_button(user(7), Some(&web_app)).await),
            "set commands" => value(
                client
                    .set_chat_menu_button(user(9), Some(&MenuButton::Commands))
                    .await,
            ),
            "set default web app" => value(client.set_chat_menu_button(None, Some(&web_app)).await),
            "set default" => value(
                client
                    .set_chat_menu_button(user(7), Some(&MenuButton::Default))
                    .await,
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
            .map(|r| hex::encode(&r.body))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(schema_user(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}
