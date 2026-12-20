//! The MTProto session.
//!
//! One connection to one data center: a writer task sends packed messages in
//! msg_id order, a receiver task decrypts and dispatches incoming ones
//! (results, salts, acks, updates), and a ping task keeps the connection
//! alive. A broken connection restarts the session once, even if several
//! parts ask for it at the same time.

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use pyrorust_errors::{RpcError, RpcErrorKind};
use pyrorust_mtproto::connection::{connect, ConnectionConfig, ConnectionReader, ConnectionWriter};
use pyrorust_mtproto::dc::{dc_address, socket_address};
use pyrorust_mtproto::encryption::{self, AuthKey};
use pyrorust_mtproto::message::MessageFactory;
use pyrorust_tl::core::{GzipPacked, MessageContainer};
use pyrorust_tl::{enums, functions, types, Deserializable, RemoteCall, Serializable};
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;

use crate::error::{bad_msg_description, InvocationError};
use crate::gate::{current_internal, GateSlot, RequestInfo};
use crate::retry::{self, RetryPolicy};

const MSG_CONTAINER: u32 = 0x73f1f8dc;
const GZIP_PACKED: u32 = 0x3072cfa1;
const RPC_RESULT: u32 = 0xf35c6d01;
const RPC_ERROR: u32 = 0x2144ca19;
const MSG_DETAILED_INFO: u32 = 0x276d3ec6;
const MSG_NEW_DETAILED_INFO: u32 = 0x809db6df;
const NEW_SESSION_CREATED: u32 = 0x9ec20908;
const BAD_MSG_NOTIFICATION: u32 = 0xa7eff811;
const BAD_SERVER_SALT: u32 = 0xedab447b;
const FUTURE_SALTS: u32 = 0xae500895;
const PONG: u32 = 0x347773c5;

const ACKS_THRESHOLD: usize = 10;
const STORED_MSG_IDS_MAX: usize = 500;
/// Resends after bad_server_salt before giving up (unbounded).
const MAX_SALT_RESENDS: u32 = 5;

/// The `initConnection` fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitParams {
    /// api_id of the application.
    pub api_id: i32,
    /// Application version.
    pub app_version: String,
    /// Device model.
    pub device_model: String,
    /// System version.
    pub system_version: String,
    /// System language code.
    pub system_lang_code: String,
    /// Language pack.
    pub lang_pack: String,
    /// Language code.
    pub lang_code: String,
}

impl Default for InitParams {
    fn default() -> Self {
        InitParams {
            api_id: 0,
            app_version: format!("pyrorust {}", env!("CARGO_PKG_VERSION")),
            device_model: "pyrorust".into(),
            system_version: std::env::consts::OS.into(),
            system_lang_code: "en-US".into(),
            lang_pack: String::new(),
            lang_code: "en".into(),
        }
    }
}

/// How a session connects and behaves.
#[derive(Debug, Clone)]
pub struct SessionConfig {
    /// Data center id.
    pub dc_id: i32,
    /// Use the test data centers.
    pub test_mode: bool,
    /// Use IPv6 addresses.
    pub ipv6: bool,
    /// Use port 5222 instead of 443.
    pub alt_port: bool,
    /// A media session (media DC address when there is one).
    pub media: bool,
    /// A CDN session: pings instead of initConnection.
    pub cdn: bool,
    /// Connect here instead of the data center's address (`host:port`).
    pub address: Option<String>,
    /// Transport, proxy and socket timeouts.
    pub connection: ConnectionConfig,
    /// The initConnection parameters.
    pub init: InitParams,
    /// How long a request waits for its answer.
    pub request_timeout: Duration,
    /// How long the first request may take.
    pub start_timeout: Duration,
    /// Ping period.
    pub ping_interval: Duration,
    /// Start attempts before giving up; `None` retries forever.
    pub start_attempts: Option<u32>,
    /// Retries and flood waits of [`Session::invoke`].
    pub retry: RetryPolicy,
    /// Sees every request of [`Session::invoke`] and [`Session::send`] before it is sent and may
    /// refuse it. Empty by default: nothing is checked.
    pub request_gate: GateSlot,
}

impl Default for SessionConfig {
    fn default() -> Self {
        SessionConfig {
            dc_id: 2,
            test_mode: false,
            ipv6: false,
            alt_port: false,
            media: false,
            cdn: false,
            address: None,
            connection: ConnectionConfig::default(),
            init: InitParams::default(),
            request_timeout: Duration::from_secs(15),
            start_timeout: Duration::from_secs(2),
            ping_interval: Duration::from_secs(5),
            start_attempts: None,
            retry: RetryPolicy::default(),
            request_gate: GateSlot::default(),
        }
    }
}

/// The address a session with this configuration connects to.
pub(crate) fn address_of(c: &SessionConfig) -> Result<String, InvocationError> {
    if let Some(address) = &c.address {
        return Ok(address.clone());
    }
    dc_address(c.dc_id, c.test_mode, c.ipv6, c.alt_port, c.media)
        .map(|(host, port)| socket_address(host, port))
        .ok_or_else(|| InvocationError::Connection(format!("unknown data center {}", c.dc_id)))
}

/// What a pending request gets back.
#[derive(Debug)]
enum Answer {
    /// The result (rpc_result contents, decompressed) or a service answer (pong, future_salts).
    Result(Vec<u8>),
    /// bad_msg_notification for it, with the msg_id of the notification.
    BadMsg { code: i32, server_msg_id: i64 },
    /// bad_server_salt for it.
    BadSalt { new_salt: i64 },
}

struct State {
    session_id: i64,
    salt: i64,
    factory: MessageFactory,
    pending: HashMap<i64, oneshot::Sender<Answer>>,
    pending_acks: BTreeSet<i64>,
    stored_msg_ids: BTreeSet<i64>,
    writer: Option<mpsc::UnboundedSender<Vec<u8>>>,
    tasks: Vec<JoinHandle<()>>,
}

struct Inner {
    config: SessionConfig,
    auth_key: AuthKey,
    state: Mutex<State>,
    updates: mpsc::UnboundedSender<Vec<u8>>,
    started: watch::Sender<bool>,
    /// Disconnections of a started session (stops, restarts, auth key loss).
    disconnects: watch::Sender<u64>,
    restarting: AtomicBool,
    generation: AtomicU64,
    auth_key_invalid: AtomicBool,
    lifecycle: tokio::sync::Mutex<()>,
}

/// An MTProto session (cheap to clone; clones share the connection).
#[derive(Clone)]
pub struct Session {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("dc_id", &self.inner.config.dc_id)
            .finish_non_exhaustive()
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// A random delay up to `max`: after an outage, the sessions of many clients spread their
/// reconnects instead of all trying at the same instant.
fn jitter(max: Duration) -> Duration {
    let mut b = [0u8; 8];
    if encryption::random_bytes(&mut b).is_err() {
        return Duration::ZERO;
    }
    let millis = u64::try_from(max.as_millis()).unwrap_or(u64::MAX).max(1);
    Duration::from_millis(u64::from_le_bytes(b) % millis)
}

/// The wait before start attempt `attempt + 1`: 1 to 2 seconds after the first failure, twice as
/// long after each next one, up to 8 to 16 seconds. Thousands of clients that can't connect (an
/// outage, a transport flood) then try a few hundred times a second, not thousands.
fn retry_delay(attempt: u32) -> Duration {
    let base = Duration::from_secs(1 << attempt.saturating_sub(1).min(3));
    base + jitter(base)
}

fn le_u32(data: &[u8], at: usize) -> Option<u32> {
    data.get(at..at + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn le_i64(data: &[u8], at: usize) -> Option<i64> {
    let b = data.get(at..at + 8)?;
    let mut a = [0u8; 8];
    a.copy_from_slice(b);
    Some(i64::from_le_bytes(a))
}

/// Unwraps a `gzip_packed` body; other bodies are returned as they are.
fn gunzip(body: Vec<u8>) -> Result<Vec<u8>, pyrorust_tl::DeserializeError> {
    if le_u32(&body, 0) == Some(GZIP_PACKED) {
        GzipPacked::from_bytes(&body)?.decompress()
    } else {
        Ok(body)
    }
}

/// Removes the pending entry of a request if its caller goes away (cancelled invoke).
struct PendingGuard<'a> {
    inner: &'a Inner,
    msg_id: i64,
}

impl Drop for PendingGuard<'_> {
    fn drop(&mut self) {
        lock(&self.inner.state).pending.remove(&self.msg_id);
    }
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Session {
    /// A stopped session with an authorization key. Returns the session and
    /// the receiver of updates (serialised `Updates` bodies).
    pub fn new(
        config: SessionConfig,
        auth_key: AuthKey,
    ) -> (Session, mpsc::UnboundedReceiver<Vec<u8>>) {
        let mut session_id = [0u8; 8];
        // A failed RNG leaves a zero session id: unusual but harmless (the server tells sessions
        // apart by it).
        let _ = encryption::random_bytes(&mut session_id);
        let (updates, updates_rx) = mpsc::unbounded_channel();
        let (started, _) = watch::channel(false);
        let (disconnects, _) = watch::channel(0);
        let state = State {
            session_id: i64::from_le_bytes(session_id),
            salt: 0,
            factory: MessageFactory::new(),
            pending: HashMap::new(),
            pending_acks: BTreeSet::new(),
            stored_msg_ids: BTreeSet::new(),
            writer: None,
            tasks: Vec::new(),
        };
        let inner = Inner {
            config,
            auth_key,
            state: Mutex::new(state),
            updates,
            started,
            disconnects,
            restarting: AtomicBool::new(false),
            generation: AtomicU64::new(0),
            auth_key_invalid: AtomicBool::new(false),
            lifecycle: tokio::sync::Mutex::new(()),
        };
        (
            Session {
                inner: Arc::new(inner),
            },
            updates_rx,
        )
    }

    /// The session id.
    pub fn session_id(&self) -> i64 {
        lock(&self.inner.state).session_id
    }

    /// The current server salt.
    pub fn salt(&self) -> i64 {
        lock(&self.inner.state).salt
    }

    /// Sets the server salt (e.g. the first salt of a new auth key).
    pub fn set_salt(&self, salt: i64) {
        lock(&self.inner.state).salt = salt;
    }

    /// Server time minus local time, as learnt from bad_msg_notification.
    pub fn time_offset(&self) -> i64 {
        lock(&self.inner.state).factory.msg_ids.time_offset()
    }

    /// Requests waiting for an answer.
    pub fn pending_requests(&self) -> usize {
        lock(&self.inner.state).pending.len()
    }

    /// Whether the session is started.
    pub fn is_started(&self) -> bool {
        *self.inner.started.borrow()
    }

    /// Counts the disconnections of the started session: every stop, reconnection or auth key loss
    /// adds one.
    pub fn watch_disconnects(&self) -> watch::Receiver<u64> {
        self.inner.disconnects.subscribe()
    }

    /// Marks the session stopped, counting a disconnection if it was started.
    fn mark_stopped(&self) {
        if self.inner.started.send_replace(false) {
            self.inner.disconnects.send_modify(|n| *n += 1);
        }
    }

    /// The configuration.
    pub fn config(&self) -> &SessionConfig {
        &self.inner.config
    }

    fn address(&self) -> Result<String, InvocationError> {
        address_of(&self.inner.config)
    }

    /// Connects and sends the first request (`invokeWithLayer(initConnection(help.getConfig))`,
    /// or a ping for CDN sessions). Returns the config for non-CDN sessions.
    pub async fn start(&self) -> Result<Option<enums::Config>, InvocationError> {
        let _lifecycle = self.inner.lifecycle.lock().await;
        self.start_locked().await
    }

    async fn start_locked(&self) -> Result<Option<enums::Config>, InvocationError> {
        let mut attempt = 0u32;
        loop {
            attempt += 1;
            match self.try_start().await {
                Ok(config) => {
                    self.inner.started.send_replace(true);
                    tracing::info!(
                        dc_id = self.inner.config.dc_id,
                        layer = pyrorust_tl::LAYER,
                        "session started"
                    );
                    return Ok(config);
                }
                Err(e) => {
                    self.stop_locked().await;
                    let fatal = matches!(e, InvocationError::AuthKeyNotFound)
                        || matches!(&e, InvocationError::Rpc(r) if r.is(RpcErrorKind::AuthKeyDuplicated));
                    if fatal
                        || self
                            .inner
                            .config
                            .start_attempts
                            .is_some_and(|max| attempt >= max)
                    {
                        return Err(e);
                    }
                    tracing::warn!(error = %e, "session start failed, trying again");
                    tokio::time::sleep(retry_delay(attempt)).await;
                }
            }
        }
    }

    async fn try_start(&self) -> Result<Option<enums::Config>, InvocationError> {
        let address = self.address()?;
        let (reader, writer) = connect(&address, &self.inner.config.connection)
            .await
            .map_err(|e| InvocationError::Connection(e.to_string()))?;
        let generation = self.inner.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, rx) = mpsc::unbounded_channel();
        let writer_task = tokio::spawn(writer_loop(self.clone(), writer, rx, generation));
        let reader_task = tokio::spawn(reader_loop(self.clone(), reader, generation));
        {
            let mut state = lock(&self.inner.state);
            state.writer = Some(tx);
            state.tasks = vec![writer_task, reader_task];
        }

        let config = if self.inner.config.cdn {
            let ping = functions::Ping { ping_id: 0 };
            self.send_unchecked(
                ping.to_bytes(),
                true,
                self.inner.config.start_timeout,
                "ping",
            )
            .await?;
            None
        } else {
            let init = &self.inner.config.init;
            let request = functions::InvokeWithLayer {
                layer: pyrorust_tl::LAYER,
                query: functions::InitConnection {
                    api_id: init.api_id,
                    device_model: init.device_model.clone(),
                    system_version: init.system_version.clone(),
                    app_version: init.app_version.clone(),
                    system_lang_code: init.system_lang_code.clone(),
                    lang_pack: init.lang_pack.clone(),
                    lang_code: init.lang_code.clone(),
                    proxy: None,
                    params: None,
                    query: functions::help::GetConfig {},
                },
            };
            let bytes = self
                .send_unchecked(
                    request.to_bytes(),
                    true,
                    self.inner.config.start_timeout,
                    "help.getConfig",
                )
                .await?;
            Some(enums::Config::from_bytes(&bytes.unwrap_or_default())?)
        };
        let ping_task = tokio::spawn(ping_loop(self.clone(), generation));
        lock(&self.inner.state).tasks.push(ping_task);
        Ok(config)
    }

    /// Disconnects. Pending requests fail with [`InvocationError::ConnectionLost`].
    pub async fn stop(&self) {
        let _lifecycle = self.inner.lifecycle.lock().await;
        self.stop_locked().await;
    }

    async fn stop_locked(&self) {
        self.mark_stopped();
        self.inner.generation.fetch_add(1, Ordering::SeqCst);
        let tasks = {
            let mut state = lock(&self.inner.state);
            state.writer = None;
            state.stored_msg_ids.clear();
            // Dropping the senders wakes every waiter with ConnectionLost.
            state.pending.clear();
            std::mem::take(&mut state.tasks)
        };
        let current = tokio::task::try_id();
        for task in tasks {
            if Some(task.id()) != current {
                task.abort();
                let _ = task.await;
            }
        }
        tracing::info!(dc_id = self.inner.config.dc_id, "session stopped");
    }

    /// Stops and starts again. Restarts asked while one runs are ignored.
    pub async fn restart(&self) {
        if self.inner.restarting.swap(true, Ordering::SeqCst) {
            return;
        }
        {
            let _lifecycle = self.inner.lifecycle.lock().await;
            self.stop_locked().await;
            if !self.inner.auth_key_invalid.load(Ordering::SeqCst) {
                // The connections of many clients often drop together: spread their reconnects.
                tokio::time::sleep(jitter(Duration::from_secs(1))).await;
                if let Err(e) = self.start_locked().await {
                    tracing::warn!(error = %e, "session restart failed");
                }
            }
        }
        self.inner.restarting.store(false, Ordering::SeqCst);
    }

    /// Restarts in the background if `generation` is still the current connection.
    ///
    /// The connection is dead: the requests waiting for an answer fail at once with
    /// [`InvocationError::ConnectionLost`] (and are retried), instead of each waiting out its
    /// timeout; so does a start, which then tries again.
    fn restart_for(&self, generation: u64) {
        let current = {
            let mut state = lock(&self.inner.state);
            // Checked under the lock: a new connection sets its writer under it, after the
            // generation moved on.
            let current = self.inner.generation.load(Ordering::SeqCst) == generation;
            if current {
                state.writer = None;
                state.pending.clear();
            }
            current
        };
        if current {
            let session = self.clone();
            tokio::spawn(async move { session.restart().await });
        }
    }

    /// Queues a body for sending; returns its msg_id and, if `wait`, the receiver of its answer.
    fn enqueue(
        &self,
        body: Vec<u8>,
        wait: bool,
    ) -> Result<(i64, Option<oneshot::Receiver<Answer>>), InvocationError> {
        let mut state = lock(&self.inner.state);
        let writer = state
            .writer
            .clone()
            .ok_or(InvocationError::ConnectionLost)?;
        let message = state.factory.new_message(body);
        let payload = encryption::pack(
            message.msg_id,
            message.seq_no,
            &message.body,
            state.salt,
            state.session_id,
            &self.inner.auth_key,
        )
        .map_err(|_| InvocationError::Connection("random number generator failure".into()))?;
        let receiver = wait.then(|| {
            let (tx, rx) = oneshot::channel();
            state.pending.insert(message.msg_id, tx);
            rx
        });
        // Queued under the state lock: payloads leave in msg_id order.
        writer
            .send(payload)
            .map_err(|_| InvocationError::ConnectionLost)?;
        Ok((message.msg_id, receiver))
    }

    /// Sends a serialised request; with `wait`, waits for its answer and
    /// handles bad_server_salt / bad_msg_notification by sending it again.
    /// Returns the raw result (rpc_error is turned into [`InvocationError::Rpc`]).
    ///
    /// The request gate is checked first, as for [`Session::invoke`].
    pub async fn send(
        &self,
        body: Vec<u8>,
        wait: bool,
        timeout: Duration,
        name: &str,
    ) -> Result<Option<Vec<u8>>, InvocationError> {
        self.check_gate(&body)?;
        self.send_unchecked(body, wait, timeout, name).await
    }

    /// Asks the request gate, if one is set, whether `body` may be sent.
    fn check_gate(&self, body: &[u8]) -> Result<(), InvocationError> {
        let Some(gate) = self.inner.config.request_gate.get() else {
            return Ok(());
        };
        let (wrappers, id) = retry::peel(body);
        let name = pyrorust_tl::name_for_id(id).unwrap_or("unknown");
        let info = RequestInfo {
            id,
            name,
            wrappers: &wrappers,
            internal: current_internal(),
            dc_id: self.inner.config.dc_id,
        };
        gate(&info).map_err(|reason| InvocationError::Blocked { name, reason })
    }

    /// [`Session::send`] without the gate: the session's own requests.
    async fn send_unchecked(
        &self,
        body: Vec<u8>,
        wait: bool,
        timeout: Duration,
        name: &str,
    ) -> Result<Option<Vec<u8>>, InvocationError> {
        let mut bad_msg_resends = 0;
        let mut salt_resends = 0;
        loop {
            let (msg_id, receiver) = self.enqueue(body.clone(), wait)?;
            let Some(receiver) = receiver else {
                return Ok(None);
            };
            let guard = PendingGuard {
                inner: &self.inner,
                msg_id,
            };
            let answer = match tokio::time::timeout(timeout, receiver).await {
                Ok(Ok(answer)) => answer,
                Ok(Err(_)) => return Err(InvocationError::ConnectionLost),
                Err(_) => return Err(InvocationError::Timeout),
            };
            drop(guard);
            match answer {
                Answer::Result(bytes) => {
                    if le_u32(&bytes, 0) == Some(RPC_ERROR) {
                        let enums::RpcError::RpcError(e) = enums::RpcError::from_bytes(&bytes)?;
                        return Err(RpcError::new(e.error_code, &e.error_message)
                            .caused_by(name)
                            .into());
                    }
                    return Ok(Some(bytes));
                }
                Answer::BadSalt { new_salt } => {
                    lock(&self.inner.state).salt = new_salt;
                    salt_resends += 1;
                    if salt_resends > MAX_SALT_RESENDS {
                        return Err(InvocationError::BadMessage {
                            code: 48,
                            description: bad_msg_description(48),
                        });
                    }
                }
                Answer::BadMsg {
                    code,
                    server_msg_id,
                } => {
                    if bad_msg_resends > 1 {
                        return Err(InvocationError::BadMessage {
                            code,
                            description: bad_msg_description(code),
                        });
                    }
                    bad_msg_resends += 1;
                    if code == 16 || code == 17 {
                        // Synchronise with the server clock (msg_id = server time << 32).
                        let offset = (server_msg_id >> 32) - unix_now();
                        lock(&self.inner.state)
                            .factory
                            .msg_ids
                            .set_time_offset(offset);
                        tracing::info!(
                            offset,
                            "adjusted the time offset after bad_msg_notification {code}"
                        );
                    }
                }
            }
        }
    }

    /// Invokes a request with the session's retry policy (flood waits,
    /// reconnects) and returns its typed result.
    pub async fn invoke<R: RemoteCall>(&self, request: &R) -> Result<R::Return, InvocationError> {
        let policy = self.inner.config.retry.clone();
        self.invoke_with(request, &policy, self.inner.config.request_timeout)
            .await
    }

    /// [`Session::invoke`] with an explicit policy and timeout.
    pub async fn invoke_with<R: RemoteCall>(
        &self,
        request: &R,
        policy: &RetryPolicy,
        timeout: Duration,
    ) -> Result<R::Return, InvocationError> {
        let body = request.to_bytes();
        let name = retry::query_name(&body);
        self.check_gate(&body)?;
        let mut started = self.inner.started.subscribe();
        let _ =
            tokio::time::timeout(self.inner.config.request_timeout, started.wait_for(|s| *s)).await;
        let bytes = retry::run(name, policy, || {
            let body = body.clone();
            async move {
                if self.inner.auth_key_invalid.load(Ordering::SeqCst) {
                    return Err(InvocationError::AuthKeyNotFound);
                }
                self.send_unchecked(body, true, timeout, name).await
            }
        })
        .await?;
        Ok(R::Return::from_bytes(&bytes.unwrap_or_default())?)
    }

    /// Handles one decrypted-or-not packet; returns acks to send, if any are due.
    fn handle_packet(&self, packet: &[u8], generation: u64) -> Option<Vec<i64>> {
        let (session_id, offset) = {
            let state = lock(&self.inner.state);
            (state.session_id, state.factory.msg_ids.time_offset())
        };
        let message = match encryption::unpack(packet, session_id, &self.inner.auth_key) {
            Ok(m) => m,
            Err(e) => {
                tracing::warn!(error = %e, "discarding a packet that fails the security checks");
                return None;
            }
        };
        let body = match gunzip(message.body) {
            Ok(b) => b,
            Err(e) => {
                tracing::warn!(error = %e, "discarding a packet with a malformed body");
                return None;
            }
        };
        let messages = if le_u32(&body, 0) == Some(MSG_CONTAINER) {
            match MessageContainer::from_bytes(&body) {
                Ok(c) => c.messages,
                Err(e) => {
                    tracing::warn!(error = %e, "discarding a malformed container");
                    return None;
                }
            }
        } else {
            vec![pyrorust_tl::core::Message {
                msg_id: message.msg_id,
                seq_no: message.seq_no,
                body,
            }]
        };

        let mut state = lock(&self.inner.state);
        for m in messages {
            if m.seq_no % 2 != 0 && !state.pending_acks.insert(m.msg_id) {
                continue;
            }
            // https://core.telegram.org/mtproto/security_guidelines#checking-msg-id
            if state.stored_msg_ids.len() > STORED_MSG_IDS_MAX {
                let drop: Vec<i64> = state
                    .stored_msg_ids
                    .iter()
                    .take(STORED_MSG_IDS_MAX / 2)
                    .copied()
                    .collect();
                for id in drop {
                    state.stored_msg_ids.remove(&id);
                }
            }
            if let Some(&lowest) = state.stored_msg_ids.first() {
                // In i128: msg_id comes from the server, and any value must not overflow.
                let now = i128::from(unix_now().saturating_add(offset)) << 32;
                let time_diff = (i128::from(m.msg_id) - now) / (1i128 << 32);
                let reason = if m.msg_id < lowest {
                    Some("msg_id lower than all the stored ones")
                } else if state.stored_msg_ids.contains(&m.msg_id) {
                    Some("msg_id already received")
                } else if time_diff > 30 {
                    Some("msg_id more than 30 seconds in the future")
                } else if time_diff < -300 {
                    Some("msg_id more than 300 seconds in the past")
                } else {
                    None
                };
                if let Some(reason) = reason {
                    tracing::info!(reason, "discarding packet and closing the connection");
                    drop(state);
                    self.restart_for(generation);
                    return None;
                }
            }
            state.stored_msg_ids.insert(m.msg_id);

            let body = match gunzip(m.body) {
                Ok(b) => b,
                Err(e) => {
                    tracing::warn!(error = %e, "skipping a malformed message");
                    continue;
                }
            };
            let id = le_u32(&body, 0).unwrap_or(0);
            let (req_msg_id, answer) = match id {
                MSG_DETAILED_INFO | MSG_NEW_DETAILED_INFO => {
                    let at = if id == MSG_DETAILED_INFO { 12 } else { 4 };
                    if let Some(answer_msg_id) = le_i64(&body, at) {
                        state.pending_acks.insert(answer_msg_id);
                    }
                    continue;
                }
                NEW_SESSION_CREATED => {
                    if let Some(salt) = le_i64(&body, 20) {
                        state.salt = salt;
                    }
                    continue;
                }
                BAD_MSG_NOTIFICATION | BAD_SERVER_SALT => {
                    let Ok(notification) = enums::BadMsgNotification::from_bytes(&body) else {
                        continue;
                    };
                    match notification {
                        enums::BadMsgNotification::BadMsgNotification(n) => (
                            n.bad_msg_id,
                            Answer::BadMsg {
                                code: n.error_code,
                                server_msg_id: m.msg_id,
                            },
                        ),
                        enums::BadMsgNotification::BadServerSalt(n) => (
                            n.bad_msg_id,
                            Answer::BadSalt {
                                new_salt: n.new_server_salt,
                            },
                        ),
                    }
                }
                RPC_RESULT => {
                    let Some(req_msg_id) = le_i64(&body, 4) else {
                        continue;
                    };
                    match gunzip(body.get(12..).unwrap_or_default().to_vec()) {
                        Ok(result) => (req_msg_id, Answer::Result(result)),
                        Err(e) => {
                            tracing::warn!(error = %e, "malformed rpc_result");
                            continue;
                        }
                    }
                }
                FUTURE_SALTS | PONG => {
                    let Some(req_msg_id) = le_i64(&body, 4) else {
                        continue;
                    };
                    (req_msg_id, Answer::Result(body))
                }
                _ => {
                    if pyrorust_tl::name_for_id(id).is_some_and(|name| name.starts_with("update")) {
                        let _ = self.inner.updates.send(body);
                    }
                    continue;
                }
            };
            if let Some(waiter) = state.pending.remove(&req_msg_id) {
                let _ = waiter.send(answer);
            }
        }
        if state.pending_acks.len() >= ACKS_THRESHOLD {
            let acks: Vec<i64> = std::mem::take(&mut state.pending_acks)
                .into_iter()
                .collect();
            return Some(acks);
        }
        None
    }
}

async fn writer_loop(
    session: Session,
    mut writer: ConnectionWriter,
    mut rx: mpsc::UnboundedReceiver<Vec<u8>>,
    generation: u64,
) {
    while let Some(payload) = rx.recv().await {
        if let Err(e) = writer.send(&payload).await {
            tracing::warn!(error = %e, "unable to send");
            session.restart_for(generation);
            return;
        }
    }
    let _ = writer.close().await;
}

async fn reader_loop(session: Session, mut reader: ConnectionReader, generation: u64) {
    loop {
        let packet = match reader.recv().await {
            Ok(packet) => packet,
            Err(e) => {
                tracing::warn!(error = %e, "unable to receive");
                session.restart_for(generation);
                return;
            }
        };
        if packet.len() == 4 {
            let code = -i32::from_le_bytes([packet[0], packet[1], packet[2], packet[3]]);
            if code == 404 {
                tracing::error!(
                    "auth key not found (transport error 404): delete the session and log in again"
                );
                session.inner.auth_key_invalid.store(true, Ordering::SeqCst);
                lock(&session.inner.state).pending.clear();
                session.mark_stopped();
                return;
            }
            let meaning = match code {
                429 => "transport flood",
                444 => "invalid DC",
                _ => "unknown error",
            };
            tracing::warn!(code, meaning, "server sent a transport error");
            session.restart_for(generation);
            return;
        }
        if let Some(acks) = session.handle_packet(&packet, generation) {
            let body = types::MsgsAck {
                msg_ids: acks.clone(),
            };
            let body = enums::MsgsAck::from(body).to_bytes();
            if session.enqueue(body, false).is_err() {
                // Not sent: keep them for the next time.
                lock(&session.inner.state).pending_acks.extend(acks);
            }
        }
    }
}

async fn ping_loop(session: Session, generation: u64) {
    let delay = session.inner.config.request_timeout.as_secs() as i32 + 10;
    loop {
        tokio::time::sleep(session.inner.config.ping_interval).await;
        let ping = functions::PingDelayDisconnect {
            ping_id: 0,
            disconnect_delay: delay,
        };
        if session.enqueue(ping.to_bytes(), false).is_err() {
            session.restart_for(generation);
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_delays_double_up_to_a_cap() {
        for (attempt, low) in [
            (0, 1),
            (1, 1),
            (2, 2),
            (3, 4),
            (4, 8),
            (5, 8),
            (u32::MAX, 8),
        ] {
            for _ in 0..50 {
                let d = retry_delay(attempt);
                let low = Duration::from_secs(low);
                assert!(d >= low && d < low * 2, "attempt {attempt}: {d:?}");
            }
        }
    }
}
