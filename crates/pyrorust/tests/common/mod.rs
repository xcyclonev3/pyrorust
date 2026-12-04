//! Helpers shared by the client's integration tests.

#![allow(dead_code, clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use pyrorust::{Client, ClientConfig};
use pyrorust_crypto::RsaPublicKey;
use pyrorust_session::testing::{test_auth_key, FakeServer, ReceivedRequest, Reply, Responder};
use pyrorust_storage::{SqliteStorage, Storage};
use pyrorust_tl::{enums, functions, types, Deserializable, Identifiable, Serializable};

/// A unix time used by the tests' messages and updates.
pub const DATE: i32 = 1_700_000_000;

/// A combinator serialised by pyrofork (crates/pyrorust-tl/tests/vectors).
pub fn golden(name: &str) -> Vec<u8> {
    let gz = include_bytes!("../../../pyrorust-tl/tests/vectors/pyrofork_combinators.txt.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(&gz[..])
        .read_to_string(&mut text)
        .unwrap();
    let prefix = format!("{name} ");
    let line = text.lines().find(|l| l.starts_with(&prefix)).unwrap();
    hex::decode(&line[prefix.len()..]).unwrap()
}

/// A user with an access hash of `id * 7`.
pub fn raw_user(id: i64, first_name: &str, username: Option<&str>, bot: bool) -> enums::User {
    let enums::User::User(mut u) = enums::User::from_bytes(&golden("types.user unset")).unwrap()
    else {
        panic!("not a user")
    };
    u.id = id;
    u.access_hash = Some(id * 7);
    u.first_name = Some(first_name.into());
    u.username = username.map(Into::into);
    u.bot = bot;
    // `bot` and `bot_info_version` share flags.14: bots always carry both.
    u.bot_info_version = bot.then_some(1);
    enums::User::User(u)
}

/// A private chat peer.
pub fn peer_user(id: i64) -> enums::Peer {
    types::PeerUser { user_id: id }.into()
}

/// A text message in `chat`.
pub fn raw_message(id: i32, chat: enums::Peer, text: &str, out: bool) -> enums::Message {
    let enums::Message::Message(mut m) =
        enums::Message::from_bytes(&golden("types.message unset")).unwrap()
    else {
        panic!("not a message")
    };
    m.id = id;
    m.peer_id = chat;
    m.message = text.into();
    m.out = out;
    m.date = DATE;
    enums::Message::Message(m)
}

/// pyrofork's `types.config` with no optional field (golden vector).
pub const CONFIG: &str = "1e241acc000000000700000007000000b57572990700000015c4b51c010000000da1b718000000000700000001730000070000000173000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000007000000070000000700000001730000070000000700000007000000";
pub const INVOKE_WITH_LAYER: u32 = 0xda9b0d0d;
pub const INVOKE_WITHOUT_UPDATES: u32 = 0xbf9459b7;
pub const BOT_ID: i64 = 5_000_000_001;
pub const USER_ID: i64 = 1_000_001;

pub fn me() -> enums::User {
    let enums::User::User(mut u) = raw_user(BOT_ID, "Test bot", Some("TestBot"), true) else {
        unreachable!()
    };
    u.is_self = true;
    enums::User::User(u)
}

pub fn updates(list: Vec<enums::Update>, users: Vec<enums::User>) -> enums::Updates {
    types::Updates {
        updates: list,
        users,
        chats: vec![],
        date: DATE,
        seq: 0,
    }
    .into()
}

pub fn bold(offset: i32, length: i32) -> enums::MessageEntity {
    types::MessageEntityBold { offset, length }.into()
}

/// Answers initConnection, users.getUsers([inputUserSelf]) and updates.getState; `extra` first.
pub fn responder(
    extra: impl Fn(&ReceivedRequest) -> Option<Vec<Reply>> + Send + Sync + 'static,
) -> Responder {
    Arc::new(move |request: &ReceivedRequest| {
        // Requests of no_updates clients come wrapped in invokeWithoutUpdates.
        let unwrapped;
        let request = if request.constructor_id() == INVOKE_WITHOUT_UPDATES {
            unwrapped = ReceivedRequest {
                body: request.body[4..].to_vec(),
                ..request.clone()
            };
            &unwrapped
        } else {
            request
        };
        if let Some(replies) = extra(request) {
            return replies;
        }
        match request.constructor_id() {
            INVOKE_WITH_LAYER => vec![Reply::Result(hex::decode(CONFIG).unwrap())],
            functions::users::GetUsers::CONSTRUCTOR_ID => {
                vec![Reply::Result(vec![me()].to_bytes())]
            }
            functions::updates::GetState::CONSTRUCTOR_ID => {
                let state: enums::updates::State = types::updates::State {
                    pts: 1,
                    qts: 0,
                    date: DATE,
                    seq: 0,
                    unread_count: 0,
                }
                .into();
                vec![Reply::Result(state.to_bytes())]
            }
            _ => vec![],
        }
    })
}

/// A temporary work directory, removed on drop.
pub struct WorkDir(pub PathBuf);

impl WorkDir {
    pub fn new(test: &str) -> WorkDir {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "pyrorust-client-{test}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        WorkDir(dir)
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A session file with the fake server's auth key (and a logged-in account if `user_id`).
pub fn session_file(dir: &WorkDir, user_id: Option<i64>) {
    let mut s = SqliteStorage::open_file(&dir.0.join("test.session")).unwrap();
    s.set_dc_id(2).unwrap();
    s.set_api_id(Some(12345)).unwrap();
    s.set_test_mode(false).unwrap();
    s.set_auth_key(Some(test_auth_key().to_bytes())).unwrap();
    s.set_user_id(user_id).unwrap();
    s.set_is_bot(user_id.map(|_| true)).unwrap();
    s.save().unwrap();
}

pub fn config(server: &FakeServer, dir: &WorkDir) -> ClientConfig {
    ClientConfig {
        workdir: dir.0.clone(),
        server_address: Some(server.address.clone()),
        ..ClientConfig::new("test", 12345, "0123456789abcdef0123456789abcdef")
    }
}

/// Requests with this constructor id, parsed.
pub fn sent<T: Deserializable + Identifiable>(server: &FakeServer) -> Vec<T> {
    server
        .requests()
        .iter()
        .filter(|r| r.constructor_id() == T::CONSTRUCTOR_ID)
        .map(|r| T::from_bytes(&r.body).unwrap())
        .collect()
}

pub async fn started(server: &FakeServer, dir: &WorkDir) -> Client {
    session_file(dir, Some(BOT_ID));
    let client = Client::new(config(server, dir));
    client.start().await.unwrap();
    client
}

pub fn test_rsa_key() -> (RsaPublicKey, Vec<u8>) {
    let text = include_str!("../../../pyrorust-mtproto/tests/vectors/test_rsa_key.txt");
    let field = |name: &str| {
        let line = text
            .lines()
            .find(|l| l.starts_with(&format!("{name} ")))
            .unwrap();
        hex::decode(&line[name.len() + 1..]).unwrap()
    };
    let mut key = RsaPublicKey {
        fingerprint: 0,
        modulus: field("n").try_into().unwrap(),
        exponent: 65537,
    };
    key.fingerprint = key.computed_fingerprint();
    (key, field("d"))
}

pub async fn next<T>(rx: &mut tokio::sync::mpsc::UnboundedReceiver<T>) -> T {
    tokio::time::timeout(Duration::from_secs(5), rx.recv())
        .await
        .expect("timed out")
        .expect("channel closed")
}

/// pyrofork puts `resolve_peer`'s inputPeerUser in the InputUser of text
/// mentions, profile buttons and business Stars transfers; pyrorust sends the inputUser the schema
/// wants (D47, D57). Both have the same fields, so only the constructor id
/// changes.
pub fn input_users(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_USER: [u8; 4] = 0xdde8_a54c_u32.to_le_bytes();
    const INPUT_USER: [u8; 4] = 0xf211_58c6_u32.to_le_bytes();
    const MENTION_NAME: [u8; 4] = 0x208e_68c9_u32.to_le_bytes();
    const USER_PROFILE: [u8; 4] = 0x53f3_ce5a_u32.to_le_bytes();
    const TRANSFER_STARS: [u8; 4] = 0xf499_7e42_u32.to_le_bytes();
    let mut out = body.to_vec();
    for i in 0..body.len().saturating_sub(4) {
        // The user follows the constructor, or offset and length.
        let at = if body[i..].starts_with(&USER_PROFILE) || body[i..].starts_with(&TRANSFER_STARS) {
            i + 4
        } else if body[i..].starts_with(&MENTION_NAME) {
            i + 12
        } else {
            continue;
        };
        if body.get(at..at + 4) == Some(&INPUT_PEER_USER[..]) {
            out[at..at + 4].copy_from_slice(&INPUT_USER);
        }
    }
    out
}

/// pyrofork puts `resolve_peer`'s inputPeerChannel in the InputChannel of
/// channels.* requests whose first field is the channel; pyrorust sends the
/// inputChannel the schema wants (D57). Same fields, other constructor id.
pub fn input_channel(body: &[u8]) -> Vec<u8> {
    const INPUT_PEER_CHANNEL: [u8; 4] = 0x27bc_bbfc_u32.to_le_bytes();
    const INPUT_CHANNEL: [u8; 4] = 0xf35a_ec28_u32.to_le_bytes();
    let mut out = body.to_vec();
    if body.get(4..8) == Some(&INPUT_PEER_CHANNEL[..]) {
        out[4..8].copy_from_slice(&INPUT_CHANNEL);
    }
    out
}
