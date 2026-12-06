//! A fake Telegram server for offline session and client tests (feature `testing`).
//!
//! It accepts connections (abridged, intermediate or full transport), decrypts
//! client messages with a known auth key, answers `bad_server_salt` to
//! messages with a wrong salt, pongs pings, and hands every other request to
//! a responder closure. Unsolicited messages (updates) can be pushed.
//!
//! Started with [`FakeServer::start_with_key_exchange`], it also plays the
//! server side of the auth key exchange (with a test RSA key) and then accepts
//! the new key, so DC migrations and first logins can be tested end to end.
//! Packets with an unknown auth key get the transport error -404, like Telegram.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use pyrorust_crypto::RsaPublicKey;
use pyrorust_mtproto::encryption::{pack_plain, server, unpack_plain, AuthKey};
use pyrorust_mtproto::testing::{FakeAuthServer, Misbehaviour};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_tl::core::{Message, MessageContainer};
use pyrorust_tl::{types, Deserializable, Identifiable, Serializable};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

/// A client message received by the fake server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedRequest {
    /// Its msg_id.
    pub msg_id: i64,
    /// Its seq_no.
    pub seq_no: i32,
    /// The salt it was sent with.
    pub salt: i64,
    /// The serialised body.
    pub body: Vec<u8>,
}

impl ReceivedRequest {
    /// The constructor id of the body.
    pub fn constructor_id(&self) -> u32 {
        u32::from_bytes(&self.body).unwrap_or(0)
    }
}

/// What the server sends back for a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    /// `rpc_result` with this serialised result.
    Result(Vec<u8>),
    /// `rpc_result` with an `rpc_error`.
    Error(i32, String),
    /// A message with this body (bad_msg_notification, updates, ...).
    Body(Vec<u8>),
    /// A 4-byte transport error packet (`-code`).
    TransportError(i32),
    /// Closes the connection.
    Close,
    /// This reply, sent after a delay (other requests are answered meanwhile).
    After(std::time::Duration, Box<Reply>),
}

impl Reply {
    /// Whether it answers the request (an RPC result or error), now or later.
    fn answers(&self) -> bool {
        match self {
            Reply::Result(_) | Reply::Error(..) => true,
            Reply::After(_, inner) => inner.answers(),
            _ => false,
        }
    }
}

/// Decides the replies to a request (pings and salts are handled already).
pub type Responder = Arc<dyn Fn(&ReceivedRequest) -> Vec<Reply> + Send + Sync>;

#[derive(Default)]
struct State {
    requests: Vec<ReceivedRequest>,
    /// Requests are not kept (see [`FakeServer::forget_requests`]).
    forgetful: bool,
    connections: usize,
    push: Option<mpsc::UnboundedSender<Reply>>,
    /// The push channel of every connection, for [`FakeServer::push_all`].
    pushes: Vec<mpsc::UnboundedSender<Reply>>,
    session_id: i64,
    last_msg_id: i64,
    /// Auth keys clients may use: the test key and every exchanged one.
    keys: Vec<AuthKey>,
    /// The RSA key (and private exponent) of the key exchange, when enabled.
    exchange: Option<(RsaPublicKey, Vec<u8>)>,
    /// Key exchanges completed.
    exchanges: usize,
    /// Requests answered later than now, and the most at a time.
    outstanding: usize,
    max_outstanding: usize,
    /// The same by constructor id, and the constructor of each waiting msg_id.
    outstanding_of: HashMap<u32, usize>,
    max_outstanding_of: HashMap<u32, usize>,
    waiting: HashMap<i64, u32>,
}

/// A running fake server.
pub struct FakeServer {
    /// `host:port` to connect to.
    pub address: String,
    /// The auth key clients must use.
    pub auth_key: AuthKey,
    /// The server salt (clients start with 0 and get bad_server_salt).
    pub salt: i64,
    state: Arc<Mutex<State>>,
    task: tokio::task::JoinHandle<()>,
}

impl std::fmt::Debug for FakeServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FakeServer")
            .field("address", &self.address)
            .finish_non_exhaustive()
    }
}

impl Drop for FakeServer {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// The auth key the fake server and its clients share: bytes 0, 1, ..., 255.
pub fn test_auth_key() -> AuthKey {
    let mut key = [0u8; 256];
    for (i, b) in key.iter_mut().enumerate() {
        *b = i as u8;
    }
    AuthKey::from_bytes(key)
}

fn lock(state: &Arc<Mutex<State>>) -> std::sync::MutexGuard<'_, State> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl FakeServer {
    /// Starts a server on 127.0.0.1 with `transport` framing; it only knows
    /// [`test_auth_key`].
    pub async fn start(
        transport: TransportKind,
        responder: Responder,
    ) -> std::io::Result<FakeServer> {
        Self::start_inner(transport, responder, None).await
    }

    /// Like [`FakeServer::start`], and also runs auth key exchanges with
    /// `rsa_key` (private exponent `private_exponent`, big-endian); the
    /// exchanged keys are accepted afterwards.
    pub async fn start_with_key_exchange(
        transport: TransportKind,
        responder: Responder,
        rsa_key: RsaPublicKey,
        private_exponent: Vec<u8>,
    ) -> std::io::Result<FakeServer> {
        Self::start_inner(transport, responder, Some((rsa_key, private_exponent))).await
    }

    async fn start_inner(
        transport: TransportKind,
        responder: Responder,
        exchange: Option<(RsaPublicKey, Vec<u8>)>,
    ) -> std::io::Result<FakeServer> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let address = listener.local_addr()?.to_string();
        let auth_key = test_auth_key();
        let salt = 0x1234_5678;
        let state = Arc::new(Mutex::new(State {
            keys: vec![auth_key.clone()],
            exchange,
            ..State::default()
        }));
        let task_state = state.clone();
        let task = tokio::spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                lock(&task_state).connections += 1;
                tokio::spawn(serve(
                    socket,
                    transport,
                    salt,
                    task_state.clone(),
                    responder.clone(),
                ));
            }
        });
        Ok(FakeServer {
            address,
            auth_key,
            salt,
            state,
            task,
        })
    }

    /// Every request received so far (containers unpacked).
    pub fn requests(&self) -> Vec<ReceivedRequest> {
        lock(&self.state).requests.clone()
    }

    /// Number of connections accepted so far.
    pub fn connections(&self) -> usize {
        lock(&self.state).connections
    }

    /// The most requests that were waiting for their answer at the same time
    /// (answered later with [`Reply::After`], or not yet sent).
    pub fn max_outstanding(&self) -> usize {
        lock(&self.state).max_outstanding
    }

    /// [`FakeServer::max_outstanding`] counting only the requests with this
    /// constructor id.
    pub fn max_outstanding_of(&self, constructor_id: u32) -> usize {
        lock(&self.state)
            .max_outstanding_of
            .get(&constructor_id)
            .copied()
            .unwrap_or(0)
    }

    /// Number of auth key exchanges completed so far.
    pub fn key_exchanges(&self) -> usize {
        lock(&self.state).exchanges
    }

    /// Sends an unsolicited reply on the latest connection.
    pub fn push(&self, reply: Reply) -> bool {
        lock(&self.state)
            .push
            .as_ref()
            .is_some_and(|tx| tx.send(reply).is_ok())
    }

    /// Stops keeping the requests for [`FakeServer::requests`], and drops those kept: a long
    /// test's memory then measures the clients, not this log.
    pub fn forget_requests(&self) {
        let mut state = lock(&self.state);
        state.forgetful = true;
        state.requests = Vec::new();
    }

    /// Pushes a message to every open connection; returns how many it went to.
    pub fn push_all(&self, reply: &Reply) -> usize {
        let mut state = lock(&self.state);
        state.pushes.retain(|tx| tx.send(reply.clone()).is_ok());
        state.pushes.len()
    }
}

fn next_msg_id(state: &Arc<Mutex<State>>) -> i64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let mut s = lock(state);
    let candidate = (now << 32) | 1;
    s.last_msg_id = if candidate > s.last_msg_id {
        candidate
    } else {
        s.last_msg_id + 4
    };
    s.last_msg_id
}

fn unix_now() -> i32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i32)
        .unwrap_or(0)
}

/// Answers one plain (key exchange) packet; `None` closes the connection.
fn exchange_step(
    packet: &[u8],
    exchange: &mut Option<FakeAuthServer>,
    state: &Arc<Mutex<State>>,
) -> Option<Vec<u8>> {
    if exchange.is_none() {
        let (key, d) = lock(state).exchange.clone()?;
        *exchange = Some(FakeAuthServer::new(key, d, Misbehaviour::None, unix_now()));
    }
    let server = exchange.as_mut()?;
    let body = unpack_plain(packet).ok()?;
    let answer = server.handle(&body).ok()?;
    if let Some(key) = server.auth_key() {
        let mut s = lock(state);
        s.keys.push(AuthKey::from_bytes(key));
        s.exchanges += 1;
        *exchange = None;
    }
    Some(pack_plain(next_msg_id(state), &answer))
}

async fn serve(
    mut socket: tokio::net::TcpStream,
    transport: TransportKind,
    salt: i64,
    state: Arc<Mutex<State>>,
    responder: Responder,
) {
    // The key of this connection: the first one its packets use.
    let mut auth_key = test_auth_key();
    let mut exchange: Option<FakeAuthServer> = None;
    let mut codec = match transport.codec_with_nonce(None) {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut init = vec![0u8; codec.init.len()];
    if socket.read_exact(&mut init).await.is_err() {
        return;
    }
    let (push_tx, mut push_rx) = mpsc::unbounded_channel::<Reply>();
    {
        let mut s = lock(&state);
        s.push = Some(push_tx.clone());
        s.pushes.retain(|tx| !tx.is_closed());
        s.pushes.push(push_tx.clone());
    }
    // Delayed answers of this connection, and its session id.
    let (delayed_tx, mut delayed_rx) = mpsc::unbounded_channel::<(i64, Reply)>();
    let mut session_id = 0i64;
    // Read into `buf` itself: a connection holds no fixed buffer (thousands of them in the
    // scale test).
    let mut buf = Vec::new();
    loop {
        // Decode every complete packet, then wait for bytes or a push.
        let mut replies = Vec::new();
        while let Ok(Some(packet)) = codec.decoder.decode(&mut buf) {
            if packet.len() >= 8 && packet[..8] == [0u8; 8] {
                let Some(answer) = exchange_step(&packet, &mut exchange, &state) else {
                    return;
                };
                let mut out = Vec::new();
                if codec.encoder.encode(&answer, &mut out).is_err()
                    || socket.write_all(&out).await.is_err()
                {
                    return;
                }
                continue;
            }
            let known = packet.get(..8).and_then(|id| {
                lock(&state)
                    .keys
                    .iter()
                    .find(|k| k.id()[..] == *id)
                    .cloned()
            });
            let Some(key) = known else {
                // Telegram answers -404 to an unknown auth key.
                let mut out = Vec::new();
                let _ = codec.encoder.encode(&(-404i32).to_le_bytes(), &mut out);
                let _ = socket.write_all(&out).await;
                return;
            };
            auth_key = key;
            let Ok(message) = server::unpack_client_packet(&packet, &auth_key) else {
                return;
            };
            session_id = message.session_id;
            lock(&state).session_id = message.session_id;
            let messages = if u32::from_bytes(&message.body) == Ok(MessageContainer::CONSTRUCTOR_ID)
            {
                match MessageContainer::from_bytes(&message.body) {
                    Ok(c) => c.messages,
                    Err(_) => return,
                }
            } else {
                vec![Message {
                    msg_id: message.msg_id,
                    seq_no: message.seq_no,
                    body: message.body,
                }]
            };
            for m in messages {
                let request = ReceivedRequest {
                    msg_id: m.msg_id,
                    seq_no: m.seq_no,
                    salt: message.salt,
                    body: m.body,
                };
                {
                    let mut s = lock(&state);
                    if !s.forgetful {
                        s.requests.push(request.clone());
                    }
                }
                let constructor = request.constructor_id();
                replies.extend(
                    answer(&request, salt, &responder)
                        .into_iter()
                        .map(|(id, reply)| (id, constructor, reply)),
                );
            }
        }
        for (msg_id, constructor, reply) in &replies {
            if *msg_id != 0 && reply.answers() {
                let mut s = lock(&state);
                s.outstanding += 1;
                s.max_outstanding = s.max_outstanding.max(s.outstanding);
                let now = {
                    let n = s.outstanding_of.entry(*constructor).or_default();
                    *n += 1;
                    *n
                };
                let max = s.max_outstanding_of.entry(*constructor).or_default();
                *max = (*max).max(now);
                s.waiting.insert(*msg_id, *constructor);
            }
        }
        for (msg_id, _, reply) in replies {
            if let Reply::After(delay, inner) = reply {
                let tx = delayed_tx.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(delay).await;
                    let _ = tx.send((msg_id, *inner));
                });
                continue;
            }
            if !send_reply(
                &mut socket,
                &mut *codec.encoder,
                &auth_key,
                salt,
                session_id,
                &state,
                (msg_id, reply),
            )
            .await
            {
                return;
            }
        }
        tokio::select! {
            read = { buf.reserve(16 * 1024); socket.read_buf(&mut buf) } => match read {
                Ok(0) | Err(_) => return,
                Ok(_) => {}
            },
            Some(reply) = push_rx.recv() => {
                if !send_reply(&mut socket, &mut *codec.encoder, &auth_key, salt, session_id, &state, (0, reply)).await {
                    return;
                }
            }
            Some(delayed) = delayed_rx.recv() => {
                if !send_reply(&mut socket, &mut *codec.encoder, &auth_key, salt, session_id, &state, delayed).await {
                    return;
                }
            }
        }
    }
}

fn answer(request: &ReceivedRequest, salt: i64, responder: &Responder) -> Vec<(i64, Reply)> {
    let id = request.constructor_id();
    // msgs_ack needs no answer and is not checked for the salt.
    if id == 0x62d6b459 {
        return Vec::new();
    }
    if request.salt != salt {
        let bad = types::BadServerSalt {
            bad_msg_id: request.msg_id,
            bad_msg_seqno: request.seq_no,
            error_code: 48,
            new_server_salt: salt,
        };
        return vec![(
            request.msg_id,
            Reply::Body(pyrorust_tl::enums::BadMsgNotification::from(bad).to_bytes()),
        )];
    }
    match id {
        // ping, ping_delay_disconnect
        0x7abe77ec | 0xf3427b8c => {
            let ping_id = i64::from_bytes(&request.body[4..]).unwrap_or(0);
            let pong = pyrorust_tl::enums::Pong::from(types::Pong {
                msg_id: request.msg_id,
                ping_id,
            });
            vec![(request.msg_id, Reply::Body(pong.to_bytes()))]
        }
        _ => responder(request)
            .into_iter()
            .map(|r| (request.msg_id, r))
            .collect(),
    }
}

async fn send_reply(
    socket: &mut tokio::net::TcpStream,
    encoder: &mut dyn pyrorust_mtproto::transport::Encoder,
    auth_key: &AuthKey,
    salt: i64,
    session_id: i64,
    state: &Arc<Mutex<State>>,
    (req_msg_id, reply): (i64, Reply),
) -> bool {
    if req_msg_id != 0 && reply.answers() {
        let mut s = lock(state);
        s.outstanding = s.outstanding.saturating_sub(1);
        if let Some(constructor) = s.waiting.remove(&req_msg_id) {
            if let Some(n) = s.outstanding_of.get_mut(&constructor) {
                *n = n.saturating_sub(1);
            }
        }
    }
    let body = match reply {
        Reply::Result(result) => {
            let mut body = 0xf35c6d01u32.to_le_bytes().to_vec();
            body.extend_from_slice(&req_msg_id.to_le_bytes());
            body.extend_from_slice(&result);
            body
        }
        Reply::Error(code, message) => {
            let mut body = 0xf35c6d01u32.to_le_bytes().to_vec();
            body.extend_from_slice(&req_msg_id.to_le_bytes());
            let error = types::RpcError {
                error_code: code,
                error_message: message,
            };
            body.extend_from_slice(&pyrorust_tl::enums::RpcError::from(error).to_bytes());
            body
        }
        Reply::Body(body) => body,
        Reply::TransportError(code) => {
            let mut out = Vec::new();
            let _ = encoder.encode(&(-code).to_le_bytes(), &mut out);
            return socket.write_all(&out).await.is_ok();
        }
        Reply::Close => return false,
        Reply::After(..) => return true,
    };
    let packet =
        server::pack_server_packet(next_msg_id(state), 1, &body, salt, session_id, auth_key);
    let mut out = Vec::new();
    if encoder.encode(&packet, &mut out).is_err() {
        return false;
    }
    socket.write_all(&out).await.is_ok()
}
