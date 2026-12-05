//! add_contact, delete_contacts, get_contacts, get_contacts_count and
//! import_contacts, compared byte for byte with every request pyrofork makes
//! and with what it gives (tests/vectors/gen_contact_vectors.py). The fake
//! server gives pyrofork's answers, in order.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use pyrorust::types::{InputPhoneContact, User};
use pyrorust::{AddContactOptions, ClientError};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::testing::{FakeServer, ReceivedRequest, Reply};
use pyrorust_tl::{enums, functions, Deserializable, Identifiable, Serializable};
use serde_json::{json, Value};

use common::{raw_user, responder, started, WorkDir};

const REQUESTS: [u32; 4] = [
    functions::contacts::AddContact::CONSTRUCTOR_ID,
    functions::contacts::DeleteContacts::CONSTRUCTOR_ID,
    functions::contacts::GetContacts::CONSTRUCTOR_ID,
    functions::contacts::ImportContacts::CONSTRUCTOR_ID,
];

/// pyrofork's inputPeerUser in the InputUser of contacts.addContact and
/// contacts.deleteContacts (D47); the random client ids of
/// contacts.importContacts of 0.
fn normalise(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    let id = u32::from_le_bytes(body[..4].try_into().unwrap());
    let mut out = body.to_vec();
    let mut user_at = |at: usize| {
        if out[at..at + 4] == INPUT_PEER_USER {
            out[at..at + 4].copy_from_slice(&INPUT_USER);
        }
    };
    if id == functions::contacts::AddContact::CONSTRUCTOR_ID {
        // After the flags.
        user_at(8);
    } else if id == functions::contacts::DeleteContacts::CONSTRUCTOR_ID {
        // Vector elements of 20 bytes after the vector's id and count.
        let count = u32::from_le_bytes(body[8..12].try_into().unwrap()) as usize;
        for i in 0..count {
            user_at(12 + 20 * i);
        }
    } else if id == functions::contacts::ImportContacts::CONSTRUCTOR_ID {
        let mut q = functions::contacts::ImportContacts::from_bytes(body).unwrap();
        for enums::InputContact::InputPhoneContact(c) in &mut q.contacts {
            c.client_id = 0;
        }
        return q.to_bytes();
    }
    out
}

fn users(r: Result<Vec<User>, ClientError>) -> Value {
    json!({"users": r.unwrap().iter().map(|u| json!([
        u.id,
        u.first_name,
        u.last_name,
        u.phone_number,
        u.is_contact,
    ])).collect::<Vec<_>>()})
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
    let dir = WorkDir::new("contacts-golden");
    let client = started(&server, &dir).await;
    client
        .fetch_peers(
            &[
                raw_user(8, "Bob", None, false),
                raw_user(9, "Cid", None, false),
            ],
            &[],
        )
        .unwrap();
    let vectors: Value =
        serde_json::from_str(include_str!("vectors/pyrofork_contacts.json")).unwrap();
    let cases = vectors["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 8);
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
            "add" => users(
                client
                    .add_contact(9, "Cid", AddContactOptions::default())
                    .await
                    .map(|u| vec![u]),
            ),
            "add every option" => users(
                client
                    .add_contact(
                        9,
                        "Cid",
                        AddContactOptions {
                            last_name: "C".into(),
                            phone_number: "155".into(),
                            share_phone_number: true,
                        },
                    )
                    .await
                    .map(|u| vec![u]),
            ),
            "delete" => users(client.delete_contacts([8, 9]).await),
            "delete one" | "delete nothing" => users(client.delete_contacts([8]).await),
            "contacts" => users(client.get_contacts().await),
            "count" => json!({"count": client.get_contacts_count().await.unwrap()}),
            "import" => {
                let enums::contacts::ImportedContacts::ImportedContacts(r) = client
                    .import_contacts(&[
                        InputPhoneContact {
                            last_name: "C".into(),
                            ..InputPhoneContact::new("+155", "Cid")
                        },
                        InputPhoneContact::new("++166+", "Dan"),
                    ])
                    .await
                    .unwrap();
                json!({"imported": r.imported.iter().map(|i| {
                    let enums::ImportedContact::ImportedContact(i) = i;
                    i.user_id
                }).collect::<Vec<_>>()})
            }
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
