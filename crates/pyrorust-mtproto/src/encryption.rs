//! MTProto 2.0 message encryption (port of pyrogram/crypto/mtproto.py).
//!
//! <https://core.telegram.org/mtproto/description>. An encrypted packet is
//! `auth_key_id (8) | msg_key (16) | AES-256-IGE(salt | session_id | msg_id |
//! seq_no | length | body | padding)`; [`unpack`] runs every check of
//! <https://core.telegram.org/mtproto/security_guidelines> before returning
//! the message, and compares `msg_key` in constant time.

use std::fmt;

use pyrorust_crypto::{ige256_decrypt, ige256_encrypt, sha1, sha256};
use subtle::ConstantTimeEq;

/// A 2048-bit authorization key with its id.
#[derive(Clone)]
pub struct AuthKey {
    data: [u8; 256],
    id: [u8; 8],
}

impl AuthKey {
    /// Wraps the 256 key bytes.
    pub fn from_bytes(data: [u8; 256]) -> Self {
        let sha = sha1(&[&data]);
        let mut id = [0u8; 8];
        id.copy_from_slice(&sha[12..]);
        AuthKey { data, id }
    }

    /// The key bytes (store them securely; never log them).
    pub fn to_bytes(&self) -> [u8; 256] {
        self.data
    }

    /// The key id: the lower 64 bits of its SHA-1.
    pub fn id(&self) -> [u8; 8] {
        self.id
    }

    /// The key id as the `long` used in TL (`auth_key_id`).
    pub fn id_i64(&self) -> i64 {
        i64::from_le_bytes(self.id)
    }

    fn slice(&self, from: usize, len: usize) -> &[u8] {
        // Callers only use offsets below 256 - len (fixed MTProto constants).
        &self.data[from..from + len]
    }
}

impl PartialEq for AuthKey {
    fn eq(&self, other: &Self) -> bool {
        self.data.ct_eq(&other.data).into()
    }
}

impl Eq for AuthKey {}

impl fmt::Debug for AuthKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AuthKey {{ id: {:016x} }}", i64::from_le_bytes(self.id))
    }
}

/// A packet that failed the MTProto security checks (pyrofork: `SecurityCheckMismatch`).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SecurityError {
    /// The packet is too short to hold a message.
    #[error("packet too short ({len} bytes)")]
    TooShort {
        /// Packet length.
        len: usize,
    },
    /// The encrypted part is not a multiple of 16 bytes.
    #[error("encrypted data is not a multiple of 16 bytes")]
    NotBlockAligned,
    /// The packet is for another authorization key.
    #[error("auth_key_id mismatch")]
    AuthKeyIdMismatch,
    /// `msg_key` is not the hash of the decrypted data.
    #[error("msg_key mismatch")]
    MsgKeyMismatch,
    /// The message belongs to another session.
    #[error("session_id mismatch")]
    SessionIdMismatch,
    /// The message length is negative or exceeds the data.
    #[error("invalid message length {length}")]
    InvalidLength {
        /// The length field.
        length: i32,
    },
    /// The padding is not 12..=1024 bytes, or the payload is not 4-byte aligned.
    #[error("invalid padding ({padding} bytes)")]
    InvalidPadding {
        /// Padding length.
        padding: usize,
    },
    /// Server messages must have an odd msg_id.
    #[error("even msg_id from the server")]
    EvenMsgId,
}

/// The OS random number generator failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("random number generator failure")]
pub struct RandomError;

/// Fills `buf` from the OS random number generator.
pub fn random_bytes(buf: &mut [u8]) -> Result<(), RandomError> {
    getrandom::fill(buf).map_err(|_| RandomError)
}

/// A decrypted message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecryptedMessage {
    /// Server salt the message was sent with.
    pub salt: i64,
    /// Session id (checked against ours by [`unpack`]).
    pub session_id: i64,
    /// Message id.
    pub msg_id: i64,
    /// Sequence number.
    pub seq_no: i32,
    /// The serialised body.
    pub body: Vec<u8>,
}

/// AES key and IV for a message (`x = 0` for client to server, 8 for server to client).
pub fn kdf(auth_key: &AuthKey, msg_key: &[u8; 16], client_to_server: bool) -> ([u8; 32], [u8; 32]) {
    let x = if client_to_server { 0 } else { 8 };
    let a = sha256(&[msg_key, auth_key.slice(x, 36)]);
    let b = sha256(&[auth_key.slice(x + 40, 36), msg_key]);
    let mut key = [0u8; 32];
    key[..8].copy_from_slice(&a[..8]);
    key[8..24].copy_from_slice(&b[8..24]);
    key[24..].copy_from_slice(&a[24..]);
    let mut iv = [0u8; 32];
    iv[..8].copy_from_slice(&b[..8]);
    iv[8..24].copy_from_slice(&a[8..24]);
    iv[24..].copy_from_slice(&b[24..]);
    (key, iv)
}

/// Padding length pyrofork uses: the minimum (≥ 12) that aligns to 16 bytes.
pub fn padding_len(message_len: usize) -> usize {
    (16 - (16 + message_len + 12) % 16) % 16 + 12
}

fn encrypt(plain: &[u8], auth_key: &AuthKey, client_to_server: bool) -> Vec<u8> {
    let x = if client_to_server { 0 } else { 8 };
    let large = sha256(&[auth_key.slice(88 + x, 32), plain]);
    let mut msg_key = [0u8; 16];
    msg_key.copy_from_slice(&large[8..24]);
    let (key, iv) = kdf(auth_key, &msg_key, client_to_server);
    let mut packet = Vec::with_capacity(24 + plain.len());
    packet.extend_from_slice(&auth_key.id);
    packet.extend_from_slice(&msg_key);
    // plain is non-empty and 16-byte aligned by construction (header + aligned padding).
    packet.extend(ige256_encrypt(plain, &key, &iv).unwrap_or_default());
    packet
}

fn plaintext(
    msg_id: i64,
    seq_no: i32,
    body: &[u8],
    salt: i64,
    session_id: i64,
    padding: &[u8],
) -> Vec<u8> {
    let mut plain = Vec::with_capacity(32 + body.len() + padding.len());
    plain.extend_from_slice(&salt.to_le_bytes());
    plain.extend_from_slice(&session_id.to_le_bytes());
    plain.extend_from_slice(&msg_id.to_le_bytes());
    plain.extend_from_slice(&seq_no.to_le_bytes());
    // MTProto bodies are far below 2 GiB.
    plain.extend_from_slice(&(body.len() as i32).to_le_bytes());
    plain.extend_from_slice(body);
    plain.extend_from_slice(padding);
    plain
}

/// Encrypts a client message with the given padding (deterministic; for tests and fake servers).
///
/// `padding` must make `32 + body.len() + padding.len()` a multiple of 16; see [`padding_len`].
pub fn pack_with_padding(
    msg_id: i64,
    seq_no: i32,
    body: &[u8],
    salt: i64,
    session_id: i64,
    auth_key: &AuthKey,
    padding: &[u8],
) -> Vec<u8> {
    encrypt(
        &plaintext(msg_id, seq_no, body, salt, session_id, padding),
        auth_key,
        true,
    )
}

/// Encrypts a client message with random padding.
pub fn pack(
    msg_id: i64,
    seq_no: i32,
    body: &[u8],
    salt: i64,
    session_id: i64,
    auth_key: &AuthKey,
) -> Result<Vec<u8>, RandomError> {
    let mut padding = vec![0u8; padding_len(16 + body.len())];
    random_bytes(&mut padding)?;
    Ok(pack_with_padding(
        msg_id, seq_no, body, salt, session_id, auth_key, &padding,
    ))
}

fn le_i64(bytes: &[u8]) -> i64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(bytes);
    i64::from_le_bytes(b)
}

fn le_i32(bytes: &[u8]) -> i32 {
    let mut b = [0u8; 4];
    b.copy_from_slice(bytes);
    i32::from_le_bytes(b)
}

fn decrypt(
    packet: &[u8],
    auth_key: &AuthKey,
    client_to_server: bool,
) -> Result<DecryptedMessage, SecurityError> {
    // auth_key_id + msg_key + at least header (32) + minimal padding (12), aligned to 16.
    if packet.len() < 24 + 48 {
        return Err(SecurityError::TooShort { len: packet.len() });
    }
    if !(packet.len() - 24).is_multiple_of(16) {
        return Err(SecurityError::NotBlockAligned);
    }
    if packet[..8] != auth_key.id {
        return Err(SecurityError::AuthKeyIdMismatch);
    }
    let mut msg_key = [0u8; 16];
    msg_key.copy_from_slice(&packet[8..24]);
    let (key, iv) = kdf(auth_key, &msg_key, client_to_server);
    let plain =
        ige256_decrypt(&packet[24..], &key, &iv).map_err(|_| SecurityError::NotBlockAligned)?;

    // https://core.telegram.org/mtproto/security_guidelines#checking-sha256-hash-value-of-msg-key
    let x = if client_to_server { 0 } else { 8 };
    let large = sha256(&[auth_key.slice(88 + x, 32), &plain]);
    if !bool::from(large[8..24].ct_eq(&msg_key)) {
        return Err(SecurityError::MsgKeyMismatch);
    }

    // plain is at least 48 bytes (checked above), so the header fields are present.
    let salt = le_i64(&plain[0..8]);
    let session_id = le_i64(&plain[8..16]);
    let msg_id = le_i64(&plain[16..24]);
    let seq_no = le_i32(&plain[24..28]);
    let length = le_i32(&plain[28..32]);

    // https://core.telegram.org/mtproto/security_guidelines#checking-message-length
    let payload_len = plain.len() - 32;
    let body_len = usize::try_from(length).map_err(|_| SecurityError::InvalidLength { length })?;
    if body_len > payload_len {
        return Err(SecurityError::InvalidLength { length });
    }
    let padding = payload_len - body_len;
    if !(12..=1024).contains(&padding) || !payload_len.is_multiple_of(4) {
        return Err(SecurityError::InvalidPadding { padding });
    }
    Ok(DecryptedMessage {
        salt,
        session_id,
        msg_id,
        seq_no,
        body: plain[32..32 + body_len].to_vec(),
    })
}

/// Decrypts and checks a server packet for our session.
pub fn unpack(
    packet: &[u8],
    session_id: i64,
    auth_key: &AuthKey,
) -> Result<DecryptedMessage, SecurityError> {
    let message = decrypt(packet, auth_key, false)?;
    // https://core.telegram.org/mtproto/security_guidelines#checking-session-id
    if message.session_id != session_id {
        return Err(SecurityError::SessionIdMismatch);
    }
    // https://core.telegram.org/mtproto/security_guidelines#checking-msg-id
    if message.msg_id % 2 == 0 {
        return Err(SecurityError::EvenMsgId);
    }
    Ok(message)
}

/// An unencrypted message (auth key exchange): `auth_key_id = 0 | msg_id | length | body`.
pub fn pack_plain(msg_id: i64, body: &[u8]) -> Vec<u8> {
    let mut packet = Vec::with_capacity(20 + body.len());
    packet.extend_from_slice(&0i64.to_le_bytes());
    packet.extend_from_slice(&msg_id.to_le_bytes());
    packet.extend_from_slice(&(body.len() as i32).to_le_bytes());
    packet.extend_from_slice(body);
    packet
}

/// The body of an unencrypted message.
pub fn unpack_plain(packet: &[u8]) -> Result<Vec<u8>, SecurityError> {
    if packet.len() < 20 {
        return Err(SecurityError::TooShort { len: packet.len() });
    }
    if packet[..8] != [0u8; 8] {
        return Err(SecurityError::AuthKeyIdMismatch);
    }
    let length = le_i32(&packet[16..20]);
    let body_len = usize::try_from(length).map_err(|_| SecurityError::InvalidLength { length })?;
    packet
        .get(20..20 + body_len)
        .map(<[u8]>::to_vec)
        .ok_or(SecurityError::InvalidLength { length })
}

/// The server side of the encryption, for fake servers in tests.
pub mod server {
    use super::{decrypt, encrypt, plaintext, AuthKey, DecryptedMessage, SecurityError};

    /// Encrypts a message as the server does (`x = 8`).
    pub fn pack_server_packet(
        msg_id: i64,
        seq_no: i32,
        body: &[u8],
        salt: i64,
        session_id: i64,
        auth_key: &AuthKey,
    ) -> Vec<u8> {
        let padding = vec![0u8; super::padding_len(16 + body.len())];
        encrypt(
            &plaintext(msg_id, seq_no, body, salt, session_id, &padding),
            auth_key,
            false,
        )
    }

    /// Decrypts a client packet as the server does (`x = 0`).
    pub fn unpack_client_packet(
        packet: &[u8],
        auth_key: &AuthKey,
    ) -> Result<DecryptedMessage, SecurityError> {
        decrypt(packet, auth_key, true)
    }
}
