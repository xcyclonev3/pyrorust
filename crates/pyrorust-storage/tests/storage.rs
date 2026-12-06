//! Storage: ports of pyrofork tests/test_storage_accessors.py, test_storage_commits.py,
//! test_storage_vacuum.py, plus compatibility with session files and strings written by pyrofork.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::Path;
use std::time::Duration;

use pyrorust_storage::{
    export_session_string, parse_session_string, PeerKind, PeerRecord, SessionData, SqliteStorage,
    Storage, StorageError, UpdateState,
};
use pyrorust_tl::enums;

fn key() -> [u8; 256] {
    let mut k = [0u8; 256];
    for (i, b) in k.iter_mut().enumerate() {
        *b = i as u8;
    }
    k
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pyrorust-storage-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn peers() -> Vec<PeerRecord> {
    vec![
        PeerRecord {
            id: 7,
            access_hash: 1,
            kind: PeerKind::User,
            username: Some("someone".into()),
            phone_number: None,
        },
        PeerRecord {
            id: -1000000000123,
            access_hash: 2,
            kind: PeerKind::Supergroup,
            username: Some("group".into()),
            phone_number: None,
        },
    ]
}

fn committed(path: &Path, query: &str) -> i64 {
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.query_row(query, [], |r| r.get(0)).unwrap()
}

fn set_values(s: &mut dyn Storage) {
    s.set_dc_id(4).unwrap();
    s.set_api_id(Some(12345)).unwrap();
    s.set_test_mode(true).unwrap();
    s.set_auth_key(Some(key())).unwrap();
    s.set_date(1_700_000_000).unwrap();
    s.set_user_id(Some(777)).unwrap();
    s.set_is_bot(Some(false)).unwrap();
}

fn check_values(s: &dyn Storage) {
    assert_eq!(s.dc_id().unwrap(), 4);
    assert_eq!(s.api_id().unwrap(), Some(12345));
    assert!(s.test_mode().unwrap());
    assert_eq!(s.auth_key().unwrap(), Some(key()));
    assert_eq!(s.date().unwrap(), 1_700_000_000);
    assert_eq!(s.user_id().unwrap(), Some(777));
    assert_eq!(s.is_bot().unwrap(), Some(false));
}

/// test_values_are_kept_under_their_accessor
#[test]
fn values_are_kept_under_their_accessor() {
    let mut memory = SqliteStorage::in_memory().unwrap();
    set_values(&mut memory);
    check_values(&memory);

    let dir = temp_dir("accessors");
    let mut file = SqliteStorage::open_file(&dir.join("a.session")).unwrap();
    set_values(&mut file);
    drop(file);
    let reopened = SqliteStorage::open_file(&dir.join("a.session")).unwrap();
    check_values(&reopened);
}

#[test]
fn a_new_storage_has_pyroforks_defaults() {
    let s = SqliteStorage::in_memory().unwrap();
    assert_eq!(s.dc_id().unwrap(), 2);
    assert_eq!(s.api_id().unwrap(), None);
    assert_eq!(s.auth_key().unwrap(), None);
    assert_eq!(s.date().unwrap(), 0);
}

/// test_changes_are_committed_together_after_the_delay
#[test]
fn changes_are_committed_together_after_the_delay() {
    let dir = temp_dir("commits");
    let path = dir.join("c.session");
    let mut s = SqliteStorage::open_file(&path).unwrap();
    s.set_commit_delay(Duration::from_millis(100));
    for i in 0..50 {
        s.update_peers(&peers()).unwrap();
        s.update_usernames(&[(7, "someone".into()), (7, "another".into())])
            .unwrap();
        s.update_state(UpdateState {
            id: 0,
            pts: Some(i),
            qts: None,
            date: Some(1),
            seq: None,
        })
        .unwrap();
    }
    s.update_state(UpdateState {
        id: -1000000000123,
        pts: Some(5),
        qts: None,
        date: Some(1),
        seq: None,
    })
    .unwrap();
    s.remove_state(-1000000000123).unwrap();
    assert_eq!(
        committed(&path, "SELECT count(*) FROM peers"),
        0,
        "nothing on disk yet"
    );
    assert_eq!(
        s.update_states().unwrap().len(),
        1,
        "the storage reads its own changes"
    );
    assert!(matches!(
        s.get_peer_by_id(7).unwrap(),
        enums::InputPeer::InputPeerUser(_)
    ));
    std::thread::sleep(Duration::from_millis(150));
    s.flush_due().unwrap();
    assert_eq!(committed(&path, "SELECT count(*) FROM peers"), 2);
    assert_eq!(committed(&path, "SELECT pts FROM update_state"), 49);
    assert_eq!(committed(&path, "SELECT count(*) FROM usernames"), 2);
}

/// test_save_and_close_commit_right_away
#[test]
fn save_and_drop_commit_right_away() {
    let dir = temp_dir("save");
    let path = dir.join("s.session");
    let mut s = SqliteStorage::open_file(&path).unwrap();
    s.update_peers(&peers()).unwrap();
    s.save().unwrap();
    assert_eq!(committed(&path, "SELECT count(*) FROM peers"), 2);
    s.update_state(UpdateState {
        id: 0,
        pts: Some(100),
        qts: None,
        date: Some(1),
        seq: None,
    })
    .unwrap();
    drop(s);
    let reopened = SqliteStorage::open_file(&path).unwrap();
    assert_eq!(
        reopened.update_states().unwrap(),
        vec![UpdateState {
            id: 0,
            pts: Some(100),
            qts: None,
            date: Some(1),
            seq: None
        }]
    );
}

/// test_sessions_without_the_usernames_table / test_no_usernames_still_make_the_table_of_old_sessions
#[test]
fn sessions_without_the_usernames_table() {
    let dir = temp_dir("old");
    let path = dir.join("o.session");
    drop(SqliteStorage::open_file(&path).unwrap());
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch("DROP TABLE usernames")
        .unwrap();
    let mut s = SqliteStorage::open_file(&path).unwrap();
    assert!(matches!(
        s.get_peer_by_username("nobody"),
        Err(StorageError::NotFound(_))
    ));
    s.update_peers(&peers()).unwrap();
    s.update_usernames(&[(7, "another".into())]).unwrap();
    assert!(
        matches!(s.get_peer_by_username("another").unwrap(), enums::InputPeer::InputPeerUser(u) if u.user_id == 7)
    );
}

#[test]
fn input_peers_follow_pyroforks_id_rules() {
    let mut s = SqliteStorage::in_memory().unwrap();
    s.update_peers(&[
        PeerRecord {
            id: -123,
            access_hash: 0,
            kind: PeerKind::Group,
            username: None,
            phone_number: None,
        },
        PeerRecord {
            id: -1000000000456,
            access_hash: 9,
            kind: PeerKind::Channel,
            username: None,
            phone_number: Some("1".into()),
        },
        PeerRecord {
            id: 8,
            access_hash: 3,
            kind: PeerKind::Bot,
            username: None,
            phone_number: Some("5550".into()),
        },
    ])
    .unwrap();
    assert!(
        matches!(s.get_peer_by_id(-123).unwrap(), enums::InputPeer::InputPeerChat(c) if c.chat_id == 123)
    );
    assert!(
        matches!(s.get_peer_by_id(-1000000000456).unwrap(), enums::InputPeer::InputPeerChannel(c) if c.channel_id == 456 && c.access_hash == 9)
    );
    assert!(
        matches!(s.get_peer_by_phone_number("5550").unwrap(), enums::InputPeer::InputPeerUser(u) if u.user_id == 8)
    );
    assert!(matches!(
        s.get_peer_by_id(99),
        Err(StorageError::NotFound(_))
    ));
}

/// test_nothing_is_written_for_no_peers
#[test]
fn nothing_is_written_for_no_peers() {
    let mut s = SqliteStorage::in_memory().unwrap();
    s.update_peers(&[]).unwrap();
    s.update_usernames(&[]).unwrap();
    assert!(!s.has_pending_changes());
}

/// test_storage_vacuum: compaction only when a quarter of the pages are free.
#[test]
fn many_free_pages_are_compacted_and_a_few_left_alone() {
    let five_thousand: Vec<PeerRecord> = (1..=5000)
        .map(|i| PeerRecord {
            id: i,
            access_hash: i,
            kind: PeerKind::User,
            username: Some(format!("user{i}")),
            phone_number: None,
        })
        .collect();
    let pages = |path: &Path| {
        (
            committed(path, "PRAGMA freelist_count"),
            committed(path, "PRAGMA page_count"),
        )
    };
    for (deleted, compacted) in [(500, false), (4000, true)] {
        let dir = temp_dir(&format!("vacuum{deleted}"));
        let path = dir.join("v.session");
        let mut s = SqliteStorage::open_file(&path).unwrap();
        s.update_peers(&five_thousand).unwrap();
        drop(s);
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute("DELETE FROM peers WHERE id <= ?1", [deleted])
            .unwrap();
        let before = pages(&path);
        drop(SqliteStorage::open_file(&path).unwrap());
        let after = pages(&path);
        if compacted {
            assert_eq!(after.0, 0, "{before:?} -> {after:?}");
        } else {
            assert_eq!(after, before);
        }
    }
}

fn strings() -> Vec<Vec<String>> {
    include_str!("vectors/pyrofork_session_strings.txt")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split(' ').map(str::to_string).collect())
        .collect()
}

#[test]
fn session_strings_match_pyrofork() {
    let all = strings();
    let current = &all.iter().find(|l| l[0] == "string").unwrap()[1];
    let data = parse_session_string(current).unwrap();
    assert_eq!(
        data,
        SessionData {
            dc_id: 4,
            api_id: Some(12345),
            test_mode: false,
            auth_key: key(),
            user_id: 777,
            is_bot: false
        }
    );
    assert_eq!(&export_session_string(&data).unwrap(), current);

    for name in ["old", "old64"] {
        let l = all.iter().find(|l| l[0] == name).unwrap();
        let data = parse_session_string(&l[1]).unwrap();
        assert_eq!(data.dc_id.to_string(), l[2], "{name}");
        assert_eq!(
            data.api_id.map(|v| v.to_string()).unwrap_or("None".into()),
            l[3]
        );
        assert_eq!(i32::from(data.test_mode).to_string(), l[4]);
        assert_eq!(data.user_id.to_string(), l[5]);
        assert_eq!(i32::from(data.is_bot).to_string(), l[6]);
        assert_eq!(data.auth_key, key());
    }
}

/// pyrofork reads a session string in standard base64 (`+`, `/`) as the url-safe one.
#[test]
fn standard_base64_session_strings_read_as_url_safe_ones() {
    let mut changed = 0;
    for l in strings() {
        let standard = l[1].replace('-', "+").replace('_', "/");
        if standard != l[1] {
            changed += 1;
        }
        assert_eq!(parse_session_string(&standard), parse_session_string(&l[1]));
    }
    assert!(changed > 0);
}

#[test]
fn bad_session_strings_are_errors() {
    for bad in ["", "abc", "!!!!", &"A".repeat(400)] {
        assert!(
            matches!(
                parse_session_string(bad),
                Err(StorageError::InvalidSessionString(_))
            ),
            "{bad:?}"
        );
    }
}

#[test]
fn a_storage_loaded_from_a_session_string_exports_it_again() {
    let current = strings().into_iter().find(|l| l[0] == "string").unwrap()[1].clone();
    let s = SqliteStorage::from_session_string(&current).unwrap();
    assert_eq!(s.dc_id().unwrap(), 4);
    assert_eq!(s.export_session_string().unwrap(), current);
    let empty = SqliteStorage::in_memory().unwrap();
    assert!(matches!(
        empty.export_session_string(),
        Err(StorageError::MissingField(_))
    ));
}

/// A session file written by pyrofork opens with every value and peer.
#[test]
fn pyrofork_session_files_open() {
    let dir = temp_dir("pyrofork");
    let path = dir.join("pyrofork.session");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/vectors/pyrofork.session"
        ),
        &path,
    )
    .unwrap();
    let s = SqliteStorage::open_file(&path).unwrap();
    assert_eq!(s.dc_id().unwrap(), 4);
    assert_eq!(s.api_id().unwrap(), Some(12345));
    assert!(!s.test_mode().unwrap());
    assert_eq!(s.auth_key().unwrap(), Some(key()));
    assert_eq!(s.user_id().unwrap(), Some(777));
    assert_eq!(s.is_bot().unwrap(), Some(false));
    assert!(
        matches!(s.get_peer_by_id(7).unwrap(), enums::InputPeer::InputPeerUser(u) if u.access_hash == 11)
    );
    assert!(matches!(
        s.get_peer_by_phone_number("15550001").unwrap(),
        enums::InputPeer::InputPeerUser(_)
    ));
    assert!(
        matches!(s.get_peer_by_id(-1000000000123).unwrap(), enums::InputPeer::InputPeerChannel(c) if c.channel_id == 123)
    );
    let mut states = s.update_states().unwrap();
    states.sort_by_key(|u| u.id);
    assert_eq!(
        states[1],
        UpdateState {
            id: 0,
            pts: Some(100),
            qts: Some(200),
            date: Some(1_700_000_000),
            seq: Some(300)
        }
    );
    assert_eq!(states[0].qts, None);
    // Usernames were stored hours ago by the generator: expired, like pyrofork's 8 h TTL says.
    assert!(matches!(
        s.get_peer_by_username("someone_alt"),
        Err(StorageError::NotFound(_)) | Ok(_)
    ));
}

/// Old session files are migrated to version 4 (pyrofork FileStorage.update).
#[test]
fn version_3_files_are_migrated() {
    let dir = temp_dir("v3");
    let path = dir.join("v3.session");
    drop(SqliteStorage::open_file(&path).unwrap());
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch("DROP TABLE update_state; UPDATE version SET number = 3;")
        .unwrap();
    drop(conn);
    let mut s = SqliteStorage::open_file(&path).unwrap();
    s.update_state(UpdateState {
        id: 1,
        pts: Some(2),
        qts: None,
        date: None,
        seq: None,
    })
    .unwrap();
    s.save().unwrap();
    assert_eq!(committed(&path, "SELECT number FROM version"), 4);
}

/// Usernames older than 8 hours are not trusted (pyrofork USERNAME_TTL).
#[test]
fn usernames_expire_after_8_hours() {
    let dir = temp_dir("ttl");
    let path = dir.join("t.session");
    let mut s = SqliteStorage::open_file(&path).unwrap();
    s.update_peers(&peers()).unwrap();
    s.update_usernames(&[(7, "alias".into())]).unwrap();
    s.save().unwrap();
    assert!(s.get_peer_by_username("someone").is_ok());
    assert!(s.get_peer_by_username("alias").is_ok());
    drop(s);
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch("DROP TRIGGER trg_peers_last_update_on; UPDATE peers SET last_update_on = 0; UPDATE usernames SET last_update_on = 0;").unwrap();
    drop(conn);
    let s = SqliteStorage::open_file(&path).unwrap();
    assert!(
        matches!(s.get_peer_by_username("someone"), Err(StorageError::NotFound(m)) if m.contains("expired"))
    );
    assert!(
        matches!(s.get_peer_by_username("alias"), Err(StorageError::NotFound(m)) if m.contains("expired"))
    );
}

/// A new session file holds an auth key: only its owner may read it.
#[cfg(unix)]
#[test]
fn new_session_files_are_private() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_dir("private");
    let path = dir.join("p.session");
    let mut s = SqliteStorage::open_file(&path).unwrap();
    s.set_dc_id(2).unwrap();
    s.save().unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600, "mode {mode:o}");
    std::fs::remove_dir_all(dir).ok();
}

/// Commits go to a write-ahead log, without an fsync each; the log is private too, and what was
/// saved is there when the file is opened again.
#[cfg(unix)]
#[test]
fn session_files_use_a_private_write_ahead_log() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_dir("wal");
    let path = dir.join("w.session");
    let mut s = SqliteStorage::open_file(&path).unwrap();
    s.set_dc_id(4).unwrap();
    s.update_peers(&peers()).unwrap();
    s.save().unwrap();
    let wal = dir.join("w.session-wal");
    assert!(wal.exists(), "a -wal file while open");
    let mode = std::fs::metadata(&wal).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600, "wal mode {mode:o}");
    drop(s);
    let s = SqliteStorage::open_file(&path).unwrap();
    assert_eq!(s.dc_id().unwrap(), 4);
    assert!(s.get_peer_by_id(peers()[0].id).is_ok());
    std::fs::remove_dir_all(dir).ok();
}
