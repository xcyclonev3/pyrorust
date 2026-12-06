//! SQLite storage, on disk or in memory, with the schema of Pyrogram and pyrofork session files.

use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use pyrorust_tl::enums;
use rusqlite::{params, Connection, OptionalExtension};

use crate::{
    input_peer, parse_session_string, PeerKind, PeerRecord, Storage, StorageError, UpdateState,
};

const SCHEMA: &str = "
CREATE TABLE sessions
(
    dc_id     INTEGER PRIMARY KEY,
    api_id    INTEGER,
    test_mode INTEGER,
    auth_key  BLOB,
    date      INTEGER NOT NULL,
    user_id   INTEGER,
    is_bot    INTEGER
);

CREATE TABLE peers
(
    id             INTEGER PRIMARY KEY,
    access_hash    INTEGER,
    type           INTEGER NOT NULL,
    username       TEXT,
    phone_number   TEXT,
    last_update_on INTEGER NOT NULL DEFAULT (CAST(STRFTIME('%s', 'now') AS INTEGER))
);

CREATE TABLE update_state
(
    id   INTEGER PRIMARY KEY,
    pts  INTEGER,
    qts  INTEGER,
    date INTEGER,
    seq  INTEGER
);

CREATE TABLE version
(
    number INTEGER PRIMARY KEY
);

CREATE INDEX idx_peers_id ON peers (id);
CREATE INDEX idx_peers_username ON peers (username);
CREATE INDEX idx_peers_phone_number ON peers (phone_number);

CREATE TRIGGER trg_peers_last_update_on
    AFTER UPDATE
    ON peers
BEGIN
    UPDATE peers
    SET last_update_on = CAST(STRFTIME('%s', 'now') AS INTEGER)
    WHERE id = NEW.id;
END;
";

const UNAME_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS usernames
(
    id             TEXT PRIMARY KEY,
    peer_id        INTEGER NOT NULL,
    last_update_on INTEGER NOT NULL DEFAULT (CAST(STRFTIME('%s', 'now') AS INTEGER))
);

CREATE TRIGGER IF NOT EXISTS trg_usernames_last_update_on
    AFTER UPDATE
    ON usernames
BEGIN
    UPDATE usernames
    SET last_update_on = CAST(STRFTIME('%s', 'now') AS INTEGER)
    WHERE id = NEW.id;
END;
";

const UPDATE_STATE_SCHEMA: &str = "
CREATE TABLE update_state
(
    id   INTEGER PRIMARY KEY,
    pts  INTEGER,
    qts  INTEGER,
    date INTEGER,
    seq  INTEGER
);
";

/// Schema version.
pub const VERSION: i64 = 4;
/// Usernames older than this are not trusted.
const USERNAME_TTL: i64 = 8 * 60 * 60;
/// Share of free pages above which opening a file compacts it.
const VACUUM_FREE_RATIO: f64 = 0.25;

/// A `.session` file, or a session in memory.
pub struct SqliteStorage {
    conn: Connection,
    commit_delay: Duration,
    dirty_since: Option<Instant>,
}

impl std::fmt::Debug for SqliteStorage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SqliteStorage")
            .field("pending", &self.dirty_since.is_some())
            .finish_non_exhaustive()
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Creates an empty file only its owner can read and write. SQLite gives its journal files the
/// same permissions.
fn create_private(path: &Path) -> Result<(), StorageError> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(path)
        .map(drop)
        .map_err(|e| StorageError::Database(format!("unable to create the session file: {e}")))
}

impl SqliteStorage {
    /// Opens (or creates) a session file, migrating old versions and
    /// compacting it when more than a quarter of its pages are free.
    ///
    /// A new file is readable by its owner only (mode 0600 on Unix): it holds the auth key.
    pub fn open_file(path: &Path) -> Result<Self, StorageError> {
        let exists = path.is_file();
        if !exists {
            create_private(path)?;
        }
        let conn = Connection::open(path)?;
        conn.busy_timeout(Duration::from_secs(1))?;
        // A write-ahead log: a commit appends to it without an fsync (synchronous = NORMAL), so
        // that thousands of sessions committing every second don't block the runtime on the disk.
        // The file is never corrupted; a power cut can lose only the last commits. Pyrogram and
        // pyrofork open it as it is.
        // Where WAL can't work (some network file systems), SQLite keeps the rollback journal.
        let _mode: String = conn.query_row("PRAGMA journal_mode = WAL", [], |r| r.get(0))?;
        conn.execute_batch("PRAGMA synchronous = NORMAL")?;
        let mut storage = SqliteStorage {
            conn,
            commit_delay: Duration::from_secs(1),
            dirty_since: None,
        };
        if exists {
            storage.migrate()?;
        } else {
            storage.create()?;
        }
        storage.conn.execute_batch(UNAME_SCHEMA)?;
        let pages: i64 = storage
            .conn
            .query_row("PRAGMA page_count", [], |r| r.get(0))?;
        let free: i64 = storage
            .conn
            .query_row("PRAGMA freelist_count", [], |r| r.get(0))?;
        if free as f64 > pages as f64 * VACUUM_FREE_RATIO {
            storage.conn.execute_batch("VACUUM")?;
        }
        Ok(storage)
    }

    /// A new in-memory storage.
    pub fn in_memory() -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory()?;
        let mut storage = SqliteStorage {
            conn,
            commit_delay: Duration::from_secs(1),
            dirty_since: None,
        };
        storage.create()?;
        Ok(storage)
    }

    /// An in-memory storage loaded from a session string.
    pub fn from_session_string(session_string: &str) -> Result<Self, StorageError> {
        let data = parse_session_string(session_string)?;
        let mut storage = Self::in_memory()?;
        storage.set_dc_id(data.dc_id)?;
        storage.set_api_id(data.api_id)?;
        storage.set_test_mode(data.test_mode)?;
        storage.set_auth_key(Some(data.auth_key))?;
        storage.set_user_id(Some(data.user_id))?;
        storage.set_is_bot(Some(data.is_bot))?;
        storage.set_date(0)?;
        Ok(storage)
    }

    /// How long peer and state changes may wait before being committed (default 1 s).
    pub fn set_commit_delay(&mut self, delay: Duration) {
        self.commit_delay = delay;
    }

    /// Whether changes are waiting to be committed.
    pub fn has_pending_changes(&self) -> bool {
        self.dirty_since.is_some()
    }

    fn create(&mut self) -> Result<(), StorageError> {
        let tx = self.conn.transaction()?;
        tx.execute_batch(SCHEMA)?;
        tx.execute_batch(UNAME_SCHEMA)?;
        tx.execute("INSERT INTO version VALUES (?1)", [VERSION])?;
        tx.execute(
            "INSERT INTO sessions VALUES (2, NULL, NULL, NULL, 0, NULL, NULL)",
            [],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Versions 1 to 4.
    fn migrate(&mut self) -> Result<(), StorageError> {
        let mut version: i64 = self
            .conn
            .query_row("SELECT number FROM version", [], |r| r.get(0))?;
        if version == 1 {
            self.conn.execute("DELETE FROM peers", [])?;
            version += 1;
        }
        if version == 2 {
            self.conn
                .execute_batch("ALTER TABLE sessions ADD api_id INTEGER")?;
            version += 1;
        }
        if version == 3 {
            self.conn.execute_batch(UPDATE_STATE_SCHEMA)?;
            version += 1;
        }
        self.conn
            .execute("UPDATE version SET number = ?1", [version])?;
        Ok(())
    }

    /// Starts batching changes if not already.
    fn begin(&mut self) -> Result<(), StorageError> {
        if self.conn.is_autocommit() {
            self.conn.execute_batch("BEGIN")?;
        }
        self.dirty_since.get_or_insert_with(Instant::now);
        Ok(())
    }

    /// Commits every pending change.
    fn commit(&mut self) -> Result<(), StorageError> {
        if !self.conn.is_autocommit() {
            self.conn.execute_batch("COMMIT")?;
        }
        self.dirty_since = None;
        Ok(())
    }

    fn get<T: rusqlite::types::FromSql>(&self, column: &str) -> Result<T, StorageError> {
        Ok(self
            .conn
            .query_row(&format!("SELECT {column} FROM sessions"), [], |r| r.get(0))?)
    }

    /// Session values are written at once, with any pending change.
    fn set<T: rusqlite::ToSql>(&mut self, column: &str, value: T) -> Result<(), StorageError> {
        self.conn
            .execute(&format!("UPDATE sessions SET {column} = ?1"), [value])?;
        self.commit()
    }

    fn peer_from_row(
        id: i64,
        access_hash: Option<i64>,
        kind: String,
    ) -> Result<enums::InputPeer, StorageError> {
        Ok(input_peer(
            id,
            access_hash.unwrap_or(0),
            PeerKind::parse(&kind)?,
        ))
    }
}

impl Drop for SqliteStorage {
    fn drop(&mut self) {
        // Closing saves the last changes if possible.
        let _ = self.commit();
    }
}

impl Storage for SqliteStorage {
    fn dc_id(&self) -> Result<i32, StorageError> {
        self.get("dc_id")
    }
    fn set_dc_id(&mut self, value: i32) -> Result<(), StorageError> {
        self.set("dc_id", value)
    }
    fn api_id(&self) -> Result<Option<i32>, StorageError> {
        self.get("api_id")
    }
    fn set_api_id(&mut self, value: Option<i32>) -> Result<(), StorageError> {
        self.set("api_id", value)
    }
    fn test_mode(&self) -> Result<bool, StorageError> {
        Ok(self.get::<Option<bool>>("test_mode")?.unwrap_or(false))
    }
    fn set_test_mode(&mut self, value: bool) -> Result<(), StorageError> {
        self.set("test_mode", value)
    }
    fn auth_key(&self) -> Result<Option<[u8; 256]>, StorageError> {
        let key: Option<Vec<u8>> = self.get("auth_key")?;
        Ok(key.and_then(|k| <[u8; 256]>::try_from(k.as_slice()).ok()))
    }
    fn set_auth_key(&mut self, value: Option<[u8; 256]>) -> Result<(), StorageError> {
        self.set("auth_key", value.map(|k| k.to_vec()))
    }
    fn date(&self) -> Result<i64, StorageError> {
        self.get("date")
    }
    fn set_date(&mut self, value: i64) -> Result<(), StorageError> {
        self.set("date", value)
    }
    fn user_id(&self) -> Result<Option<i64>, StorageError> {
        self.get("user_id")
    }
    fn set_user_id(&mut self, value: Option<i64>) -> Result<(), StorageError> {
        self.set("user_id", value)
    }
    fn is_bot(&self) -> Result<Option<bool>, StorageError> {
        self.get("is_bot")
    }
    fn set_is_bot(&mut self, value: Option<bool>) -> Result<(), StorageError> {
        self.set("is_bot", value)
    }

    fn update_peers(&mut self, peers: &[PeerRecord]) -> Result<(), StorageError> {
        if peers.is_empty() {
            return Ok(());
        }
        self.begin()?;
        let mut statement = self.conn.prepare_cached(
            "REPLACE INTO peers (id, access_hash, type, username, phone_number) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for p in peers {
            statement.execute(params![
                p.id,
                p.access_hash,
                p.kind.as_str(),
                p.username,
                p.phone_number
            ])?;
        }
        Ok(())
    }

    fn update_usernames(&mut self, usernames: &[(i64, String)]) -> Result<(), StorageError> {
        if usernames.is_empty() {
            return Ok(());
        }
        self.begin()?;
        for (peer_id, _) in usernames {
            self.conn
                .execute("DELETE FROM usernames WHERE peer_id = ?1", [peer_id])?;
        }
        let mut statement = self
            .conn
            .prepare_cached("REPLACE INTO usernames (peer_id, id) VALUES (?1, ?2)")?;
        for (peer_id, username) in usernames {
            statement.execute(params![peer_id, username])?;
        }
        Ok(())
    }

    fn update_state(&mut self, s: UpdateState) -> Result<(), StorageError> {
        self.begin()?;
        self.conn.execute(
            "REPLACE INTO update_state (id, pts, qts, date, seq) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![s.id, s.pts, s.qts, s.date, s.seq],
        )?;
        Ok(())
    }

    fn update_states(&self) -> Result<Vec<UpdateState>, StorageError> {
        let mut statement = self
            .conn
            .prepare("SELECT id, pts, qts, date, seq FROM update_state")?;
        let rows = statement.query_map([], |r| {
            Ok(UpdateState {
                id: r.get(0)?,
                pts: r.get(1)?,
                qts: r.get(2)?,
                date: r.get(3)?,
                seq: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    fn remove_state(&mut self, id: i64) -> Result<(), StorageError> {
        self.begin()?;
        self.conn
            .execute("DELETE FROM update_state WHERE id = ?1", [id])?;
        Ok(())
    }

    fn get_peer_by_id(&self, id: i64) -> Result<enums::InputPeer, StorageError> {
        let row: Option<(i64, Option<i64>, String)> = self
            .conn
            .query_row(
                "SELECT id, access_hash, type FROM peers WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let (id, hash, kind) =
            row.ok_or_else(|| StorageError::NotFound(format!("ID not found: {id}")))?;
        Self::peer_from_row(id, hash, kind)
    }

    fn get_peer_by_username(&self, username: &str) -> Result<enums::InputPeer, StorageError> {
        let not_found = || StorageError::NotFound(format!("Username not found: {username}"));
        let expired = || StorageError::NotFound(format!("Username expired: {username}"));
        let by = |query: &str, key: &dyn rusqlite::ToSql| {
            self.conn
                .query_row(query, [key], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, Option<i64>>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, i64>(3)?,
                    ))
                })
                .optional()
        };
        let mut row = by(
            "SELECT id, access_hash, type, last_update_on FROM peers WHERE username = ?1 ORDER BY last_update_on DESC",
            &username,
        )?;
        if row.is_none() {
            let alias: Option<(i64, i64)> = self
                .conn
                .query_row(
                    "SELECT peer_id, last_update_on FROM usernames WHERE id = ?1 ORDER BY last_update_on DESC",
                    [username],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let (peer_id, updated) = alias.ok_or_else(not_found)?;
            if unix_now().abs_diff(updated) > USERNAME_TTL.unsigned_abs() {
                return Err(expired());
            }
            row = by("SELECT id, access_hash, type, last_update_on FROM peers WHERE id = ?1 ORDER BY last_update_on DESC", &peer_id)?;
        }
        let (id, hash, kind, updated) = row.ok_or_else(not_found)?;
        if unix_now().abs_diff(updated) > USERNAME_TTL.unsigned_abs() {
            return Err(expired());
        }
        Self::peer_from_row(id, hash, kind)
    }

    fn get_peer_by_phone_number(
        &self,
        phone_number: &str,
    ) -> Result<enums::InputPeer, StorageError> {
        let row: Option<(i64, Option<i64>, String)> = self
            .conn
            .query_row(
                "SELECT id, access_hash, type FROM peers WHERE phone_number = ?1",
                [phone_number],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let (id, hash, kind) = row.ok_or_else(|| {
            StorageError::NotFound(format!("Phone number not found: {phone_number}"))
        })?;
        Self::peer_from_row(id, hash, kind)
    }

    fn save(&mut self) -> Result<(), StorageError> {
        self.set_date(unix_now())?;
        self.commit()
    }

    fn flush_due(&mut self) -> Result<(), StorageError> {
        match self.dirty_since {
            Some(since) if since.elapsed() >= self.commit_delay => self.commit(),
            _ => Ok(()),
        }
    }
}
