//! Writes a session file with known values (used to check that pyrofork opens files written by pyrorust).
//!
//! Run: `cargo run -p pyrorust-storage --example write_session -- <dir>`; prints the session string.

use pyrorust_storage::{PeerKind, PeerRecord, SqliteStorage, Storage, StorageError, UpdateState};

fn main() -> Result<(), StorageError> {
    let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
    let path = std::path::Path::new(&dir).join("rust.session");
    let _ = std::fs::remove_file(&path);
    let mut s = SqliteStorage::open_file(&path)?;
    let mut key = [0u8; 256];
    for (i, b) in key.iter_mut().enumerate() {
        *b = i as u8;
    }
    s.set_dc_id(4)?;
    s.set_api_id(Some(12345))?;
    s.set_test_mode(false)?;
    s.set_auth_key(Some(key))?;
    s.set_user_id(Some(777))?;
    s.set_is_bot(Some(false))?;
    s.update_peers(&[PeerRecord {
        id: -1000000000123,
        access_hash: 13,
        kind: PeerKind::Supergroup,
        username: Some("group".into()),
        phone_number: None,
    }])?;
    s.update_state(UpdateState {
        id: 0,
        pts: Some(1),
        qts: Some(2),
        date: Some(3),
        seq: Some(4),
    })?;
    s.save()?;
    println!("{}", s.export_session_string()?);
    Ok(())
}
