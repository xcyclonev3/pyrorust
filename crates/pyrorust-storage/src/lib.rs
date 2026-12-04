//! Session storage: Storage trait, SQLite and memory backends, pyrofork-compatible session strings.
//!
//! Port of pyrofork's `pyrogram/storage`. [`SqliteStorage`] uses the same
//! schema as pyrofork's `FileStorage`/`MemoryStorage`, so `.session` files
//! and session strings move between pyrofork and pyrorust unchanged.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod session_string;
mod sqlite;

pub use session_string::{export_session_string, parse_session_string, SessionData};
pub use sqlite::SqliteStorage;

use pyrorust_tl::enums;

/// Storage failures.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum StorageError {
    /// The database failed.
    #[error("database error: {0}")]
    Database(String),
    /// No peer with this id, username or phone number (or the username expired).
    #[error("not found: {0}")]
    NotFound(String),
    /// A session string that is not valid base64 or has the wrong size.
    #[error("invalid session string: {0}")]
    InvalidSessionString(&'static str),
    /// A value needed for the session string is not set.
    #[error("{0} is not set")]
    MissingField(&'static str),
    /// A peer row with an unknown type.
    #[error("invalid peer type {0}")]
    InvalidPeerType(String),
}

impl From<rusqlite::Error> for StorageError {
    fn from(e: rusqlite::Error) -> Self {
        StorageError::Database(e.to_string())
    }
}

/// The kind of a cached peer (pyrofork stores it as text).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PeerKind {
    /// A user.
    User,
    /// A bot.
    Bot,
    /// A basic group.
    Group,
    /// A broadcast channel.
    Channel,
    /// A supergroup.
    Supergroup,
}

impl PeerKind {
    /// pyrofork's text for it.
    pub fn as_str(self) -> &'static str {
        match self {
            PeerKind::User => "user",
            PeerKind::Bot => "bot",
            PeerKind::Group => "group",
            PeerKind::Channel => "channel",
            PeerKind::Supergroup => "supergroup",
        }
    }

    /// Parses pyrofork's text.
    pub fn parse(text: &str) -> Result<Self, StorageError> {
        Ok(match text {
            "user" => PeerKind::User,
            "bot" => PeerKind::Bot,
            "group" => PeerKind::Group,
            "channel" => PeerKind::Channel,
            "supergroup" => PeerKind::Supergroup,
            other => return Err(StorageError::InvalidPeerType(other.to_string())),
        })
    }
}

/// A cached peer (pyrofork's `(id, access_hash, type, username, phone_number)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerRecord {
    /// Bot-API style peer id (users > 0, groups < 0, channels < -10^12).
    pub id: i64,
    /// Access hash (0 for basic groups).
    pub access_hash: i64,
    /// Kind of peer.
    pub kind: PeerKind,
    /// Main username, if any.
    pub username: Option<String>,
    /// Phone number, if known.
    pub phone_number: Option<String>,
}

/// The update state of the account (id 0) or of a channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateState {
    /// 0 for the account, the channel's peer id otherwise.
    pub id: i64,
    /// pts.
    pub pts: Option<i32>,
    /// qts.
    pub qts: Option<i32>,
    /// date.
    pub date: Option<i32>,
    /// seq.
    pub seq: Option<i32>,
}

/// `MAX_CHANNEL_ID` of pyrofork's utils: channel peer ids are `MAX_CHANNEL_ID - channel_id`.
pub const MAX_CHANNEL_ID: i64 = -1_000_000_000_000;

/// The input peer for a cached peer (pyrofork `get_input_peer`).
pub fn input_peer(id: i64, access_hash: i64, kind: PeerKind) -> enums::InputPeer {
    use pyrorust_tl::types;
    match kind {
        PeerKind::User | PeerKind::Bot => types::InputPeerUser {
            user_id: id,
            access_hash,
        }
        .into(),
        PeerKind::Group => types::InputPeerChat {
            chat_id: id.wrapping_neg(),
        }
        .into(),
        PeerKind::Channel | PeerKind::Supergroup => types::InputPeerChannel {
            channel_id: MAX_CHANNEL_ID.wrapping_sub(id),
            access_hash,
        }
        .into(),
    }
}

/// Where a client keeps its session (pyrofork's `Storage` interface).
///
/// Setters of the session values write through at once; peer, username and
/// update-state changes may be batched until [`Storage::save`] or
/// [`Storage::flush_due`].
pub trait Storage: Send {
    /// Data center of the session (default 2).
    fn dc_id(&self) -> Result<i32, StorageError>;
    /// Sets the data center.
    fn set_dc_id(&mut self, value: i32) -> Result<(), StorageError>;
    /// api_id the session was made with.
    fn api_id(&self) -> Result<Option<i32>, StorageError>;
    /// Sets the api_id.
    fn set_api_id(&mut self, value: Option<i32>) -> Result<(), StorageError>;
    /// Whether the session is on the test servers.
    fn test_mode(&self) -> Result<bool, StorageError>;
    /// Sets the test mode.
    fn set_test_mode(&mut self, value: bool) -> Result<(), StorageError>;
    /// The authorization key.
    fn auth_key(&self) -> Result<Option<[u8; 256]>, StorageError>;
    /// Sets the authorization key.
    fn set_auth_key(&mut self, value: Option<[u8; 256]>) -> Result<(), StorageError>;
    /// Last save time (unix seconds).
    fn date(&self) -> Result<i64, StorageError>;
    /// Sets the last save time.
    fn set_date(&mut self, value: i64) -> Result<(), StorageError>;
    /// The logged-in user id.
    fn user_id(&self) -> Result<Option<i64>, StorageError>;
    /// Sets the user id.
    fn set_user_id(&mut self, value: Option<i64>) -> Result<(), StorageError>;
    /// Whether the account is a bot.
    fn is_bot(&self) -> Result<Option<bool>, StorageError>;
    /// Sets whether the account is a bot.
    fn set_is_bot(&mut self, value: Option<bool>) -> Result<(), StorageError>;

    /// Caches peers (replacing existing rows).
    fn update_peers(&mut self, peers: &[PeerRecord]) -> Result<(), StorageError>;
    /// Caches extra usernames `(peer_id, username)`; a peer's old ones are replaced.
    fn update_usernames(&mut self, usernames: &[(i64, String)]) -> Result<(), StorageError>;
    /// Stores an update state.
    fn update_state(&mut self, state: UpdateState) -> Result<(), StorageError>;
    /// Every stored update state.
    fn update_states(&self) -> Result<Vec<UpdateState>, StorageError>;
    /// Removes the update state of a channel.
    fn remove_state(&mut self, id: i64) -> Result<(), StorageError>;
    /// The input peer of a cached peer id.
    fn get_peer_by_id(&self, id: i64) -> Result<enums::InputPeer, StorageError>;
    /// The input peer of a cached username (expires after 8 hours, like pyrofork).
    fn get_peer_by_username(&self, username: &str) -> Result<enums::InputPeer, StorageError>;
    /// The input peer of a cached phone number.
    fn get_peer_by_phone_number(
        &self,
        phone_number: &str,
    ) -> Result<enums::InputPeer, StorageError>;

    /// Records the save time and writes every pending change.
    fn save(&mut self) -> Result<(), StorageError>;
    /// Writes pending changes older than the commit delay (call it periodically).
    fn flush_due(&mut self) -> Result<(), StorageError>;

    /// pyrofork's `export_session_string` of the stored values.
    fn export_session_string(&self) -> Result<String, StorageError> {
        let data = SessionData {
            dc_id: self.dc_id()?,
            api_id: self.api_id()?,
            test_mode: self.test_mode()?,
            auth_key: self
                .auth_key()?
                .ok_or(StorageError::MissingField("auth_key"))?,
            user_id: self
                .user_id()?
                .ok_or(StorageError::MissingField("user_id"))?,
            is_bot: self.is_bot()?.ok_or(StorageError::MissingField("is_bot"))?,
        };
        export_session_string(&data)
    }
}
