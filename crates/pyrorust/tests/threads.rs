//! get_discussion_message, get_discussion_replies(_count),
//! get_message_read_participants, get_users, retract_vote and start_bot,
//! compared byte for byte with every request pyrofork makes and with what it
//! gives or raises (tests/vectors/gen_thread_vectors.py). The fake server
//! gives pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use pyrorust::types::{Message, ReadParticipant, User};
use pyrorust::ClientError;
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{golden, input_channel, raw_user, responder, started, WorkDir};

const SUPERGROUP: i64 = -1_000_000_000_400;
const REQUESTS: [u32; 9] = [
    functions::messages::GetDiscussionMessage::CONSTRUCTOR_ID,
    functions::messages::GetReplies::CONSTRUCTOR_ID,
    functions::messages::GetMessageReadParticipants::CONSTRUCTOR_ID,
    functions::users::GetUsers::CONSTRUCTOR_ID,
    functions::messages::SendVote::CONSTRUCTOR_ID,
    functions::messages::SendMessage::CONSTRUCTOR_ID,
    functions::messages::StartBot::CONSTRUCTOR_ID,
    functions::channels::GetMessages::CONSTRUCTOR_ID,
    functions::messages::GetMessages::CONSTRUCTOR_ID,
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

/// The generator's random ids of 0; pyrofork's inputPeerUser in the
/// InputUsers of users.getUsers and of the bot of messages.startBot (D47);
/// its inputPeerChannel in channels.getMessages (D57).
fn normalise(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    let mut out = body.to_vec();
    if id == functions::messages::SendMessage::CONSTRUCTOR_ID {
        let mut q = functions::messages::SendMessage::from_bytes(body).unwrap();
        q.random_id = 0;
        return q.to_bytes();
    }
    if id == functions::messages::StartBot::CONSTRUCTOR_ID {
        // bot (inputUser, 20 bytes), peer (inputPeerUser, 20 bytes), random_id.
        if out[4..8] == INPUT_PEER_USER {
            out[4..8].copy_from_slice(&INPUT_USER);
        }
        out[44..52].fill(0);
    }
    if id == functions::users::GetUsers::CONSTRUCTOR_ID {
        for i in 0..body.len().saturating_sub(3) {
            if body[i..i + 4] == INPUT_PEER_USER {
                out[i..i + 4].copy_from_slice(&INPUT_USER);
            }
        }
    }
    input_channel(&out)
}

fn describe(m: &Message) -> Value {
    json!([
        m.id,
        m.chat.as_ref().map(|c| c.id),
        m.text,
        m.reply_to_message_id,
        m.reply_to_message.as_ref().map(|r| json!([r.id, r.text])),
    ])
}

fn user(u: &Option<User>) -> Value {
    json!(u.as_ref().map(|u| json!([u.id, u.first_name])))
}

fn error(e: ClientError) -> Value {
    match e {
        ClientError::InvalidArgument(_) => json!({"error": "ValueError"}),
        ClientError::UnexpectedAnswer(_) => json!({"error": "IndexError"}),
        e => panic!("unexpected error {e:?}"),
    }
}

fn message(r: Result<Option<Message>, ClientError>) -> Value {
    match r {
        Ok(m) => json!({"message": m.as_ref().map(describe)}),
        Err(e) => error(e),
    }
}

fn messages(r: Result<Vec<Message>, ClientError>) -> Value {
    match r {
        Ok(m) => json!({"messages": m.iter().map(describe).collect::<Vec<_>>()}),
        Err(e) => error(e),
    }
}

fn read(r: Result<Vec<ReadParticipant>, ClientError>) -> Value {
    match r {
        // pyrofork's generator gives an empty list.
        Ok(p) if p.is_empty() => json!({"messages": []}),
        Ok(p) => {
            json!({"read": p.iter().map(|p| json!([user(&p.user), p.date])).collect::<Vec<_>>()})
        }
        Err(e) => error(e),
    }
}

#[tokio::test]
async fn requests_match_pyrofork() {
    let queue: Arc<Mutex<VecDeque<String>>> = Arc::default();
    let armed = Arc::new(AtomicBool::new(false));
    let (answers, serving) = (queue.clone(), armed.clone());
    let serve = responder(move |r: &ReceivedRequest| {
        let id = r.constructor_id();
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
    let dir = WorkDir::new("threads-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[
                raw_user(7, "Helper", Some("helper_bot"), true),
                raw_user(8, "Bob", None, false),
                raw_user(9, "Carol", None, false),
            ],
            &[channel(400, 4)],
        )
        .unwrap();
    armed.store(true, Ordering::SeqCst);
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_threads.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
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
            "discussion message" => message(
                client
                    .get_discussion_message(SUPERGROUP, 30)
                    .await
                    .map(Some),
            ),
            "discussion message reply" => message(
                client
                    .get_discussion_message(SUPERGROUP, 31)
                    .await
                    .map(Some),
            ),
            "discussion message empty" => message(
                client
                    .get_discussion_message(SUPERGROUP, 32)
                    .await
                    .map(Some),
            ),
            "replies" => messages(client.get_discussion_replies(SUPERGROUP, 30, 0).await),
            "replies limit" => messages(client.get_discussion_replies(SUPERGROUP, 30, 2).await),
            "replies big limit" => {
                messages(client.get_discussion_replies(SUPERGROUP, 30, 150).await)
            }
            "replies count" => json!({
                "value": client.get_discussion_replies_count(SUPERGROUP, 30).await.unwrap()
            }),
            "read participants" => read(client.get_message_read_participants(8, 40).await),
            "read participant empty user" => {
                read(client.get_message_read_participants(SUPERGROUP, 41).await)
            }
            "no read participants" => read(client.get_message_read_participants(8, 42).await),
            "users" | "user" => {
                let ids: &[i64] = if name == "users" { &[8, 9] } else { &[8] };
                let users = client.get_users(ids.iter().copied()).await.unwrap();
                json!({"users": users.iter().map(user).collect::<Vec<_>>()})
            }
            "retract vote" => {
                let p = client.retract_vote(8, 40).await.unwrap();
                json!({"poll": [
                    p.id,
                    p.total_voter_count,
                    p.options.iter().map(|o| o.voter_count).collect::<Vec<_>>(),
                ]})
            }
            "start bot" => message(client.start_bot(7, "").await),
            "start bot with param" => message(client.start_bot(7, "ref1").await),
            "start bot no message" => message(client.start_bot(7, "ref2").await),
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
