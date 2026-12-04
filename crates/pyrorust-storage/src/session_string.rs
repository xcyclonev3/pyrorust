//! pyrofork session strings: url-safe base64 (no padding) of
//! `>BI?256sQ?` = dc_id, api_id, test_mode, auth_key, user_id, is_bot
//! (271 bytes). The two older formats without api_id (`>B?256sI?`, 351
//! characters, and `>B?256sQ?`, 356 characters) are read too.

use crate::StorageError;

/// The values a session string carries.
#[derive(Clone, PartialEq, Eq)]
pub struct SessionData {
    /// Data center.
    pub dc_id: i32,
    /// api_id (absent in old-format strings).
    pub api_id: Option<i32>,
    /// Test servers.
    pub test_mode: bool,
    /// Authorization key.
    pub auth_key: [u8; 256],
    /// User id.
    pub user_id: i64,
    /// Bot account.
    pub is_bot: bool,
}

impl std::fmt::Debug for SessionData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionData")
            .field("dc_id", &self.dc_id)
            .field("api_id", &self.api_id)
            .field("test_mode", &self.test_mode)
            .field("auth_key", &"<redacted>")
            .field("user_id", &self.user_id)
            .field("is_bot", &self.is_bot)
            .finish()
    }
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = u32::from(b[0]) << 16 | u32::from(b[1]) << 8 | u32::from(b[2]);
        for i in 0..=chunk.len() {
            out.push(char::from(ALPHABET[(n >> (18 - 6 * i) & 63) as usize]));
        }
    }
    out
}

fn decode(text: &str) -> Result<Vec<u8>, StorageError> {
    let text = text.trim_end_matches('=');
    if text.len() % 4 == 1 {
        return Err(StorageError::InvalidSessionString("bad base64 length"));
    }
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let mut acc = 0u32;
    let mut bits = 0;
    for c in text.bytes() {
        let v = ALPHABET
            .iter()
            .position(|&a| a == c)
            .ok_or(StorageError::InvalidSessionString("not url-safe base64"))?;
        acc = acc << 6 | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Ok(out)
}

/// Encodes a session string (current format).
pub fn export_session_string(data: &SessionData) -> Result<String, StorageError> {
    let dc_id = u8::try_from(data.dc_id)
        .map_err(|_| StorageError::InvalidSessionString("dc_id out of range"))?;
    let api_id = data.api_id.ok_or(StorageError::MissingField("api_id"))?;
    let mut bytes = Vec::with_capacity(271);
    bytes.push(dc_id);
    bytes.extend_from_slice(&(api_id as u32).to_be_bytes());
    bytes.push(u8::from(data.test_mode));
    bytes.extend_from_slice(&data.auth_key);
    bytes.extend_from_slice(&(data.user_id as u64).to_be_bytes());
    bytes.push(u8::from(data.is_bot));
    Ok(encode(&bytes))
}

/// Decodes a session string in any of pyrofork's three formats.
pub fn parse_session_string(text: &str) -> Result<SessionData, StorageError> {
    let old = text.len() == 351 || text.len() == 356;
    let bytes = decode(text)?;
    let key = |at: usize| {
        let mut key = [0u8; 256];
        key.copy_from_slice(&bytes[at..at + 256]);
        key
    };
    let be = |at: usize, n: usize| {
        bytes[at..at + n]
            .iter()
            .fold(0u64, |acc, b| acc << 8 | u64::from(*b))
    };
    match (old, bytes.len()) {
        // >B?256sI?
        (true, 263) => Ok(SessionData {
            dc_id: i32::from(bytes[0]),
            api_id: None,
            test_mode: bytes[1] != 0,
            auth_key: key(2),
            user_id: be(258, 4) as i64,
            is_bot: bytes[262] != 0,
        }),
        // >B?256sQ?
        (true, 267) => Ok(SessionData {
            dc_id: i32::from(bytes[0]),
            api_id: None,
            test_mode: bytes[1] != 0,
            auth_key: key(2),
            user_id: be(258, 8) as i64,
            is_bot: bytes[266] != 0,
        }),
        // >BI?256sQ?
        (false, 271) => Ok(SessionData {
            dc_id: i32::from(bytes[0]),
            api_id: Some(be(1, 4) as u32 as i32),
            test_mode: bytes[5] != 0,
            auth_key: key(6),
            user_id: be(262, 8) as i64,
            is_bot: bytes[270] != 0,
        }),
        _ => Err(StorageError::InvalidSessionString("wrong size")),
    }
}
