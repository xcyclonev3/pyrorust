//! send_todo, add_task_to_todo, set_todo_tasks_completion and
//! edit_message_checklist, with TodoList, TodoTask and the to-do service
//! messages, compared byte for byte with every request pyrofork makes and
//! with what it gives or raises (tests/vectors/gen_todo_vectors.py). The
//! fake server gives pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use pyrorust::parser::ParseMode;
use pyrorust::types::{
    ChecklistTask, InlineKeyboardButton, InlineKeyboardMarkup, InputTodoTask, Message,
    MessageEntity, MessageEntityType, ReplyMarkup, TodoTask,
};
use pyrorust::{ClientError, CopyOptions, EditChecklistOptions, SendTodoOptions};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, input_channel, input_users, raw_user, responder, started, updates, WorkDir};

const SUPERGROUP: i64 = -1_000_000_000_400;
const WRAP: u32 =
    functions::InvokeWithBusinessConnection::<functions::help::GetConfig>::CONSTRUCTOR_ID;
const READ: u32 = functions::account::GetBotBusinessConnection::CONSTRUCTOR_ID;
const REQUESTS: [u32; 8] = [
    functions::users::GetUsers::CONSTRUCTOR_ID,
    functions::messages::SendMedia::CONSTRUCTOR_ID,
    functions::messages::AppendTodoList::CONSTRUCTOR_ID,
    functions::messages::ToggleTodoCompleted::CONSTRUCTOR_ID,
    functions::messages::EditMessage::CONSTRUCTOR_ID,
    functions::messages::GetMessages::CONSTRUCTOR_ID,
    functions::channels::GetMessages::CONSTRUCTOR_ID,
    WRAP,
];

fn channel(id: i64, access_hash: i64) -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = id;
    c.access_hash = Some(access_hash);
    c.megagroup = true;
    c.title = "Super".into();
    enums::Chat::Channel(c)
}

/// The generator's random ids of 0 (in messages.sendMedia, wrapped or not);
/// pyrofork's inputPeerChannel in channels.getMessages (D57) and its
/// inputPeerUser in text mentions (D47).
fn normalise(body: &[u8]) -> Vec<u8> {
    let body = &input_users(body);
    let send = functions::messages::SendMedia::CONSTRUCTOR_ID.to_le_bytes();
    if let Some(at) = body.windows(4).position(|w| w == send) {
        let mut q = functions::messages::SendMedia::from_bytes(&body[at..]).unwrap();
        q.random_id = 0;
        let mut out = body[..at].to_vec();
        out.extend(q.to_bytes());
        return out;
    }
    input_channel(body)
}

/// pyrofork's enum names (`TODO_TASKS_ADDED`) of pyrorust's (`TodoTasksAdded`).
fn upper_snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

fn entities(es: &[MessageEntity]) -> Value {
    json!(es
        .iter()
        .map(|e| json!([upper_snake(&format!("{:?}", e.kind)), e.offset, e.length]))
        .collect::<Vec<_>>())
}

fn task(t: &TodoTask) -> Value {
    json!([
        t.id,
        t.title,
        entities(&t.entities),
        t.is_completed,
        t.completed_by.as_ref().map(|u| u.id),
        t.complete_date,
    ])
}

fn tasks(ts: &[TodoTask]) -> Value {
    json!(ts.iter().map(task).collect::<Vec<_>>())
}

fn describe(m: &Message) -> Value {
    json!([
        m.id,
        m.chat.as_ref().map(|c| c.id),
        m.service.map(|s| upper_snake(&format!("{s:?}"))),
        m.todo.as_ref().map(|t| json!([
            t.title,
            entities(&t.entities),
            tasks(&t.tasks),
            t.can_append,
            t.can_complete,
        ])),
        m.todo_tasks_added.as_ref().map(|t| tasks(&t.tasks)),
        m.todo_tasks_completed.as_ref().map(|t| t.ids.clone()),
        m.todo_tasks_incompleted.as_ref().map(|t| t.ids.clone()),
        m.reply_to_message_id,
        m.reply_to_message.as_ref().map(|r| r.id),
        m.scheduled,
        m.business_connection_id,
    ])
}

fn message(r: Result<Option<Message>, ClientError>) -> Value {
    match r {
        Ok(m) => json!({"message": m.as_ref().map(describe)}),
        Err(ClientError::InvalidArgument(_)) => json!({"error": "ValueError"}),
        Err(e) => panic!("unexpected error {e:?}"),
    }
}

fn input(title: &str) -> InputTodoTask {
    InputTodoTask::new(title)
}

fn with_id(title: &str, id: i32) -> InputTodoTask {
    InputTodoTask {
        id: Some(id),
        ..InputTodoTask::new(title)
    }
}

fn keyboard() -> InlineKeyboardMarkup {
    InlineKeyboardMarkup {
        inline_keyboard: vec![vec![InlineKeyboardButton::callback("Go", "go")]],
        ..InlineKeyboardMarkup::default()
    }
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let armed = Arc::new(AtomicBool::new(false));
    let (answers, serving) = (queue.clone(), armed.clone());
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
        if id == READ {
            // The business connection's data center (D60's routing, which
            // pyrofork doesn't do): the client's own.
            let connection = types::BotBusinessConnection {
                disabled: false,
                connection_id: "bc1".into(),
                user_id: 4242,
                dc_id: 2,
                date: common::DATE,
                rights: None,
            };
            let update: enums::Update = types::UpdateBotBusinessConnect {
                connection: connection.into(),
                qts: 1,
            }
            .into();
            let owner = raw_user(4242, "Owner", None, false);
            return Some(vec![Reply::Result(
                updates(vec![update], vec![owner]).to_bytes(),
            )]);
        }
        if !REQUESTS.contains(&id) || !serving.load(Ordering::SeqCst) {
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
    let dir = WorkDir::new("todo-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(&[raw_user(8, "Bob", None, false)], &[channel(400, 4)])
        .unwrap();
    armed.store(true, Ordering::SeqCst);
    let vectors: Value = serde_json::from_str(include_str!("vectors/pyrofork_todo.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 17);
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
            "send" => message(
                client
                    .send_todo(
                        8,
                        "Shopping **list**",
                        &[input("**Milk**"), with_id("Eggs", 5), input("Bread")],
                        SendTodoOptions {
                            can_append: true,
                            ..SendTodoOptions::default()
                        },
                    )
                    .await
                    .map(Some),
            ),
            "send every option" => message(
                client
                    .send_todo(
                        SUPERGROUP,
                        "Plan",
                        &[
                            InputTodoTask {
                                entities: Some(vec![]),
                                ..input("<b>a</b>")
                            },
                            InputTodoTask {
                                entities: Some(vec![MessageEntity::new(
                                    MessageEntityType::Italic,
                                    0,
                                    1,
                                )]),
                                ..input("b")
                            },
                            with_id("c", -3),
                            input("**d**"),
                        ],
                        SendTodoOptions {
                            entities: Some(vec![MessageEntity::new(MessageEntityType::Bold, 0, 4)]),
                            can_complete: true,
                            parse_mode: Some(ParseMode::Html),
                            disable_notification: true,
                            message_thread_id: Some(3),
                            reply_to_message_id: Some(4),
                            quote_text: Some("<i>q</i>".into()),
                            protect_content: true,
                            allow_paid_broadcast: true,
                            message_effect_id: Some(77),
                            reply_markup: Some(ReplyMarkup::InlineKeyboard(keyboard())),
                            quote_parse_mode: Some(ParseMode::Markdown),
                            ..SendTodoOptions::default()
                        },
                    )
                    .await
                    .map(Some),
            ),
            "send negative and zero ids" => message(
                client
                    .send_todo(
                        8,
                        "Ids",
                        &[with_id("p", -2), with_id("q", 0), input("r")],
                        SendTodoOptions {
                            parse_mode: Some(ParseMode::Html),
                            reply_to_message_id: Some(4),
                            quote_text: Some("**q**".into()),
                            ..SendTodoOptions::default()
                        },
                    )
                    .await
                    .map(Some),
            ),
            "send several ids" => message(
                client
                    .send_todo(
                        8,
                        "Ids",
                        &[with_id("p", 3), input("q"), with_id("r", 7)],
                        SendTodoOptions::default(),
                    )
                    .await
                    .map(Some),
            ),
            "send scheduled" => message(
                client
                    .send_todo(
                        8,
                        "Later",
                        &[input("x")],
                        SendTodoOptions {
                            schedule_date: Some(1_800_000_000),
                            ..SendTodoOptions::default()
                        },
                    )
                    .await
                    .map(Some),
            ),
            "send business" => message(
                client
                    .send_todo(
                        8,
                        "Biz",
                        &[input("x")],
                        SendTodoOptions {
                            business_connection_id: Some("bc1".into()),
                            ..SendTodoOptions::default()
                        },
                    )
                    .await
                    .map(Some),
            ),
            "add tasks" => message(
                client
                    .add_task_to_todo(8, 40, &[input("**Bread**"), with_id("Jam", 9)], None)
                    .await,
            ),
            "add tasks plain message" => {
                message(client.add_task_to_todo(8, 39, &[input("x")], None).await)
            }
            "add tasks empty message" => {
                message(client.add_task_to_todo(8, 38, &[input("x")], None).await)
            }
            "add tasks no message" => message(
                client
                    .add_task_to_todo(SUPERGROUP, 45, &[input("x")], None)
                    .await,
            ),
            "complete" => message(client.set_todo_tasks_completion(8, 40, &[1, 2], &[3]).await),
            "incomplete" => message(client.set_todo_tasks_completion(8, 40, &[], &[2]).await),
            "complete nothing" => message(client.set_todo_tasks_completion(8, 40, &[], &[]).await),
            "edit checklist" => message(
                client
                    .edit_message_checklist(
                        8,
                        40,
                        "New **title**",
                        vec![
                            ChecklistTask::Kept(TodoTask {
                                id: 2,
                                title: "**kept**".into(),
                                is_completed: true,
                                ..TodoTask::default()
                            }),
                            input("**new**").into(),
                            with_id("x", 9).into(),
                        ],
                        EditChecklistOptions {
                            can_append: true,
                            reply_markup: Some(keyboard()),
                            ..EditChecklistOptions::default()
                        },
                    )
                    .await,
            ),
            "edit checklist business" => message(
                client
                    .edit_message_checklist(
                        8,
                        40,
                        "T",
                        vec![with_id("a", 0).into(), input("b").into()],
                        EditChecklistOptions {
                            business_connection_id: Some("bc1".into()),
                            ..EditChecklistOptions::default()
                        },
                    )
                    .await,
            ),
            "copy" => message(
                client
                    .copy_message(SUPERGROUP, 8, 50, CopyOptions::default())
                    .await
                    .map(Some),
            ),
            "edit checklist no message" => message(
                client
                    .edit_message_checklist(8, 40, "T", vec![], EditChecklistOptions::default())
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
            .map(|r| hex::encode(normalise(&r.body)))
            .collect();
        let expected: Vec<String> = case["requests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| hex::encode(normalise(&hex::decode(r.as_str().unwrap()).unwrap())))
            .collect();
        assert_eq!(requests, expected, "{name}");
        assert!(queue.lock().unwrap().is_empty(), "{name}: answers left");
    }
}
