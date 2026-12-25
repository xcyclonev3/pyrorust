//! The client.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use pyrorust_crypto::RsaPublicKey;
use pyrorust_errors::RpcErrorKind;
use pyrorust_mtproto::auth::GeneratedKey;
use pyrorust_mtproto::connection::{ConnectionConfig, Proxy};
use pyrorust_mtproto::encryption::{random_bytes, AuthKey};
use pyrorust_mtproto::transport::TransportKind;
use pyrorust_session::{
    create_auth_key, create_auth_key_with_keys, internal, GateSlot, InitParams, Internal,
    InvocationError, RequestGate, RetryPolicy, Session, SessionConfig,
};
use pyrorust_storage::{PeerKind, PeerRecord, SqliteStorage, Storage, UpdateState};
use pyrorust_tl::{enums, functions, types, Deserializable, Peers, RemoteCall};
use tokio::sync::{mpsc, RwLock};
use tokio::task::JoinHandle;

use crate::dispatcher::{Dispatcher, Handler, RawUpdate, Update};
use crate::error::ClientError;
use crate::parser::{self, ParseMode};
use crate::types::{Chat, ChatType, Message, MessageEntity, User};
use crate::utils::{get_channel_id, get_peer_type, PeerType};

/// Client settings.
///
/// Its `Debug` output leaves out the secrets (api_hash, bot token, session string).
#[derive(Clone)]
pub struct ClientConfig {
    /// Session name: `<workdir>/<name>.session` unless in memory.
    pub name: String,
    /// api_id from my.telegram.org.
    pub api_id: i32,
    /// api_hash from my.telegram.org.
    pub api_hash: String,
    /// Log in as this bot.
    pub bot_token: Option<String>,
    /// Load the session from this string (implies in memory).
    pub session_string: Option<String>,
    /// Keep the session in memory only.
    pub in_memory: bool,
    /// Directory of the session file.
    pub workdir: PathBuf,
    /// Use the test servers.
    pub test_mode: bool,
    /// Use IPv6.
    pub ipv6: bool,
    /// Use port 5222.
    pub alt_port: bool,
    /// Proxy.
    pub proxy: Option<Proxy>,
    /// Transport.
    pub transport: TransportKind,
    /// Default parse mode of texts, at the start ([`Client::set_parse_mode`]
    /// changes it afterwards).
    pub parse_mode: ParseMode,
    /// Flood waits up to this many seconds are waited out (negative: always). Fetching the message
    /// of a short update waits at least 10 seconds, because the caller cannot ask for it again.
    pub sleep_threshold: i64,
    /// When set, replaces the fixed flood wait thresholds of these methods; `None` keeps them
    /// (the value in brackets, in seconds). Same meaning as `sleep_threshold`: flood waits up to
    /// this many seconds are waited out, a negative value always waits, 0 never waits.
    ///
    /// - `get_chat_history` (60), `search_messages` (60), `get_dialogs` (60), `get_chat_members`
    ///   (60), `get_chat_gifts` (60), `search_gifts_for_resale` (60), `get_gifts_for_crafting`
    ///   (60), `get_business_account_gifts` (60), `get_unread_poll_votes` (60), `get_call_members`
    ///   (60), `get_community_chat_requests` (60), `get_story_album_stories` (60);
    /// - `send_media_group`, albums and `send_paid_media` (60; through a business connection
    ///   `send_paid_media` otherwise follows `sleep_threshold`);
    /// - `get_forum_topics`, `get_forum_topics_by_id`, `get_forum_topics_count`, `get_stories`,
    ///   `get_peer_stories`, `get_all_stories`, `get_stories_history`, `export_story_link`,
    ///   `get_scheduled_messages`, `get_media_group` and `get_chat_photos` (always wait: -1);
    /// - the parts of file uploads and downloads (30).
    ///
    /// `GetMessagesOptions::sleep_threshold` is the caller's own and is not replaced.
    pub method_sleep_threshold: Option<i64>,
    /// Do not receive updates.
    pub no_updates: bool,
    /// Use a takeout session: a user account starts one at [`Client::start`] and every request goes
    /// through it (`invokeWithTakeout`), with lower flood limits for data exports; it ends with
    /// [`Client::terminate`] / [`Client::stop`]. Bots ignore it.
    pub takeout: bool,
    /// Concurrent update handlers (min(32, CPUs + 4)).
    pub workers: usize,
    /// Do not handle the updates missed while offline (default true); when false, start recovers
    /// them with getDifference.
    pub skip_updates: bool,
    /// After this long without updates, ask for the update state to keep them coming.
    pub updates_watchdog_interval: std::time::Duration,
    /// Messages kept in the message cache (10000).
    pub max_message_cache_size: usize,
    /// Business connections kept (10000).
    pub max_business_user_connection_cache_size: usize,
    /// Uploads, and downloads, that run at once (1, as pyrofork; 0 counts as 1): the others wait
    /// for their turn. Many at once can hit network limits.
    pub max_concurrent_transmissions: usize,
    /// initConnection fields.
    pub init: InitParams,
    /// Connect here instead of the data center (`host:port`; test servers, fakes).
    pub server_address: Option<String>,
    /// RSA keys of the server for auth key exchanges (empty: Telegram's keys).
    pub server_keys: Vec<RsaPublicKey>,
    /// The platform the web apps of buttons are opened for (`Message::click`).
    pub client_platform: crate::types::ClientPlatform,
}

impl std::fmt::Debug for ClientConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let redacted = |set: bool| if set { "<redacted>" } else { "None" };
        f.debug_struct("ClientConfig")
            .field("name", &self.name)
            .field("api_id", &self.api_id)
            .field("api_hash", &"<redacted>")
            .field("bot_token", &redacted(self.bot_token.is_some()))
            .field("session_string", &redacted(self.session_string.is_some()))
            .field("in_memory", &self.in_memory)
            .field("workdir", &self.workdir)
            .field("test_mode", &self.test_mode)
            .field("ipv6", &self.ipv6)
            .field("alt_port", &self.alt_port)
            .field("proxy", &self.proxy.is_some())
            .field("transport", &self.transport)
            .field("parse_mode", &self.parse_mode)
            .field("sleep_threshold", &self.sleep_threshold)
            .field("method_sleep_threshold", &self.method_sleep_threshold)
            .field("no_updates", &self.no_updates)
            .field("takeout", &self.takeout)
            .field("workers", &self.workers)
            .field("skip_updates", &self.skip_updates)
            .field("updates_watchdog_interval", &self.updates_watchdog_interval)
            .field("max_message_cache_size", &self.max_message_cache_size)
            .field(
                "max_concurrent_transmissions",
                &self.max_concurrent_transmissions,
            )
            .field(
                "max_business_user_connection_cache_size",
                &self.max_business_user_connection_cache_size,
            )
            .field("server_address", &self.server_address)
            .field("client_platform", &self.client_platform)
            .finish_non_exhaustive()
    }
}

impl ClientConfig {
    /// Settings with the defaults.
    pub fn new(name: impl Into<String>, api_id: i32, api_hash: impl Into<String>) -> Self {
        ClientConfig {
            name: name.into(),
            api_id,
            api_hash: api_hash.into(),
            bot_token: None,
            session_string: None,
            in_memory: false,
            workdir: PathBuf::from("."),
            test_mode: false,
            ipv6: false,
            alt_port: false,
            proxy: None,
            transport: TransportKind::Abridged,
            parse_mode: ParseMode::Default,
            sleep_threshold: 10,
            method_sleep_threshold: None,
            no_updates: false,
            takeout: false,
            workers: std::thread::available_parallelism()
                .map_or(1, std::num::NonZeroUsize::get)
                .saturating_add(4)
                .min(32),
            skip_updates: true,
            updates_watchdog_interval: std::time::Duration::from_secs(15 * 60),
            max_message_cache_size: 10_000,
            max_business_user_connection_cache_size: 10_000,
            max_concurrent_transmissions: 1,
            init: InitParams {
                api_id,
                ..InitParams::default()
            },
            server_address: None,
            server_keys: Vec::new(),
            client_platform: crate::types::ClientPlatform::Other,
        }
    }
}

/// A peer to resolve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeerRef {
    /// Bot API style id.
    Id(i64),
    /// Username (with or without @) or phone number (+...).
    Name(String),
    /// The account itself.
    Me,
}

impl From<i64> for PeerRef {
    fn from(id: i64) -> Self {
        PeerRef::Id(id)
    }
}

impl From<&str> for PeerRef {
    fn from(name: &str) -> Self {
        match name {
            "me" | "self" => PeerRef::Me,
            other => PeerRef::Name(other.to_string()),
        }
    }
}

/// Options of [`Client::send_message`] and [`Client::edit_message_text`].
#[derive(Debug, Clone, Default)]
pub struct SendOptions {
    /// Parse mode (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities instead of parsing.
    pub entities: Option<Vec<MessageEntity>>,
    /// No link preview.
    pub disable_web_page_preview: bool,
    /// Send silently.
    pub disable_notification: bool,
    /// Reply to this message.
    pub reply_to_message_id: Option<i32>,
    /// Reply in this forum topic / thread; alone, it replies to the thread's first message.
    pub message_thread_id: Option<i32>,
    /// Reply to this story of the chat.
    pub reply_to_story_id: Option<i32>,
    /// The chat of the replied message, when it is another chat.
    pub reply_to_chat_id: Option<PeerRef>,
    /// Reply in the direct messages of a channel, to this user (channel
    /// administrators).
    pub reply_to_monoforum_id: Option<PeerRef>,
    /// Quote this part of the replied message.
    pub quote_text: Option<String>,
    /// Entities of the quote instead of parsing.
    pub quote_entities: Option<Vec<MessageEntity>>,
    /// Parse mode of the quote (`parse_mode` when `None`).
    pub quote_parse_mode: Option<ParseMode>,
    /// Reply to this option of the replied poll.
    pub reply_to_poll_option: Option<Vec<u8>>,
    /// Schedule for this unix time.
    pub schedule_date: Option<i32>,
    /// Protect from forwarding and saving.
    pub protect_content: bool,
    /// Pay for sending above the free broadcast limit (bots; send_message).
    pub allow_paid_broadcast: bool,
    /// Show the link preview (or a caption's media) above the text.
    pub invert_media: bool,
    /// A message effect (private chats; send_message).
    pub message_effect_id: Option<i64>,
    /// A keyboard.
    pub reply_markup: Option<crate::types::ReplyMarkup>,
    /// Send or edit on behalf of the business account of this connection
    /// (bots; [`Client::invoke_with_business_connection`]).
    pub business_connection_id: Option<String>,
}

/// Warns when the updates queue grows: the handlers are slower than the updates come, and the
/// queue (unbounded, as pyrofork's) holds them all in memory.
struct Backlog {
    /// The length that warns next: 1000, then 10 times more each time; back to 1000 once the
    /// queue is nearly empty again.
    next_warning: std::sync::atomic::AtomicUsize,
}

impl Backlog {
    const FIRST_WARNING: usize = 1000;

    /// Notes the queue's length after a worker took an update; true if it warned.
    fn observe(&self, queued: usize) -> bool {
        use std::sync::atomic::Ordering;
        let next = self.next_warning.load(Ordering::Relaxed);
        if queued >= next {
            self.next_warning
                .store(next.saturating_mul(10), Ordering::Relaxed);
            tracing::warn!(
                queued,
                "updates are queued faster than the handlers handle them: raise `workers`, or \
                 make the handlers faster"
            );
            return true;
        }
        if queued < Self::FIRST_WARNING / 10 && next > Self::FIRST_WARNING {
            self.next_warning
                .store(Self::FIRST_WARNING, Ordering::Relaxed);
            tracing::info!(queued, "the updates queue has drained");
        }
        false
    }
}

impl Default for Backlog {
    fn default() -> Self {
        Backlog {
            next_warning: std::sync::atomic::AtomicUsize::new(Self::FIRST_WARNING),
        }
    }
}

/// A raw update, queued for the handler workers.
type Packet = RawUpdate;

/// Sees every updates container the session receives before anything else does: what it returns
/// is handled, None drops it (see [`Client::set_update_gate`]).
pub type UpdateGate = Arc<dyn Fn(enums::Updates) -> Option<enums::Updates> + Send + Sync>;

/// Shortest flood wait threshold, in seconds, of the request behind a short update.
const SHORT_UPDATE_SLEEP_THRESHOLD: i64 = 10;

/// Topics kept for the messages of updates.
const MAX_TOPIC_CACHE_SIZE: usize = 1000;

/// Sticker set names kept (past 250, the oldest 50 are dropped).
const MAX_STICKER_SET_NAMES: usize = 250;
const DROPPED_STICKER_SET_NAMES: usize = 50;

/// A topic read for the messages of updates (none when it couldn't be),
/// and when it expires.
pub(crate) type TopicEntry = (std::time::Instant, Option<crate::types::ForumTopic>);

pub(crate) struct Inner {
    pub(crate) config: ClientConfig,
    storage: Mutex<Option<Box<dyn Storage>>>,
    session: RwLock<Option<Session>>,
    me: Mutex<Option<User>>,
    /// Copy on write: each update takes the current handlers with one atomic increment.
    dispatcher: std::sync::RwLock<Arc<Dispatcher>>,
    /// Reads the session's updates (one per session).
    updates_task: Mutex<Option<JoinHandle<()>>>,
    /// Turns of `save_file` and of downloads ([`ClientConfig::max_concurrent_transmissions`]).
    pub(crate) save_file_turns: Arc<tokio::sync::Semaphore>,
    pub(crate) get_file_turns: Arc<tokio::sync::Semaphore>,
    /// The handler workers' queue, while connected with updates on.
    queue: Mutex<Option<mpsc::UnboundedSender<Packet>>>,
    /// The queue's receiving end until the workers start.
    idle_queue: Mutex<Option<mpsc::UnboundedReceiver<Packet>>>,
    /// The handler workers.
    workers: Mutex<Vec<JoinHandle<()>>>,
    /// The updates watchdog.
    watchdog: Mutex<Option<JoinHandle<()>>>,
    /// The parse mode of the methods given none.
    parse_mode: Mutex<ParseMode>,
    /// The takeout session in use.
    takeout_id: Mutex<Option<i64>>,
    /// Whether the client is initialized.
    initialized: std::sync::atomic::AtomicBool,
    /// Calls the disconnect handler when the session's connection drops.
    disconnect_task: Mutex<Option<JoinHandle<()>>>,
    /// When the last updates came.
    last_update: Mutex<std::time::Instant>,
    /// Sees the updates first ([`Client::set_update_gate`]).
    update_gate: Mutex<Option<UpdateGate>>,
    /// The request gate every session of this client reads ([`Client::set_request_gate`]).
    request_gate: GateSlot,
    /// Whether a channel message that came with "min" peers gets the full ones
    /// ([`Client::set_full_min_peers`]).
    full_min_peers: std::sync::atomic::AtomicBool,
    /// Parsed messages by (chat id, message id).
    /// Boxed: the table keeps a pointer per slot, not a whole `Message` (3 KiB), and a hash
    /// table has up to twice as many slots as entries.
    pub(crate) message_cache: Mutex<crate::cache::Cache<(i64, i32), Box<Message>>>,
    /// Related messages are not read before this.
    pub(crate) reads_flood_until: Mutex<Option<std::time::Instant>>,
    /// The topics read for the messages of updates, by (chat id, thread id), with when they expire.
    pub(crate) topic_cache: Mutex<crate::cache::Cache<(i64, i32), TopicEntry>>,
    /// The names of the sticker sets read, by set id and access hash (kept per client).
    pub(crate) sticker_set_names: Mutex<crate::cache::Cache<(i64, i64), String>>,
    /// Sessions for file transfers by data center, kept for the next ones.
    pub(crate) media_sessions: tokio::sync::Mutex<HashMap<i32, Session>>,
    /// Sessions on the other data centers, for the requests that must run there.
    pub(crate) dc_sessions: tokio::sync::Mutex<HashMap<i32, Session>>,
    /// Business connections by id.
    pub(crate) business_connections:
        Mutex<crate::cache::Cache<String, crate::types::BotBusinessConnection>>,
    /// Connections that couldn't be read, not read again before this.
    /// A commit of the storage is scheduled (see `schedule_flush`).
    flush_scheduled: std::sync::atomic::AtomicBool,
    pub(crate) unreadable_business_connections: Mutex<HashMap<String, std::time::Instant>>,
    /// One read of a connection at a time, for all the requests waiting for it.
    pub(crate) business_connection_lookups: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// Rich messages Telegram refused to send again (`RICH_MESSAGE_UNSUPPORTED`), by (chat id,
    /// message id): their copies are forwarded on the server until the time given.
    pub(crate) unsendable_rich_messages: Mutex<HashMap<(i64, i32), std::time::Instant>>,
    /// The conversations waiting for updates (pyromod).
    pub(crate) pyromod: crate::methods::pyromod::Pyromod,
    /// The data center of TON Center requests, read once from the config.
    pub(crate) webfile_dc_id: tokio::sync::OnceCell<i32>,
}

/// A Telegram client (cheap to clone; clones share everything).
///
/// A started client runs until [`Client::stop`]: its connections and handler tasks hold clones of
/// it, so dropping the handles you have doesn't stop it. [`Client::run`] and [`crate::compose`]
/// stop it for you.
#[derive(Clone)]
pub struct Client {
    pub(crate) inner: Arc<Inner>,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("name", &self.inner.config.name)
            .finish_non_exhaustive()
    }
}

pub(crate) fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(crate) fn random_id() -> i64 {
    let mut b = [0u8; 8];
    // A zero random_id is still a valid (if unlikely) id.
    let _ = random_bytes(&mut b);
    i64::from_le_bytes(b)
}

impl Client {
    /// A client that is not connected yet.
    pub fn new(config: ClientConfig) -> Client {
        let cache_size = config.max_message_cache_size;
        let parse_mode = config.parse_mode;
        let business_cache_size = config.max_business_user_connection_cache_size;
        let transmissions = config.max_concurrent_transmissions.max(1);
        Client {
            inner: Arc::new(Inner {
                config,
                storage: Mutex::new(None),
                session: RwLock::new(None),
                me: Mutex::new(None),
                dispatcher: std::sync::RwLock::new(Arc::new(Dispatcher::default())),
                updates_task: Mutex::new(None),
                save_file_turns: Arc::new(tokio::sync::Semaphore::new(transmissions)),
                get_file_turns: Arc::new(tokio::sync::Semaphore::new(transmissions)),
                queue: Mutex::new(None),
                idle_queue: Mutex::new(None),
                workers: Mutex::new(Vec::new()),
                watchdog: Mutex::new(None),
                parse_mode: Mutex::new(parse_mode),
                takeout_id: Mutex::new(None),
                initialized: std::sync::atomic::AtomicBool::new(false),
                disconnect_task: Mutex::new(None),
                last_update: Mutex::new(std::time::Instant::now()),
                update_gate: Mutex::new(None),
                request_gate: GateSlot::default(),
                full_min_peers: std::sync::atomic::AtomicBool::new(true),
                message_cache: Mutex::new(crate::cache::Cache::new(cache_size)),
                reads_flood_until: Mutex::new(None),
                topic_cache: Mutex::new(crate::cache::Cache::new(MAX_TOPIC_CACHE_SIZE)),
                sticker_set_names: Mutex::new(crate::cache::Cache::dropping(
                    MAX_STICKER_SET_NAMES,
                    DROPPED_STICKER_SET_NAMES,
                )),
                media_sessions: tokio::sync::Mutex::new(HashMap::new()),
                dc_sessions: tokio::sync::Mutex::new(HashMap::new()),
                business_connections: Mutex::new(crate::cache::Cache::new(business_cache_size)),
                flush_scheduled: std::sync::atomic::AtomicBool::new(false),
                unreadable_business_connections: Mutex::new(HashMap::new()),
                business_connection_lookups: Mutex::new(HashMap::new()),
                unsendable_rich_messages: Mutex::new(HashMap::new()),
                pyromod: crate::methods::pyromod::Pyromod::default(),
                webfile_dc_id: tokio::sync::OnceCell::new(),
            }),
        }
    }

    /// The settings.
    pub fn config(&self) -> &ClientConfig {
        &self.inner.config
    }

    /// The flood wait threshold of a method with a fixed one: the configured
    /// [`ClientConfig::method_sleep_threshold`], or `default`.
    pub(crate) fn method_sleep_threshold(&self, default: i64) -> i64 {
        self.inner.config.method_sleep_threshold.unwrap_or(default)
    }

    /// Sets the parse mode the methods use when given none: [`ParseMode::Default`] (Markdown and
    /// HTML), `Markdown`, `Html` or `Disabled`. It starts as [`ClientConfig::parse_mode`]; clones
    /// of the client share it.
    pub fn set_parse_mode(&self, parse_mode: ParseMode) {
        *lock(&self.inner.parse_mode) = parse_mode;
    }

    /// The parse mode the methods use when given none.
    pub fn parse_mode(&self) -> ParseMode {
        *lock(&self.inner.parse_mode)
    }

    /// The logged-in account, after [`Client::start`].
    pub fn me(&self) -> Option<User> {
        lock(&self.inner.me).clone()
    }

    /// Runs `f` with the logged-in account, without copying it.
    pub(crate) fn with_me<R>(&self, f: impl FnOnce(Option<&User>) -> R) -> R {
        f(lock(&self.inner.me).as_ref())
    }

    /// Replaces the cached logged-in account.
    pub(crate) fn set_me(&self, me: Option<User>) {
        *lock(&self.inner.me) = me;
    }

    /// Runs `f` with the storage.
    pub fn with_storage<T>(&self, f: impl FnOnce(&mut dyn Storage) -> T) -> Result<T, ClientError> {
        let mut guard = lock(&self.inner.storage);
        let storage = guard.as_mut().ok_or(ClientError::NotConnected)?;
        Ok(f(storage.as_mut()))
    }

    /// Adds a handler to a group: gives the handler and the group, for [`Client::remove_handler`].
    pub fn add_handler(&self, handler: Handler, group: i32) -> (Handler, i32) {
        let mut dispatcher = self
            .inner
            .dispatcher
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::make_mut(&mut dispatcher).add_handler(handler.clone(), group);
        (handler, group)
    }

    /// Removes a handler added before, or a clone of it, from its group (see
    /// [`Dispatcher::remove_handler`]): `false` when it isn't there.
    pub fn remove_handler(&self, handler: &Handler, group: i32) -> bool {
        let mut dispatcher = self
            .inner
            .dispatcher
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::make_mut(&mut dispatcher).remove_handler(handler, group)
    }

    pub(crate) fn session_config(&self, dc_id: i32, test_mode: bool) -> SessionConfig {
        let c = &self.inner.config;
        SessionConfig {
            dc_id,
            test_mode,
            ipv6: c.ipv6,
            alt_port: c.alt_port,
            address: c.server_address.clone(),
            connection: ConnectionConfig {
                transport: c.transport,
                proxy: c.proxy.clone(),
                ..ConnectionConfig::default()
            },
            init: InitParams {
                api_id: c.api_id,
                ..c.init.clone()
            },
            retry: RetryPolicy {
                sleep_threshold: c.sleep_threshold,
                ..RetryPolicy::default()
            },
            request_gate: self.inner.request_gate.clone(),
            ..SessionConfig::default()
        }
    }

    /// A new auth key for `dc_id`.
    pub(crate) async fn generate_key(
        &self,
        dc_id: i32,
        test_mode: bool,
    ) -> Result<GeneratedKey, ClientError> {
        let config = self.session_config(dc_id, test_mode);
        let keys = &self.inner.config.server_keys;
        let generated = if keys.is_empty() {
            create_auth_key(&config).await
        } else {
            create_auth_key_with_keys(&config, keys, 5, std::time::Duration::from_secs(1)).await
        };
        generated.map_err(|e| ClientError::Auth(e.to_string()))
    }

    /// The session file (`<workdir>/<name>.session`), unless the session
    /// is in memory or comes from a session string.
    pub fn session_file(&self) -> Option<PathBuf> {
        let c = &self.inner.config;
        (c.session_string.is_none() && !c.in_memory)
            .then(|| c.workdir.join(format!("{}.session", c.name)))
    }

    fn open_storage(&self) -> Result<Box<dyn Storage>, ClientError> {
        let c = &self.inner.config;
        let storage: Box<dyn Storage> = if let Some(s) = &c.session_string {
            Box::new(SqliteStorage::from_session_string(s)?)
        } else {
            match self.session_file() {
                Some(path) => Box::new(SqliteStorage::open_file(&path)?),
                None => Box::new(SqliteStorage::in_memory()?),
            }
        };
        Ok(storage)
    }

    /// Connects: opens the storage, creates an auth key if there is none, and starts the session.
    /// Returns whether the session is already authorized.
    pub async fn connect(&self) -> Result<bool, ClientError> {
        if self.inner.session.read().await.is_some() {
            return Err(ClientError::AlreadyConnected);
        }
        let mut storage = self.open_storage()?;
        if storage.api_id()?.is_none() {
            storage.set_api_id(Some(self.inner.config.api_id))?;
        }
        if storage.auth_key()?.is_none() {
            storage.set_test_mode(self.inner.config.test_mode)?;
        }
        let dc_id = storage.dc_id()?;
        let test_mode = storage.test_mode()?;
        let authorized = storage.user_id()?.is_some();
        let key = storage.auth_key()?;
        *lock(&self.inner.storage) = Some(storage);
        if !self.inner.config.no_updates {
            self.open_queue();
        }
        let started = async {
            let (auth_key, salt) = match key {
                Some(k) => (AuthKey::from_bytes(k), None),
                None => {
                    let generated = self.generate_key(dc_id, test_mode).await?;
                    self.with_storage(|s| {
                        s.set_auth_key(Some(generated.auth_key.to_bytes()))?;
                        s.set_date(0)
                    })??;
                    (generated.auth_key, Some(generated.first_salt))
                }
            };
            self.start_session(dc_id, test_mode, auth_key, salt).await
        }
        .await;
        if let Err(e) = started {
            self.shutdown(false).await;
            return Err(e);
        }
        Ok(authorized)
    }

    async fn start_session(
        &self,
        dc_id: i32,
        test_mode: bool,
        key: AuthKey,
        salt: Option<i64>,
    ) -> Result<(), ClientError> {
        let (session, updates) = Session::new(self.session_config(dc_id, test_mode), key);
        if let Some(salt) = salt {
            session.set_salt(salt);
        }
        session.start().await?;
        self.watch_disconnects(&session);
        *self.inner.session.write().await = Some(session);
        if !self.inner.config.no_updates {
            let client = self.clone();
            let task = tokio::spawn(async move { client.updates_loop(updates).await });
            if let Some(old) = lock(&self.inner.updates_task).replace(task) {
                old.abort();
            }
        }
        Ok(())
    }

    /// Calls the disconnect handler at each disconnection of `session`.
    fn watch_disconnects(&self, session: &Session) {
        let mut disconnects = session.watch_disconnects();
        let weak = Arc::downgrade(&self.inner);
        let task = tokio::spawn(async move {
            let mut seen = *disconnects.borrow_and_update();
            while disconnects.changed().await.is_ok() {
                let now = *disconnects.borrow_and_update();
                let Some(inner) = weak.upgrade() else { break };
                let client = Client { inner };
                for _ in seen..now {
                    if let Err(message) =
                        crate::dispatcher::catch_panic(client.call_disconnect_handler()).await
                    {
                        tracing::error!(%message, "the disconnect handler panicked");
                    }
                }
                seen = now;
            }
        });
        if let Some(old) = lock(&self.inner.disconnect_task).replace(task) {
            old.abort();
        }
    }

    async fn call_disconnect_handler(&self) {
        let handler = self
            .inner
            .dispatcher
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .disconnect_handler();
        if let Some(handler) = handler {
            handler(self.clone()).await;
        }
    }

    /// Opens the updates queue: the updates wait there for the handler workers.
    fn open_queue(&self) {
        let (tx, rx) = mpsc::unbounded_channel::<Packet>();
        *lock(&self.inner.idle_queue) = Some(rx);
        *lock(&self.inner.queue) = Some(tx);
    }

    /// The raw updates of a connected client that was never initialized, to read them without
    /// handlers (a QR login waits for `updateLoginToken` this way: pyrogram's
    /// `dispatcher.updates_queue`). None when the client has no queue (`no_updates`) or its
    /// workers already took it; once taken, [`Client::initialize`] starts no workers.
    pub fn take_updates(&self) -> Option<mpsc::UnboundedReceiver<RawUpdate>> {
        lock(&self.inner.idle_queue).take()
    }

    /// Starts the handler workers on the queue.
    fn start_workers(&self) {
        let Some(rx) = lock(&self.inner.idle_queue).take() else {
            return;
        };
        let rx = Arc::new(tokio::sync::Mutex::new(rx));
        let backlog = Arc::new(Backlog::default());
        let mut workers = lock(&self.inner.workers);
        for _ in 0..self.inner.config.workers.max(1) {
            let rx = rx.clone();
            let backlog = backlog.clone();
            // Workers hold a weak client: a client dropped without stop() does not leak them.
            let weak = Arc::downgrade(&self.inner);
            workers.push(tokio::spawn(async move {
                loop {
                    let packet = {
                        let mut rx = rx.lock().await;
                        let packet = rx.recv().await;
                        let _ = backlog.observe(rx.len());
                        packet
                    };
                    let (Some(raw), Some(inner)) = (packet, weak.upgrade()) else {
                        break;
                    };
                    let client = Client { inner };
                    // Handlers' panics are caught by the dispatcher; this catches the rest (an
                    // update the parser can't read), so that the worker lives on.
                    // Boxed: the state of parsing and dispatching is big, and an idle worker (one
                    // of `workers` per client) must not hold it.
                    let work = Box::pin(async {
                        let parsed = client.parse_update(&raw).await;
                        client.dispatch(&raw, parsed.as_ref()).await;
                    });
                    if let Err(message) = crate::dispatcher::catch_panic(work).await {
                        tracing::error!(%message, "handling an update panicked");
                    }
                }
            }));
        }
    }

    /// Parses a raw update for the typed handlers, reading what messages need.
    pub async fn parse_update(&self, raw: &RawUpdate) -> Option<Update> {
        // Stories: the story's poster and the rest are read with requests; an
        // update that fails to read is dropped (logged).
        if let enums::Update::UpdateStory(u) = &raw.update {
            let owner = crate::methods::stories::Owner::of_peer(&u.peer);
            return match self.parse_story(&u.story, owner).await {
                Ok(story) => Some(Update::Story(Box::new(story))),
                Err(error) => {
                    tracing::error!(%error, "failed to read a story update");
                    None
                }
            };
        }
        let mut parsed = Update::parse(raw)?;
        // Queries through the connection go to its data center
        // (Client::invoke_with_business_connection).
        if let Update::BotBusinessConnection(connection) = &parsed {
            lock(&self.inner.business_connections)
                .insert(connection.bot_connection_id.clone(), connection.clone());
        }
        use enums::Update as U;
        let raw_message = match &raw.update {
            U::UpdateNewMessage(u) => Some(&u.message),
            U::UpdateNewChannelMessage(u) => Some(&u.message),
            U::UpdateNewScheduledMessage(u) => Some(&u.message),
            U::UpdateEditMessage(u) => Some(&u.message),
            U::UpdateEditChannelMessage(u) => Some(&u.message),
            U::UpdateBotNewBusinessMessage(u) => Some(&u.message),
            U::UpdateBotEditBusinessMessage(u) => Some(&u.message),
            _ => None,
        };
        if let (U::UpdateBotCallbackQuery(q), Update::CallbackQuery(query)) =
            (&raw.update, &mut parsed)
        {
            query.message = Some(Box::new(
                self.callback_message(q, &raw.users, &raw.chats).await,
            ));
        }
        // The names of the sticker sets of parsed stickers.
        match &mut parsed {
            Update::Poll(poll) => self.name_poll(poll).await,
            Update::GuestQuery(query) => {
                for message in query.reference_messages.iter_mut().flatten() {
                    self.name_message_stickers(message).await;
                }
                self.name_message_stickers(&mut query.message).await;
            }
            Update::CallbackQuery(query)
                if matches!(raw.update, U::UpdateBusinessBotCallbackQuery(_)) =>
            {
                if let Some(message) = &mut query.message {
                    self.name_message_stickers(message).await;
                }
            }
            _ => {}
        }
        if let (
            Some(raw_message),
            Update::NewMessage(m)
            | Update::EditedMessage(m)
            | Update::BotBusinessMessage(m)
            | Update::EditedBotBusinessMessage(m),
        ) = (raw_message, &mut parsed)
        {
            let message = std::mem::take(m);
            // Updates come without the topics.
            *m = self
                .complete_message_with(raw_message, message, &raw.users, &raw.chats, true)
                .await;
        }
        Some(parsed)
    }

    /// Offers one update to the handlers, in the calling task.
    async fn dispatch(&self, raw: &RawUpdate, parsed: Option<&Update>) {
        let dispatcher = self
            .inner
            .dispatcher
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        dispatcher.dispatch(self, raw, parsed).await;
    }

    pub(crate) async fn session(&self) -> Result<Session, ClientError> {
        self.inner
            .session
            .read()
            .await
            .clone()
            .ok_or(ClientError::NotConnected)
    }

    /// Connects, logs the bot in if needed, and loads the account.
    ///
    /// A session that is not logged in needs a bot token; user logins go
    /// through [`Client::start_with_login`].
    pub async fn start(&self) -> Result<User, ClientError> {
        self.start_inner(None).await
    }

    /// [`Client::start`], logging a user in with `input` if the session is not logged in yet.
    pub async fn start_with_login(
        &self,
        input: &dyn crate::methods::auth::LoginInput,
    ) -> Result<User, ClientError> {
        self.start_inner(Some(input)).await
    }

    async fn start_inner(
        &self,
        input: Option<&dyn crate::methods::auth::LoginInput>,
    ) -> Result<User, ClientError> {
        let authorized = self.connect().await?;
        let result = async {
            if !authorized {
                match (self.inner.config.bot_token.clone(), input) {
                    (Some(token), _) => {
                        self.sign_in_bot(&token).await?;
                    }
                    (None, Some(input)) => {
                        self.authorize(input).await?;
                    }
                    (None, None) => return Err(ClientError::LoginRequired(
                        "the session is not logged in: give a bot token or use start_with_login",
                    )),
                }
            }
            let is_bot = self.with_storage(|s| s.is_bot())??;
            if is_bot != Some(true) && self.inner.config.takeout {
                let enums::account::Takeout::Takeout(takeout) = self
                    .invoke(&functions::account::InitTakeoutSession {
                        contacts: false,
                        message_users: false,
                        message_chats: false,
                        message_megagroups: false,
                        message_channels: false,
                        files: false,
                        file_max_size: None,
                    })
                    .await?;
                *lock(&self.inner.takeout_id) = Some(takeout.id);
                tracing::info!(id = takeout.id, "takeout session initiated");
            }
            // Independent requests, sent together: getState also makes Telegram start sending
            // updates to this session.
            let (state, me) =
                tokio::join!(self.invoke(&functions::updates::GetState {}), self.get_me());
            state?;
            let me = me?;
            self.with_storage(|s| {
                s.set_user_id(Some(me.id))?;
                s.set_is_bot(Some(me.is_bot))?;
                s.save()
            })??;
            *lock(&self.inner.me) = Some(me.clone());
            Ok(me)
        }
        .await;
        if result.is_ok() {
            self.initialize_now().await;
        }
        if result.is_err() {
            // A failing start disconnects (keeping the handlers), so start can be called again.
            self.shutdown(false).await;
        }
        result
    }

    /// Stops the handlers, disconnects and saves the session.
    ///
    /// Updates already queued are handled first, with the session still connected. A handler may
    /// call `stop` itself. The handlers are removed (but the disconnect handler,
    /// and all of them on a `no_updates` client): add them again before restarting.
    pub async fn stop(&self) {
        self.shutdown(true).await;
    }

    /// Initializes a connected client: handles the updates missed while offline (unless skipped)
    /// and starts the updates watchdog. [`Client::start`] does it after logging in; call it after
    /// [`Client::connect`] and a manual login.
    ///
    /// Fails with [`ClientError::NotConnected`] on a disconnected client and
    /// [`ClientError::AlreadyInitialized`] on an initialized one.
    pub async fn initialize(&self) -> Result<(), ClientError> {
        if self.inner.session.read().await.is_none() {
            return Err(ClientError::NotConnected);
        }
        if self.is_initialized() {
            return Err(ClientError::AlreadyInitialized);
        }
        self.initialize_now().await;
        Ok(())
    }

    async fn initialize_now(&self) {
        if !self.inner.config.no_updates {
            // The workers, then the gaps recovered.
            self.start_workers();
            if !self.inner.config.skip_updates {
                match self.recover_gaps().await {
                    Ok((messages, others)) => tracing::info!(
                        messages,
                        others,
                        "recovered the updates missed while offline"
                    ),
                    // Best effort: the client works without them.
                    Err(e) => tracing::warn!(error = %e, "unable to recover the missed updates"),
                }
            }
            self.start_watchdog();
        }
        self.inner
            .initialized
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// Whether the client is initialized.
    pub fn is_initialized(&self) -> bool {
        self.inner
            .initialized
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Terminates an initialized client, keeping it connected: saves the session, handles the
    /// updates already queued, removes the handlers (as [`Client::stop`]), stops the file transfer
    /// and other data center sessions and the updates watchdog.
    ///
    /// Fails with [`ClientError::NotInitialized`] if it is not initialized.
    pub async fn terminate(&self) -> Result<(), ClientError> {
        if !self.is_initialized() {
            return Err(ClientError::NotInitialized);
        }
        self.finish_takeout().await?;
        if let Some(storage) = lock(&self.inner.storage).as_mut() {
            storage.save()?;
        }
        self.stop_workers(true).await;
        self.stop_other_sessions().await;
        if let Some(task) = lock(&self.inner.watchdog).take() {
            if Some(task.id()) != tokio::task::try_id() {
                task.abort();
            }
        }
        if !self.inner.config.no_updates && self.inner.session.read().await.is_some() {
            // Updates keep coming while connected: queued until the next initialize.
            self.open_queue();
        }
        self.inner
            .initialized
            .store(false, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }

    /// Disconnects a client that is not initialized: stops the session and saves the storage; the
    /// handlers are kept.
    ///
    /// Fails with [`ClientError::NotConnected`] on a disconnected client and
    /// [`ClientError::AlreadyInitialized`] on an initialized one (terminate
    /// it first, or use [`Client::stop`]).
    pub async fn disconnect(&self) -> Result<(), ClientError> {
        if self.inner.session.read().await.is_none() {
            return Err(ClientError::NotConnected);
        }
        if self.is_initialized() {
            return Err(ClientError::AlreadyInitialized);
        }
        self.shutdown(false).await;
        Ok(())
    }

    /// The takeout session in use: see [`ClientConfig::takeout`].
    pub fn takeout_id(&self) -> Option<i64> {
        *lock(&self.inner.takeout_id)
    }

    /// Finishes the takeout session, if any.
    async fn finish_takeout(&self) -> Result<(), ClientError> {
        let Some(id) = self.takeout_id() else {
            return Ok(());
        };
        self.invoke(&functions::account::FinishTakeoutSession { success: false })
            .await?;
        lock(&self.inner.takeout_id).take();
        tracing::info!(id, "takeout session finished");
        Ok(())
    }

    /// Ends the handler workers once the updates already queued are handled; `drop_handlers` then
    /// removes the handlers.
    async fn stop_workers(&self, drop_handlers: bool) {
        // Closing the queue ends the workers once it is drained.
        lock(&self.inner.queue).take();
        lock(&self.inner.idle_queue).take();
        let workers: Vec<JoinHandle<()>> = lock(&self.inner.workers).drain(..).collect();
        let current = tokio::task::try_id();
        for worker in workers {
            if Some(worker.id()) != current {
                let _ = worker.await;
            }
        }
        if drop_handlers && !self.inner.config.no_updates {
            // Stopping drops the handlers (those of a client with updates): they
            // are added again before a restart.
            let mut dispatcher = self
                .inner
                .dispatcher
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            Arc::make_mut(&mut dispatcher).reset();
        }
    }

    /// Stops the file transfer and other data center sessions.
    async fn stop_other_sessions(&self) {
        let mut media: Vec<Session> = self
            .inner
            .media_sessions
            .lock()
            .await
            .drain()
            .map(|(_, s)| s)
            .collect();
        media.extend(self.inner.dc_sessions.lock().await.drain().map(|(_, s)| s));
        for session in media {
            session.stop().await;
        }
    }

    /// Stops the tasks and the session and saves the storage; `drop_handlers` is
    /// `terminate` (stop) as opposed to `disconnect` alone (a failed start or connect, which keeps
    /// the handlers).
    pub(crate) async fn shutdown(&self, drop_handlers: bool) {
        if drop_handlers {
            // Terminates without failing.
            if let Err(e) = self.finish_takeout().await {
                tracing::warn!(error = %e, "unable to finish the takeout session");
            }
        }
        lock(&self.inner.takeout_id).take();
        if let Some(task) = lock(&self.inner.watchdog).take() {
            if Some(task.id()) != tokio::task::try_id() {
                task.abort();
            }
        }
        if let Some(task) = lock(&self.inner.updates_task).take() {
            task.abort();
        }
        self.stop_workers(drop_handlers).await;
        if let Some(task) = lock(&self.inner.disconnect_task).take() {
            if Some(task.id()) != tokio::task::try_id() {
                task.abort();
            }
        }
        self.stop_other_sessions().await;
        let session = self.inner.session.write().await.take();
        if let Some(session) = session {
            let was_started = session.is_started();
            session.stop().await;
            if was_started {
                self.call_disconnect_handler().await;
            }
        }
        if let Some(mut storage) = lock(&self.inner.storage).take() {
            if let Err(e) = storage.save() {
                tracing::warn!(error = %e, "unable to save the session");
            }
        }
        self.inner
            .initialized
            .store(false, std::sync::atomic::Ordering::SeqCst);
    }

    /// Sends a raw request.
    ///
    /// The users and chats of the result are cached, so later requests can use them. With
    /// [`ClientConfig::no_updates`] the request is wrapped in `invokeWithoutUpdates`.
    pub async fn invoke<R: RemoteCall>(&self, request: &R) -> Result<R::Return, ClientError> {
        let session = self.session().await?;
        self.invoke_on(&session, request, None).await
    }

    /// [`Client::invoke`] with another flood wait threshold for this request: negative waits out
    /// every flood wait.
    pub async fn invoke_with_sleep_threshold<R: RemoteCall>(
        &self,
        request: &R,
        sleep_threshold: i64,
    ) -> Result<R::Return, ClientError> {
        let session = self.session().await?;
        self.invoke_on(&session, request, Some(sleep_threshold))
            .await
    }

    /// Invokes on `session`: wrapped in invokeWithoutUpdates for `no_updates`
    /// clients, with the peers of the result cached.
    pub(crate) async fn invoke_on<R: RemoteCall>(
        &self,
        session: &Session,
        request: &R,
        sleep_threshold: Option<i64>,
    ) -> Result<R::Return, ClientError> {
        let mut policy = session.config().retry.clone();
        if let Some(threshold) = sleep_threshold {
            policy.sleep_threshold = threshold;
        }
        let timeout = session.config().request_timeout;
        self.invoke_with_policy(session, request, &policy, timeout)
            .await
    }

    /// [`Client::invoke`] without retries, failing after `timeout`.
    ///
    /// For requests that must not reach Telegram twice, such as making a chat: after a timeout, a
    /// lost connection or a server error (500, 503) Telegram may have done it all the same, so
    /// check before sending it again. Flood waits up to [`ClientConfig::sleep_threshold`] are still
    /// waited out, because Telegram refused those requests.
    pub async fn invoke_once<R: RemoteCall>(
        &self,
        request: &R,
        timeout: Duration,
    ) -> Result<R::Return, ClientError> {
        let session = self.session().await?;
        let policy = RetryPolicy {
            retries: 0,
            ..session.config().retry.clone()
        };
        self.invoke_with_policy(&session, request, &policy, timeout)
            .await
    }

    /// [`Client::invoke_on`] with its retry policy and timeout.
    async fn invoke_with_policy<R: RemoteCall>(
        &self,
        session: &Session,
        request: &R,
        policy: &RetryPolicy,
        timeout: Duration,
    ) -> Result<R::Return, ClientError> {
        // The request goes in invokeWithoutUpdates, then in invokeWithTakeout.
        let takeout = self.takeout_id();
        let result = match (self.inner.config.no_updates, takeout) {
            (true, None) => {
                let wrapped = functions::InvokeWithoutUpdates { query: request };
                internal(
                    Internal::ClientWrapper,
                    session.invoke_with(&wrapped, policy, timeout),
                )
                .await?
            }
            (true, Some(takeout_id)) => {
                let query = functions::InvokeWithoutUpdates { query: request };
                let wrapped = functions::InvokeWithTakeout {
                    takeout_id,
                    query: &query,
                };
                internal(
                    Internal::ClientWrapper,
                    session.invoke_with(&wrapped, policy, timeout),
                )
                .await?
            }
            (false, Some(takeout_id)) => {
                let wrapped = functions::InvokeWithTakeout {
                    takeout_id,
                    query: request,
                };
                internal(
                    Internal::ClientWrapper,
                    session.invoke_with(&wrapped, policy, timeout),
                )
                .await?
            }
            (false, None) => session.invoke_with(request, policy, timeout).await?,
        };
        let (mut users, mut chats) = (Vec::new(), Vec::new());
        result.collect_peers(&mut users, &mut chats);
        if !users.is_empty() || !chats.is_empty() {
            // The request was executed: a cache failure must not turn it into an error.
            if let Err(e) = self.fetch_peers(users, chats) {
                tracing::warn!(error = %e, "unable to cache the peers of a result");
            }
        }
        Ok(result)
    }

    /// A message of the message cache (filled by every message parsed with the client).
    pub fn cached_message(&self, chat_id: i64, message_id: i32) -> Option<Message> {
        lock(&self.inner.message_cache)
            .get(&(chat_id, message_id))
            .map(|message| Message::clone(message))
    }

    /// Moves the session to another data center with a new auth key.
    pub(crate) async fn switch_dc(&self, dc_id: i32) -> Result<(), ClientError> {
        if let Some(session) = self.inner.session.write().await.take() {
            session.stop().await;
        }
        if let Some(task) = lock(&self.inner.updates_task).take() {
            task.abort();
        }
        let test_mode = self.with_storage(|s| s.test_mode())??;
        let generated = self.generate_key(dc_id, test_mode).await?;
        self.with_storage(|s| {
            s.set_dc_id(dc_id)?;
            s.set_auth_key(Some(generated.auth_key.to_bytes()))
        })??;
        self.start_session(
            dc_id,
            test_mode,
            generated.auth_key,
            Some(generated.first_salt),
        )
        .await
    }

    /// Logs a bot in with its token, following USER_MIGRATE.
    pub async fn sign_in_bot(&self, bot_token: &str) -> Result<User, ClientError> {
        let mut migrations = 0;
        loop {
            let request = functions::auth::ImportBotAuthorization {
                flags: 0,
                api_id: self.inner.config.api_id,
                api_hash: self.inner.config.api_hash.clone(),
                bot_auth_token: bot_token.to_string(),
            };
            match self.invoke(&request).await {
                Ok(enums::auth::Authorization::Authorization(a)) => {
                    let user = User::from_raw(&a.user)
                        .ok_or(ClientError::UnexpectedAnswer("empty user"))?;
                    self.fetch_peers(std::slice::from_ref(&a.user), &[])?;
                    self.with_storage(|s| {
                        s.set_user_id(Some(user.id))?;
                        s.set_is_bot(Some(true))
                    })??;
                    return Ok(user);
                }
                Ok(_) => {
                    return Err(ClientError::UnexpectedAnswer(
                        "auth.authorizationSignUpRequired for a bot",
                    ))
                }
                Err(e) => match migration_dc(&e, &[RpcErrorKind::UserMigrate]) {
                    Some(dc) if migrations < MAX_MIGRATIONS => {
                        migrations += 1;
                        self.switch_dc(dc).await?;
                    }
                    _ => return Err(e),
                },
            }
        }
    }

    /// Caches users and chats; returns whether any was "min".
    pub fn fetch_peers<'a>(
        &self,
        users: impl IntoIterator<Item = &'a enums::User>,
        chats: impl IntoIterator<Item = &'a enums::Chat>,
    ) -> Result<bool, ClientError> {
        let mut is_min = false;
        let mut peers = Vec::new();
        let mut usernames = Vec::new();
        let lower = |s: &Option<String>| s.as_ref().map(|u| u.to_lowercase());
        for user in users {
            let enums::User::User(u) = user else { continue };
            if u.min {
                is_min = true;
                continue;
            }
            let all: Vec<String> = u
                .usernames
                .iter()
                .flatten()
                .map(|enums::Username::Username(n)| n.username.to_lowercase())
                .collect();
            if all.len() > 1 {
                usernames.extend(all.iter().map(|n| (u.id, n.clone())));
            }
            peers.push(PeerRecord {
                id: u.id,
                access_hash: u.access_hash.unwrap_or(0),
                kind: if u.bot { PeerKind::Bot } else { PeerKind::User },
                username: lower(&u.username).or_else(|| all.first().cloned()),
                phone_number: u.phone.clone(),
            });
        }
        for chat in chats {
            let record = match chat {
                enums::Chat::Chat(c) => PeerRecord {
                    id: c.id.wrapping_neg(),
                    access_hash: 0,
                    kind: PeerKind::Group,
                    username: None,
                    phone_number: None,
                },
                enums::Chat::ChatForbidden(c) => PeerRecord {
                    id: c.id.wrapping_neg(),
                    access_hash: 0,
                    kind: PeerKind::Group,
                    username: None,
                    phone_number: None,
                },
                enums::Chat::Channel(c) => {
                    if c.min {
                        is_min = true;
                        continue;
                    }
                    let all: Vec<String> = c
                        .usernames
                        .iter()
                        .flatten()
                        .map(|enums::Username::Username(n)| n.username.to_lowercase())
                        .collect();
                    if all.len() > 1 {
                        usernames.extend(all.iter().map(|n| (get_channel_id(c.id), n.clone())));
                    }
                    PeerRecord {
                        id: get_channel_id(c.id),
                        access_hash: c.access_hash.unwrap_or(0),
                        kind: if c.broadcast {
                            PeerKind::Channel
                        } else {
                            PeerKind::Supergroup
                        },
                        username: lower(&c.username).or_else(|| all.first().cloned()),
                        phone_number: None,
                    }
                }
                enums::Chat::ChannelForbidden(c) => PeerRecord {
                    id: get_channel_id(c.id),
                    access_hash: c.access_hash,
                    kind: if c.broadcast {
                        PeerKind::Channel
                    } else {
                        PeerKind::Supergroup
                    },
                    username: None,
                    phone_number: None,
                },
                _ => continue,
            };
            peers.push(record);
        }
        self.with_storage(|s| {
            s.update_peers(&peers)?;
            s.update_usernames(&usernames)?;
            // Committed once a second at most, also without updates to trigger it.
            s.flush_due()
        })??;
        if !peers.is_empty() || !usernames.is_empty() {
            self.schedule_flush();
        }
        Ok(is_min)
    }

    /// Commits the storage a second from now, unless a commit is scheduled already: what the last
    /// requests cached reaches the disk even when the account goes quiet.
    fn schedule_flush(&self) {
        use std::sync::atomic::Ordering;
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return;
        };
        if self.inner.flush_scheduled.swap(true, Ordering::SeqCst) {
            return;
        }
        let weak = Arc::downgrade(&self.inner);
        runtime.spawn(async move {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if let Some(inner) = weak.upgrade() {
                inner.flush_scheduled.store(false, Ordering::SeqCst);
                let _ = Client { inner }.with_storage(|s| s.flush_due());
            }
        });
    }

    /// The input peer of a chat: from the cache, then from Telegram.
    pub async fn resolve_peer(
        &self,
        peer: impl Into<PeerRef>,
    ) -> Result<enums::InputPeer, ClientError> {
        match peer.into() {
            PeerRef::Me => Ok(enums::InputPeer::InputPeerSelf),
            PeerRef::Id(id) => {
                if let Ok(Ok(p)) = self.with_storage(|s| s.get_peer_by_id(id)) {
                    return Ok(p);
                }
                match get_peer_type(id) {
                    Some(PeerType::User) => {
                        let users = self
                            .invoke(&functions::users::GetUsers {
                                id: vec![types::InputUser {
                                    user_id: id,
                                    access_hash: 0,
                                }
                                .into()],
                            })
                            .await?;
                        self.fetch_peers(&users, &[])?;
                    }
                    Some(PeerType::Chat) => return Ok(types::InputPeerChat { chat_id: -id }.into()),
                    Some(PeerType::Channel) => {
                        // invoke() caches the channel.
                        self.invoke(&functions::channels::GetChannels {
                            id: vec![types::InputChannel {
                                channel_id: get_channel_id(id),
                                access_hash: 0,
                            }
                            .into()],
                        })
                        .await?;
                    }
                    None => return Err(ClientError::PeerNotFound(id.to_string())),
                }
                self.with_storage(|s| s.get_peer_by_id(id))?
                    .map_err(|_| ClientError::PeerNotFound(id.to_string()))
            }
            PeerRef::Name(name) => {
                let name = name.trim_start_matches('@').to_lowercase();
                if let Ok(Ok(p)) = self.with_storage(|s| s.get_peer_by_username(&name)) {
                    return Ok(p);
                }
                if let Ok(Ok(p)) = self.with_storage(|s| s.get_peer_by_phone_number(&name)) {
                    return Ok(p);
                }
                let resolved = self
                    .invoke(&functions::contacts::ResolveUsername {
                        username: name.clone(),
                        referer: None,
                    })
                    .await?;
                // invoke() cached its users and chats.
                let enums::contacts::ResolvedPeer::ResolvedPeer(r) = resolved;
                let id = crate::utils::peer_id(&r.peer);
                self.with_storage(|s| s.get_peer_by_id(id))?
                    .map_err(|_| ClientError::PeerNotFound(name))
            }
        }
    }

    /// The logged-in account.
    pub async fn get_me(&self) -> Result<User, ClientError> {
        let users = self
            .invoke(&functions::users::GetUsers {
                id: vec![enums::InputUser::InputUserSelf],
            })
            .await?;
        self.fetch_peers(&users, &[])?;
        users
            .first()
            .and_then(User::from_raw)
            .ok_or(ClientError::UnexpectedAnswer(
                "users.getUsers returned no user",
            ))
    }

    /// The users that can be mentioned, the ones the session knows and the ones Telegram tells
    /// about now. The unknown ones are asked for in one users.getUsers (in increasing id order); if
    /// Telegram refuses it, up to five are asked for one by one, more are left unreachable.
    pub async fn reachable_users(
        &self,
        user_ids: std::collections::BTreeSet<i64>,
    ) -> Result<std::collections::HashSet<i64>, ClientError> {
        const ONE_BY_ONE: usize = 5;
        let known = |ids: &mut dyn Iterator<Item = i64>| -> std::collections::HashSet<i64> {
            ids.filter(|id| matches!(self.with_storage(|s| s.get_peer_by_id(*id)), Ok(Ok(_))))
                .collect()
        };
        let user_ids: Vec<i64> = user_ids.into_iter().filter(|id| *id > 0).collect();
        let mut reachable = known(&mut user_ids.iter().copied());
        let unknown: Vec<i64> = user_ids
            .into_iter()
            .filter(|id| !reachable.contains(id))
            .collect();
        if unknown.is_empty() {
            return Ok(reachable);
        }
        let ask = |ids: &[i64]| {
            let id = ids
                .iter()
                .map(|&user_id| {
                    types::InputUser {
                        user_id,
                        access_hash: 0,
                    }
                    .into()
                })
                .collect();
            async move {
                let users = self.invoke(&functions::users::GetUsers { id }).await?;
                self.fetch_peers(&users, &[])
            }
        };
        match ask(&unknown).await {
            Ok(_) => {}
            Err(e) if e.rpc().is_some_and(|r| r.code == 400) => {
                if 1 < unknown.len() && unknown.len() <= ONE_BY_ONE {
                    for id in &unknown {
                        match ask(std::slice::from_ref(id)).await {
                            Ok(_) => {}
                            Err(e) if e.rpc().is_some_and(|r| r.code == 400) => {}
                            Err(e) => return Err(e),
                        }
                    }
                }
            }
            Err(e) => return Err(e),
        }
        reachable.extend(known(&mut unknown.into_iter()));
        Ok(reachable)
    }

    /// The entities but the mentions of users that can't be reached ([`Client::reachable_users`]),
    /// which must not keep a message from being copied.
    pub async fn reachable_entities(
        &self,
        entities: &[MessageEntity],
    ) -> Result<Vec<MessageEntity>, ClientError> {
        let mentioned = entities
            .iter()
            .filter(|e| e.kind == crate::types::MessageEntityType::TextMention)
            .filter_map(|e| e.user_id)
            .collect();
        let reachable = self.reachable_users(mentioned).await?;
        Ok(entities
            .iter()
            .filter(|e| {
                e.kind != crate::types::MessageEntityType::TextMention
                    || e.user_id.is_some_and(|id| reachable.contains(&id))
            })
            .cloned()
            .collect())
    }

    pub(crate) fn parse_text(
        &self,
        text: &str,
        options: &SendOptions,
    ) -> Result<(String, Option<Vec<enums::MessageEntity>>), ClientError> {
        let parsed = match &options.entities {
            Some(entities) => parser::ParsedText {
                text: text.to_string(),
                entities: entities.clone(),
            },
            None => parser::parse(text, options.parse_mode.unwrap_or(self.parse_mode()))?,
        };
        let raw: Vec<enums::MessageEntity> = parsed
            .entities
            .iter()
            .filter_map(|e| {
                e.to_raw(
                    |user_id| match self.with_storage(|s| s.get_peer_by_id(user_id)) {
                        Ok(Ok(enums::InputPeer::InputPeerUser(u))) => Some(
                            types::InputUser {
                                user_id: u.user_id,
                                access_hash: u.access_hash,
                            }
                            .into(),
                        ),
                        _ => None,
                    },
                )
            })
            .collect();
        Ok((parsed.text, (!raw.is_empty()).then_some(raw)))
    }

    /// A keyboard as Telegram takes it, resolving the users of its buttons.
    pub async fn reply_markup_to_raw(
        &self,
        markup: Option<&crate::types::ReplyMarkup>,
    ) -> Result<Option<enums::ReplyMarkup>, ClientError> {
        let Some(markup) = markup else {
            return Ok(None);
        };
        let mut users = Vec::new();
        for peer in markup.peers() {
            let user = match self.resolve_peer(peer.clone()).await? {
                enums::InputPeer::InputPeerSelf => enums::InputUser::InputUserSelf,
                enums::InputPeer::InputPeerUser(u) => types::InputUser {
                    user_id: u.user_id,
                    access_hash: u.access_hash,
                }
                .into(),
                _ => return Err(ClientError::PeerNotFound(format!("{peer:?} is not a user"))),
            };
            users.push((peer, user));
        }
        let resolve = |peer: &PeerRef| {
            users
                .iter()
                .find(|(p, _)| p == peer)
                .map(|(_, u)| u.clone())
        };
        markup.to_raw(&resolve).map(Some)
    }

    /// Sends a text message.
    pub async fn send_message(
        &self,
        chat: impl Into<PeerRef>,
        text: &str,
        options: SendOptions,
    ) -> Result<Message, ClientError> {
        let chat = chat.into();
        let peer = self.resolve_peer(chat.clone()).await?;
        let (message, entities) = self.parse_text(text, &options)?;
        let reply_to = self.reply_to(&peer, (&options).into()).await?;
        let request = functions::messages::SendMessage {
            no_webpage: options.disable_web_page_preview,
            silent: options.disable_notification,
            background: false,
            clear_draft: false,
            noforwards: options.protect_content,
            update_stickersets_order: false,
            invert_media: options.invert_media,
            allow_paid_floodskip: options.allow_paid_broadcast,
            peer: peer.clone(),
            reply_to,
            message: message.clone(),
            random_id: random_id(),
            reply_markup: self
                .reply_markup_to_raw(options.reply_markup.as_ref())
                .await?,
            entities: entities.clone(),
            schedule_date: options.schedule_date,
            schedule_repeat_period: None,
            send_as: None,
            quick_reply_shortcut: None,
            effect: options.message_effect_id,
            allow_paid_stars: None,
            suggested_post: None,
            rich_message: None,
        };
        let business = options.business_connection_id.as_deref();
        let result = self.invoke_through(business, &request, None).await?;
        if let enums::Updates::UpdateShortSentMessage(u) = &result {
            // Only the id, date and entities come back: the rest is what was sent.
            let chat_id = match &chat {
                PeerRef::Id(id) => Some(*id),
                _ => crate::utils::input_peer_id(&peer).or_else(|| self.me().map(|m| m.id)),
            };
            let entities = u.entities.clone().or(entities).unwrap_or_default();
            return Ok(Message {
                id: u.id,
                chat: chat_id.map(minimal_chat).map(Box::new),
                from_user: self.me(),
                date: u.date,
                text: Some(message).filter(|t| !t.is_empty()),
                entities: entities.iter().map(MessageEntity::from_raw).collect(),
                outgoing: u.out,
                silent: options.disable_notification,
                reply_to_message_id: options.reply_to_message_id,
                has_protected_content: options.protect_content,
                scheduled: options.schedule_date.is_some(),
                reply_markup: options.reply_markup.clone(),
                ..Message::default()
            });
        }
        let mut message = self
            .message_from_updates(&result, false)
            .await?
            .ok_or(ClientError::UnexpectedAnswer("no message in the answer"))?;
        message.business_connection_id = message
            .business_connection_id
            .or(options.business_connection_id);
        Ok(message)
    }

    /// Edits the text of a message.
    pub async fn edit_message_text(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        text: &str,
        options: SendOptions,
    ) -> Result<Message, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let (message, entities) = self.parse_text(text, &options)?;
        let request = functions::messages::EditMessage {
            no_webpage: options.disable_web_page_preview,
            invert_media: options.invert_media,
            peer,
            id: message_id,
            message: Some(message),
            media: None,
            reply_markup: self
                .reply_markup_to_raw(options.reply_markup.as_ref())
                .await?,
            entities,
            schedule_date: None,
            schedule_repeat_period: None,
            quick_reply_shortcut_id: None,
            rich_message: None,
        };
        let business = options.business_connection_id.as_deref();
        let result = self.invoke_through(business, &request, None).await?;
        self.message_from_updates(&result, true)
            .await?
            .ok_or(ClientError::UnexpectedAnswer(
                "no edited message in the answer",
            ))
    }

    /// Deletes messages; returns how many were deleted.
    pub async fn delete_messages(
        &self,
        chat: impl Into<PeerRef>,
        ids: Vec<i32>,
        revoke: bool,
    ) -> Result<i32, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let affected = match peer {
            enums::InputPeer::InputPeerChannel(c) => {
                let channel = types::InputChannel {
                    channel_id: c.channel_id,
                    access_hash: c.access_hash,
                };
                self.invoke(&functions::channels::DeleteMessages {
                    channel: channel.into(),
                    id: ids,
                })
                .await?
            }
            _ => {
                self.invoke(&functions::messages::DeleteMessages { revoke, id: ids })
                    .await?
            }
        };
        let enums::messages::AffectedMessages::AffectedMessages(a) = affected;
        Ok(a.pts_count)
    }

    /// The (new or edited) message of an `Updates` answer, parsed as for the
    /// send and edit methods (`replies=1`: the replied message is read; scheduled messages are
    /// marked).
    pub(crate) async fn message_from_updates(
        &self,
        updates: &enums::Updates,
        edited: bool,
    ) -> Result<Option<Message>, ClientError> {
        let (list, users, chats) = match updates {
            enums::Updates::Updates(u) => (&u.updates, &u.users, &u.chats),
            enums::Updates::UpdatesCombined(u) => (&u.updates, &u.users, &u.chats),
            _ => return Ok(None),
        };
        // invoke() cached the peers already.
        let users: HashMap<i64, enums::User> =
            users.iter().map(|u| (user_id(u), u.clone())).collect();
        let chats: HashMap<i64, enums::Chat> = chats
            .iter()
            .filter_map(|c| raw_chat_id(c).map(|id| (id, c.clone())))
            .collect();
        for update in list {
            let (raw, scheduled, connection) = match (update, edited) {
                (enums::Update::UpdateNewMessage(u), false) => (&u.message, false, None),
                (enums::Update::UpdateNewChannelMessage(u), false) => (&u.message, false, None),
                (enums::Update::UpdateNewScheduledMessage(u), false) => (&u.message, true, None),
                (enums::Update::UpdateBotNewBusinessMessage(u), false) => {
                    (&u.message, false, Some(&u.connection_id))
                }
                (enums::Update::UpdateEditMessage(u), true) => (&u.message, false, None),
                (enums::Update::UpdateEditChannelMessage(u), true) => (&u.message, false, None),
                (enums::Update::UpdateBotEditBusinessMessage(u), true) => {
                    (&u.message, false, Some(&u.connection_id))
                }
                _ => continue,
            };
            let mut message = Message::from_raw(raw, &users, &chats);
            message.scheduled |= scheduled;
            message.business_connection_id = connection.cloned();
            return Ok(Some(
                self.complete_message(raw, message, &users, &chats).await,
            ));
        }
        Ok(None)
    }

    async fn updates_loop(&self, mut updates: tokio::sync::mpsc::UnboundedReceiver<Vec<u8>>) {
        while let Some(body) = updates.recv().await {
            match enums::Updates::from_bytes(&body) {
                Ok(u) => self.handle_updates(u).await,
                Err(e) => tracing::warn!(error = %e, "malformed updates"),
            }
            let _ = self.with_storage(|s| s.flush_due());
        }
    }

    /// A filter in front of the updates, as a pyrofork subclass overriding `handle_updates` before
    /// calling `super().handle_updates`: every updates container the session receives goes through
    /// `gate` first, which returns what to handle (it may drop or change updates) or None to drop it
    /// all, before any peer is cached, any update state is saved and any request is made for it (the
    /// difference of a short message, the full peers of a min one). The watchdog counts the updates
    /// it drops as received. None removes it.
    pub fn set_update_gate(&self, gate: Option<UpdateGate>) {
        *lock(&self.inner.update_gate) = gate;
    }

    /// Puts a gate in front of every request this client sends, or removes it with `None`.
    ///
    /// The gate is told about each request before it leaves, in every session of the client:
    /// the account's own, the media sessions, the sessions of other data centers and the
    /// business ones. It sees the request inside its `invokeWithoutUpdates`,
    /// `invokeWithTakeout` and `invokeWithBusinessConnection` wrappers (listed in
    /// [`RequestInfo::wrappers`]). It does not see a session's start (`initConnection`) nor
    /// its pings, nor the acknowledgements and the key exchange of a new data center session
    /// (protocol traffic, not API requests). It can be replaced while the client runs, and the
    /// sessions already open follow. A request already past the gate (waiting out a flood wait or
    /// a retry) is still sent.
    ///
    /// [`RequestInfo::internal`] says where the library took part. `DcAuthorization` marks a
    /// request pyrorust sends itself (the authorization export and import for another data
    /// center). `ClientWrapper` (`no_updates`, takeout) and `BusinessConnection` vouch only for
    /// the wrapper listed in [`RequestInfo::wrappers`]: `id` is still the application's own
    /// request and must be judged on its own. Do not allow a request just because `internal`
    /// is set.
    ///
    /// pyrorust does not interpret the answer: `Err(reason)` blocks the request and `Ok(())`
    /// lets it through. A blocked request fails with
    /// `ClientError::Invocation(InvocationError::Blocked { .. })` and never reaches Telegram.
    /// It is not retried.
    ///
    /// [`RequestInfo::wrappers`]: crate::RequestInfo::wrappers
    /// [`RequestInfo::internal`]: crate::RequestInfo::internal
    pub fn set_request_gate(&self, gate: Option<RequestGate>) {
        self.inner.request_gate.set(gate);
    }

    /// Whether a new channel message that came with "min" peers gets the full ones first
    /// (`updates.getChannelDifference` for that message; on by default, as pyrofork). Off is a
    /// pyrofork subclass whose `fetch_peers` returns False: the update is handled with the min
    /// peers, without the request.
    pub fn set_full_min_peers(&self, on: bool) {
        self.inner
            .full_min_peers
            .store(on, std::sync::atomic::Ordering::Relaxed);
    }

    /// Caches peers, keeps the update state, and hands the updates to the handler workers (or runs
    /// the handlers in the calling task when there are no workers: not connected, or `no_updates`).
    pub async fn handle_updates(&self, updates: enums::Updates) {
        *lock(&self.inner.last_update) = std::time::Instant::now();
        let gate = lock(&self.inner.update_gate).clone();
        let updates = match gate {
            Some(gate) => match gate(updates) {
                Some(updates) => updates,
                None => return,
            },
            None => updates,
        };
        let mut queue: Vec<RawUpdate> = Vec::new();
        match updates {
            enums::Updates::Updates(u) => {
                self.queue_updates(u.updates, u.users, u.chats, u.date, &mut queue)
                    .await
            }
            enums::Updates::UpdatesCombined(u) => {
                self.queue_updates(u.updates, u.users, u.chats, u.date, &mut queue)
                    .await
            }
            enums::Updates::UpdateShort(u) => queue.push(RawUpdate {
                update: u.update,
                users: HashMap::new(),
                chats: HashMap::new(),
            }),
            enums::Updates::UpdateShortMessage(u) => {
                self.short_update(u.pts, u.pts_count, u.date, &mut queue)
                    .await
            }
            enums::Updates::UpdateShortChatMessage(u) => {
                self.short_update(u.pts, u.pts_count, u.date, &mut queue)
                    .await
            }
            enums::Updates::UpdatesTooLong => tracing::info!("updatesTooLong"),
            enums::Updates::UpdateShortSentMessage(_) => {}
        }
        let sender = lock(&self.inner.queue).clone();
        for raw in queue {
            match &sender {
                Some(tx) => {
                    let _ = tx.send(raw);
                }
                None => {
                    let parsed = self.parse_update(&raw).await;
                    self.dispatch(&raw, parsed.as_ref()).await;
                }
            }
        }
    }

    async fn queue_updates(
        &self,
        updates: Vec<enums::Update>,
        users: Vec<enums::User>,
        chats: Vec<enums::Chat>,
        date: i32,
        queue: &mut Vec<RawUpdate>,
    ) {
        let is_min = match self.fetch_peers(&users, &chats) {
            Ok(is_min) => is_min,
            Err(e) => {
                tracing::warn!(error = %e, "unable to cache peers");
                false
            }
        };
        let mut users: HashMap<i64, enums::User> =
            users.iter().map(|u| (user_id(u), u.clone())).collect();
        let mut chats: HashMap<i64, enums::Chat> = chats
            .iter()
            .filter_map(|c| raw_chat_id(c).map(|id| (id, c.clone())))
            .collect();
        for update in updates {
            if is_min
                && self
                    .inner
                    .full_min_peers
                    .load(std::sync::atomic::Ordering::Relaxed)
            {
                if let enums::Update::UpdateNewChannelMessage(u) = &update {
                    self.full_peers(u, &mut users, &mut chats).await;
                }
            }
            if let Some((channel, pts)) = pts_of(&update) {
                let id = channel.map_or(0, get_channel_id);
                let state = UpdateState {
                    id,
                    pts: Some(pts),
                    qts: None,
                    date: Some(date),
                    seq: None,
                };
                let _ = self.with_storage(|s| s.update_state(state));
            }
            queue.push(RawUpdate {
                update,
                users: users.clone(),
                chats: chats.clone(),
            });
        }
    }

    /// The full users and chats of a channel message that came with "min" ones. Failures leave the
    /// min peers: the update is handled anyway.
    async fn full_peers(
        &self,
        update: &types::UpdateNewChannelMessage,
        users: &mut HashMap<i64, enums::User>,
        chats: &mut HashMap<i64, enums::Chat>,
    ) {
        // As pyrofork: any message but an empty one, service messages included.
        let (id, peer) = match &update.message {
            enums::Message::Message(m) => (m.id, &m.peer_id),
            enums::Message::MessageService(m) => (m.id, &m.peer_id),
            enums::Message::MessageEmpty(_) => return,
        };
        let enums::Peer::PeerChannel(peer) = peer else {
            return;
        };
        let channel = match self.resolve_peer(get_channel_id(peer.channel_id)).await {
            Ok(enums::InputPeer::InputPeerChannel(c)) => types::InputChannel {
                channel_id: c.channel_id,
                access_hash: c.access_hash,
            },
            Ok(_) => return,
            Err(e) => {
                tracing::debug!(error = %e, "unable to resolve the channel of a min update");
                return;
            }
        };
        let request = functions::updates::GetChannelDifference {
            force: false,
            channel: channel.into(),
            filter: types::ChannelMessagesFilter {
                exclude_new_messages: false,
                ranges: vec![types::MessageRange {
                    min_id: id,
                    max_id: id,
                }
                .into()],
            }
            .into(),
            pts: update.pts.saturating_sub(update.pts_count),
            limit: update.pts,
        };
        let (new_users, new_chats) = match self.invoke(&request).await {
            Ok(enums::updates::ChannelDifference::ChannelDifference(d)) => (d.users, d.chats),
            Ok(enums::updates::ChannelDifference::ChannelDifferenceTooLong(d)) => {
                (d.users, d.chats)
            }
            Ok(enums::updates::ChannelDifference::ChannelDifferenceEmpty(_)) => return,
            Err(e) => {
                tracing::debug!(error = %e, "unable to get the full peers of a min update");
                return;
            }
        };
        users.extend(new_users.into_iter().map(|u| (user_id(&u), u)));
        chats.extend(
            new_chats
                .into_iter()
                .filter_map(|c| raw_chat_id(&c).map(|id| (id, c))),
        );
    }

    /// Starts the updates watchdog.
    fn start_watchdog(&self) {
        let interval = self.inner.config.updates_watchdog_interval;
        let weak = Arc::downgrade(&self.inner);
        let task = tokio::spawn(async move {
            loop {
                tokio::time::sleep(interval).await;
                let Some(inner) = weak.upgrade() else { break };
                let client = Client { inner };
                // What the last activity left uncommitted goes to the disk.
                let _ = client.with_storage(|s| s.flush_due());
                let idle = lock(&client.inner.last_update).elapsed();
                if idle > interval {
                    if let Err(e) = client.invoke(&functions::updates::GetState {}).await {
                        // The watchdog goes on: the connection may come back.
                        tracing::warn!(error = %e, "unable to get the update state");
                    }
                }
            }
        });
        if let Some(old) = lock(&self.inner.watchdog).replace(task) {
            old.abort();
        }
    }

    /// Handles the updates missed while offline: for every saved update state, the difference since
    /// it. Returns how many messages and other updates were recovered.
    pub async fn recover_gaps(&self) -> Result<(usize, usize), ClientError> {
        let states = self.with_storage(|s| s.update_states())??;
        let (mut messages, mut others) = (0, 0);
        for state in states {
            let (mut pts, mut date) = (state.pts.unwrap_or(0), state.date.unwrap_or(0));
            let mut prev_pts = 0;
            loop {
                let mut queue = Vec::new();
                let done = if state.id < 0 {
                    let channel = match self.resolve_peer(state.id).await? {
                        enums::InputPeer::InputPeerChannel(c) => types::InputChannel {
                            channel_id: c.channel_id,
                            access_hash: c.access_hash,
                        },
                        _ => break,
                    };
                    let request = functions::updates::GetChannelDifference {
                        force: false,
                        channel: channel.into(),
                        filter: enums::ChannelMessagesFilter::ChannelMessagesFilterEmpty,
                        pts,
                        limit: 10_000,
                    };
                    let diff = match self.invoke(&request).await {
                        Ok(d) => d,
                        Err(e) if is_gap_end(&e) => break,
                        Err(e) => return Err(e),
                    };
                    match diff {
                        enums::updates::ChannelDifference::ChannelDifference(d) => {
                            pts = d.pts;
                            gap_queue(
                                &mut queue,
                                d.new_messages,
                                d.other_updates,
                                &d.users,
                                &d.chats,
                                pts,
                            );
                            true
                        }
                        _ => break,
                    }
                } else {
                    let request = functions::updates::GetDifference {
                        pts,
                        pts_limit: None,
                        pts_total_limit: None,
                        date,
                        qts: 0,
                        qts_limit: None,
                    };
                    let diff = match self.invoke(&request).await {
                        Ok(d) => d,
                        Err(e) if is_gap_end(&e) => break,
                        Err(e) => return Err(e),
                    };
                    match diff {
                        enums::updates::Difference::Difference(d) => {
                            let enums::updates::State::State(s) = &d.state;
                            pts = s.pts;
                            gap_queue(
                                &mut queue,
                                d.new_messages,
                                d.other_updates,
                                &d.users,
                                &d.chats,
                                pts,
                            );
                            true
                        }
                        enums::updates::Difference::DifferenceSlice(d) => {
                            let enums::updates::State::State(s) = &d.intermediate_state;
                            pts = s.pts;
                            date = s.date;
                            if prev_pts == pts {
                                break;
                            }
                            prev_pts = pts;
                            gap_queue(
                                &mut queue,
                                d.new_messages,
                                d.other_updates,
                                &d.users,
                                &d.chats,
                                pts,
                            );
                            false
                        }
                        _ => break,
                    }
                };
                for raw in queue {
                    if matches!(raw.update, enums::Update::UpdateNewMessage(_)) {
                        messages += 1;
                    } else {
                        others += 1;
                    }
                    // Not matched on directly: the guard would live across the await below.
                    let sender = lock(&self.inner.queue).clone();
                    match sender {
                        Some(tx) => {
                            let _ = tx.send(raw);
                        }
                        None => {
                            let parsed = self.parse_update(&raw).await;
                            self.dispatch(&raw, parsed.as_ref()).await;
                        }
                    }
                }
                if done {
                    break;
                }
            }
            self.with_storage(|s| s.remove_state(state.id))??;
        }
        Ok((messages, others))
    }

    async fn short_update(&self, pts: i32, pts_count: i32, date: i32, queue: &mut Vec<RawUpdate>) {
        let state = UpdateState {
            id: 0,
            pts: Some(pts),
            qts: None,
            date: Some(date),
            seq: None,
        };
        let _ = self.with_storage(|s| s.update_state(state));
        let request = functions::updates::GetDifference {
            pts: pts.saturating_sub(pts_count),
            pts_limit: None,
            pts_total_limit: None,
            date,
            qts: -1,
            qts_limit: None,
        };
        // Nobody can repeat this request for the caller: without the wait the message is lost.
        let threshold = match self.inner.config.sleep_threshold {
            always if always < 0 => always,
            seconds => seconds.max(SHORT_UPDATE_SLEEP_THRESHOLD),
        };
        let difference = match self.invoke_with_sleep_threshold(&request, threshold).await {
            Ok(d) => d,
            Err(e) => {
                tracing::warn!(error = %e, "unable to get the message of a short update");
                return;
            }
        };
        let (messages, others, users, chats) = match difference {
            enums::updates::Difference::Difference(d) => {
                (d.new_messages, d.other_updates, d.users, d.chats)
            }
            enums::updates::Difference::DifferenceSlice(d) => {
                (d.new_messages, d.other_updates, d.users, d.chats)
            }
            _ => return,
        };
        if let Some(message) = messages.into_iter().next() {
            let users = users.iter().map(|u| (user_id(u), u.clone())).collect();
            let chats = chats
                .iter()
                .filter_map(|c| raw_chat_id(c).map(|id| (id, c.clone())))
                .collect();
            let update = types::UpdateNewMessage {
                message,
                pts,
                pts_count,
            }
            .into();
            queue.push(RawUpdate {
                update,
                users,
                chats,
            });
        } else if let Some(other) = others.into_iter().next() {
            queue.push(RawUpdate {
                update: other,
                users: HashMap::new(),
                chats: HashMap::new(),
            });
        }
    }
}

/// Migrations followed by one login request before giving up.
pub(crate) const MAX_MIGRATIONS: u32 = 5;

/// The data center of a `*_MIGRATE_X` error of one of `kinds`.
pub(crate) fn migration_dc(error: &ClientError, kinds: &[RpcErrorKind]) -> Option<i32> {
    let rpc = error.rpc()?;
    if !kinds.iter().any(|k| rpc.is(*k)) {
        return None;
    }
    i32::try_from(rpc.value?).ok()
}

/// Errors that end the recovery of one update state.
fn is_gap_end(error: &ClientError) -> bool {
    error.rpc().is_some_and(|e| {
        e.is(RpcErrorKind::ChannelPrivate)
            || e.is(RpcErrorKind::ChannelInvalid)
            || e.is(RpcErrorKind::PersistentTimestampOutdated)
            || e.is(RpcErrorKind::PersistentTimestampInvalid)
    })
}

/// Queues the messages (as updateNewMessage, pts_count -1) and other updates of a difference.
fn gap_queue(
    queue: &mut Vec<RawUpdate>,
    messages: Vec<enums::Message>,
    others: Vec<enums::Update>,
    users: &[enums::User],
    chats: &[enums::Chat],
    pts: i32,
) {
    let users: HashMap<i64, enums::User> = users.iter().map(|u| (user_id(u), u.clone())).collect();
    let chats: HashMap<i64, enums::Chat> = chats
        .iter()
        .filter_map(|c| raw_chat_id(c).map(|id| (id, c.clone())))
        .collect();
    for message in messages {
        queue.push(RawUpdate {
            update: types::UpdateNewMessage {
                message,
                pts,
                pts_count: -1,
            }
            .into(),
            users: users.clone(),
            chats: chats.clone(),
        });
    }
    for update in others {
        queue.push(RawUpdate {
            update,
            users: users.clone(),
            chats: chats.clone(),
        });
    }
}

pub(crate) fn user_id(user: &enums::User) -> i64 {
    match user {
        enums::User::User(u) => u.id,
        enums::User::UserEmpty(u) => u.id,
    }
}

pub(crate) fn raw_chat_id(chat: &enums::Chat) -> Option<i64> {
    Some(match chat {
        enums::Chat::Chat(c) => c.id,
        enums::Chat::ChatForbidden(c) => c.id,
        enums::Chat::Channel(c) => c.id,
        enums::Chat::ChannelForbidden(c) => c.id,
        enums::Chat::ChatEmpty(c) => c.id,
        enums::Chat::Community(c) => c.id,
        enums::Chat::CommunityForbidden(c) => c.id,
    })
}

/// (channel id, pts) of an update that carries a pts, as pyrofork saves them: every update with a
/// pts other than 0, in the channel of its message or of its `channel_id`, or in the common box.
fn pts_of(update: &enums::Update) -> Option<(Option<i64>, i32)> {
    use enums::Update as U;
    let (channel, pts) = match update {
        U::UpdateNewMessage(u) => (channel_of(&u.message), u.pts),
        U::UpdateEditMessage(u) => (channel_of(&u.message), u.pts),
        U::UpdateNewChannelMessage(u) => (channel_of(&u.message), u.pts),
        U::UpdateEditChannelMessage(u) => (channel_of(&u.message), u.pts),
        U::UpdateDeleteMessages(u) => (None, u.pts),
        U::UpdateReadHistoryInbox(u) => (None, u.pts),
        U::UpdateReadHistoryOutbox(u) => (None, u.pts),
        U::UpdateWebPage(u) => (None, u.pts),
        U::UpdateReadMessagesContents(u) => (None, u.pts),
        U::UpdateFolderPeers(u) => (None, u.pts),
        U::UpdatePinnedMessages(u) => (None, u.pts),
        U::UpdateMessageWidgetData(u) => (None, u.pts),
        U::UpdateChannelTooLong(u) => (Some(u.channel_id), u.pts?),
        U::UpdateReadChannelInbox(u) => (Some(u.channel_id), u.pts),
        U::UpdateDeleteChannelMessages(u) => (Some(u.channel_id), u.pts),
        U::UpdateChannelWebPage(u) => (Some(u.channel_id), u.pts),
        U::UpdatePinnedChannelMessages(u) => (Some(u.channel_id), u.pts),
        _ => return None,
    };
    // pyrofork's `if pts:` skips a pts of 0, and `channel_id or ...` a channel id of 0.
    (pts != 0).then_some((channel.filter(|&id| id != 0), pts))
}

fn channel_of(message: &enums::Message) -> Option<i64> {
    let peer = match message {
        enums::Message::Message(m) => &m.peer_id,
        enums::Message::MessageService(m) => &m.peer_id,
        enums::Message::MessageEmpty(m) => m.peer_id.as_ref()?,
    };
    match peer {
        enums::Peer::PeerChannel(c) => Some(c.channel_id),
        _ => None,
    }
}

pub(crate) fn minimal_chat(id: i64) -> Chat {
    let kind = match get_peer_type(id) {
        Some(PeerType::Chat) => ChatType::Group,
        Some(PeerType::Channel) => ChatType::Supergroup,
        _ => ChatType::Private,
    };
    Chat::new(id, kind)
}

/// The error of an RPC, if any (helper for matching in user code).
pub fn rpc_error(e: &ClientError) -> Option<&pyrorust_errors::RpcError> {
    match e {
        ClientError::Invocation(InvocationError::Rpc(r)) => Some(r),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::Backlog;

    #[test]
    fn the_backlog_warns_at_each_tenfold_and_again_once_drained() {
        let backlog = Backlog::default();
        let warned: Vec<usize> = [10, 999, 1000, 1001, 5000, 10_000, 9_000, 100_000]
            .into_iter()
            .filter(|&queued| backlog.observe(queued))
            .collect();
        assert_eq!(warned, [1000, 10_000, 100_000]);
        // Nearly empty again: the next thousand warns.
        assert!(!backlog.observe(50));
        assert!(!backlog.observe(999));
        assert!(backlog.observe(1000));
    }
}
