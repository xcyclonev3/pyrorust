//! MTProto transports: packet framing, without I/O
//! (port of pyrogram/connection/transport/tcp).
//!
//! <https://core.telegram.org/mtproto/mtproto-transports>. A [`Codec`] holds
//! the bytes to send right after connecting and an [`Encoder`]/[`Decoder`]
//! pair, so the connection can write and read concurrently. Decoders take
//! whatever bytes arrived and return whole packets; lengths are checked before
//! anything is allocated ([`MAX_PACKET_SIZE`]).

use pyrorust_crypto::ctr256_encrypt;

use crate::encryption::random_bytes;

/// Largest packet accepted from the network (Telegram's largest are ~1 MiB).
pub const MAX_PACKET_SIZE: usize = 16 * 1024 * 1024;

/// Framing errors; the connection must be dropped after any of them.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TransportError {
    /// A negative or impossible length prefix.
    #[error("invalid packet length {len}")]
    InvalidLength {
        /// The length read.
        len: i64,
    },
    /// A packet longer than [`MAX_PACKET_SIZE`].
    #[error("packet of {len} bytes exceeds the limit")]
    TooLarge {
        /// The length read.
        len: usize,
    },
    /// The crc32 of a full-transport packet does not match.
    #[error("packet checksum mismatch")]
    BadChecksum,
    /// MTProto payloads are multiples of 4 bytes.
    #[error("payload of {len} bytes is not a multiple of 4")]
    Unaligned {
        /// Payload length.
        len: usize,
    },
    /// The OS random number generator failed (obfuscation nonce).
    #[error("random number generator failure")]
    Random,
}

/// Frames outgoing packets.
pub trait Encoder: Send {
    /// Appends the framed `payload` to `out`.
    fn encode(&mut self, payload: &[u8], out: &mut Vec<u8>) -> Result<(), TransportError>;
}

/// Extracts incoming packets.
pub trait Decoder: Send {
    /// Takes bytes from the front of `buf` and returns the next complete
    /// packet, or `None` until more bytes arrive.
    fn decode(&mut self, buf: &mut Vec<u8>) -> Result<Option<Vec<u8>>, TransportError>;
}

/// The transports pyrofork offers (`protocol_factory`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TransportKind {
    /// `TCPAbridged` (pyrofork's default).
    #[default]
    Abridged,
    /// `TCPIntermediate`.
    Intermediate,
    /// `TCPFull` (sequence number and crc32).
    Full,
    /// `TCPAbridgedO`: abridged inside an AES-CTR obfuscated stream.
    ObfuscatedAbridged,
    /// `TCPIntermediateO`: intermediate inside an AES-CTR obfuscated stream.
    ObfuscatedIntermediate,
}

/// A transport ready for a new connection.
pub struct Codec {
    /// Bytes to send first (protocol tag or obfuscation header; empty for full).
    pub init: Vec<u8>,
    /// The obfuscation nonce, for obfuscated transports.
    pub nonce: Option<[u8; 64]>,
    /// Outgoing framing.
    pub encoder: Box<dyn Encoder>,
    /// Incoming framing.
    pub decoder: Box<dyn Decoder>,
}

impl std::fmt::Debug for Codec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Codec")
            .field("init_len", &self.init.len())
            .finish_non_exhaustive()
    }
}

impl TransportKind {
    /// A codec for a new connection (obfuscated kinds draw a random nonce).
    pub fn codec(self) -> Result<Codec, TransportError> {
        self.codec_with_nonce(None)
    }

    /// A codec with a given obfuscation nonce (deterministic; for tests).
    /// `None` draws a random one; non-obfuscated kinds ignore it.
    pub fn codec_with_nonce(self, nonce: Option<[u8; 64]>) -> Result<Codec, TransportError> {
        Ok(match self {
            TransportKind::Abridged => Codec {
                init: vec![0xef],
                nonce: None,
                encoder: Box::new(Abridged),
                decoder: Box::new(Abridged),
            },
            TransportKind::Intermediate => Codec {
                init: vec![0xee; 4],
                nonce: None,
                encoder: Box::new(Intermediate),
                decoder: Box::new(Intermediate),
            },
            TransportKind::Full => Codec {
                init: Vec::new(),
                nonce: None,
                encoder: Box::new(FullEncoder { seq: 0 }),
                decoder: Box::new(FullDecoder),
            },
            TransportKind::ObfuscatedAbridged => {
                obfuscated(nonce, 0xef, Box::new(Abridged), Box::new(Abridged))?
            }
            TransportKind::ObfuscatedIntermediate => {
                obfuscated(nonce, 0xee, Box::new(Intermediate), Box::new(Intermediate))?
            }
        })
    }
}

fn check_aligned(payload: &[u8]) -> Result<(), TransportError> {
    if payload.len().is_multiple_of(4) {
        Ok(())
    } else {
        Err(TransportError::Unaligned { len: payload.len() })
    }
}

fn check_size(len: usize) -> Result<(), TransportError> {
    if len > MAX_PACKET_SIZE {
        Err(TransportError::TooLarge { len })
    } else {
        Ok(())
    }
}

/// Removes `header + len` bytes from `buf` and returns the `len` after the header.
fn take(buf: &mut Vec<u8>, header: usize, len: usize) -> Option<Vec<u8>> {
    if buf.len() < header + len {
        return None;
    }
    let packet = buf[header..header + len].to_vec();
    buf.drain(..header + len);
    Some(packet)
}

/// Abridged: length / 4 in one byte, or `0x7f` + 3 bytes.
struct Abridged;

impl Encoder for Abridged {
    fn encode(&mut self, payload: &[u8], out: &mut Vec<u8>) -> Result<(), TransportError> {
        check_aligned(payload)?;
        check_size(payload.len())?;
        let words = payload.len() / 4;
        if words <= 126 {
            // words <= 126 fits in one byte.
            out.push(words as u8);
        } else {
            out.push(0x7f);
            out.extend_from_slice(&(words as u32).to_le_bytes()[..3]);
        }
        out.extend_from_slice(payload);
        Ok(())
    }
}

impl Decoder for Abridged {
    fn decode(&mut self, buf: &mut Vec<u8>) -> Result<Option<Vec<u8>>, TransportError> {
        let Some(&first) = buf.first() else {
            return Ok(None);
        };
        let (header, words) = if first == 0x7f {
            if buf.len() < 4 {
                return Ok(None);
            }
            (
                4,
                usize::from(buf[1]) | usize::from(buf[2]) << 8 | usize::from(buf[3]) << 16,
            )
        } else {
            (1, usize::from(first))
        };
        let len = words * 4;
        check_size(len)?;
        Ok(take(buf, header, len))
    }
}

/// Intermediate: a 4-byte little-endian length.
struct Intermediate;

impl Encoder for Intermediate {
    fn encode(&mut self, payload: &[u8], out: &mut Vec<u8>) -> Result<(), TransportError> {
        check_aligned(payload)?;
        check_size(payload.len())?;
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(payload);
        Ok(())
    }
}

impl Decoder for Intermediate {
    fn decode(&mut self, buf: &mut Vec<u8>) -> Result<Option<Vec<u8>>, TransportError> {
        if buf.len() < 4 {
            return Ok(None);
        }
        let len = i32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
        let len = usize::try_from(len).map_err(|_| TransportError::InvalidLength {
            len: i64::from(len),
        })?;
        check_size(len)?;
        Ok(take(buf, 4, len))
    }
}

/// Full: `length (payload + 12) | seq | payload | crc32`.
struct FullEncoder {
    seq: u32,
}

impl Encoder for FullEncoder {
    fn encode(&mut self, payload: &[u8], out: &mut Vec<u8>) -> Result<(), TransportError> {
        check_aligned(payload)?;
        check_size(payload.len())?;
        let start = out.len();
        out.extend_from_slice(&((payload.len() + 12) as u32).to_le_bytes());
        out.extend_from_slice(&self.seq.to_le_bytes());
        out.extend_from_slice(payload);
        let crc = crc32fast::hash(&out[start..]);
        out.extend_from_slice(&crc.to_le_bytes());
        self.seq = self.seq.wrapping_add(1);
        Ok(())
    }
}

struct FullDecoder;

impl Decoder for FullDecoder {
    fn decode(&mut self, buf: &mut Vec<u8>) -> Result<Option<Vec<u8>>, TransportError> {
        if buf.len() < 4 {
            return Ok(None);
        }
        let total = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
        if total < 12 {
            return Err(TransportError::InvalidLength { len: total as i64 });
        }
        check_size(total - 12)?;
        if buf.len() < total {
            return Ok(None);
        }
        let crc = u32::from_le_bytes([
            buf[total - 4],
            buf[total - 3],
            buf[total - 2],
            buf[total - 1],
        ]);
        if crc32fast::hash(&buf[..total - 4]) != crc {
            return Err(TransportError::BadChecksum);
        }
        let packet = buf[8..total - 4].to_vec();
        buf.drain(..total);
        Ok(Some(packet))
    }
}

/// AES-256-CTR stream state.
struct Ctr {
    key: [u8; 32],
    iv: [u8; 16],
    state: u8,
}

impl Ctr {
    fn apply(&mut self, data: &[u8]) -> Vec<u8> {
        if data.is_empty() {
            return Vec::new();
        }
        // state is always < 16 and data non-empty, the only error cases.
        ctr256_encrypt(data, &self.key, &mut self.iv, &mut self.state).unwrap_or_default()
    }
}

struct ObfuscatedEncoder {
    inner: Box<dyn Encoder>,
    ctr: Ctr,
}

impl Encoder for ObfuscatedEncoder {
    fn encode(&mut self, payload: &[u8], out: &mut Vec<u8>) -> Result<(), TransportError> {
        let mut framed = Vec::with_capacity(payload.len() + 4);
        self.inner.encode(payload, &mut framed)?;
        out.extend(self.ctr.apply(&framed));
        Ok(())
    }
}

struct ObfuscatedDecoder {
    inner: Box<dyn Decoder>,
    ctr: Ctr,
    plain: Vec<u8>,
}

impl Decoder for ObfuscatedDecoder {
    fn decode(&mut self, buf: &mut Vec<u8>) -> Result<Option<Vec<u8>>, TransportError> {
        if !buf.is_empty() {
            let decrypted = self.ctr.apply(buf);
            self.plain.extend(decrypted);
            buf.clear();
        }
        self.inner.decode(&mut self.plain)
    }
}

/// First ints a nonce must not start with (HTTP verbs, other transport tags, TLS).
const RESERVED_FIRST: [u32; 7] = [
    0x44414548, 0x54534f50, 0x20544547, 0x4954504f, 0xdddddddd, 0xeeeeeeee, 0x02010316,
];

fn valid_nonce(nonce: &[u8; 64]) -> bool {
    let first = u32::from_le_bytes([nonce[0], nonce[1], nonce[2], nonce[3]]);
    nonce[0] != 0xef && !RESERVED_FIRST.contains(&first) && nonce[4..8] != [0, 0, 0, 0]
}

fn obfuscated(
    nonce: Option<[u8; 64]>,
    tag: u8,
    encoder: Box<dyn Encoder>,
    decoder: Box<dyn Decoder>,
) -> Result<Codec, TransportError> {
    let mut nonce = match nonce {
        Some(n) => n,
        None => loop {
            let mut n = [0u8; 64];
            random_bytes(&mut n).map_err(|_| TransportError::Random)?;
            if valid_nonce(&n) {
                break n;
            }
        },
    };
    nonce[56..60].fill(tag);

    let mut reversed = [0u8; 48];
    reversed.copy_from_slice(&nonce[8..56]);
    reversed.reverse();
    let split = |bytes: &[u8]| {
        let mut key = [0u8; 32];
        let mut iv = [0u8; 16];
        key.copy_from_slice(&bytes[..32]);
        iv.copy_from_slice(&bytes[32..48]);
        (key, iv)
    };
    let (enc_key, enc_iv) = split(&nonce[8..56]);
    let (dec_key, dec_iv) = split(&reversed);

    let mut enc = Ctr {
        key: enc_key,
        iv: enc_iv,
        state: 0,
    };
    let encrypted = enc.apply(&nonce);
    let mut init = nonce[..56].to_vec();
    init.extend_from_slice(&encrypted[56..64]);

    Ok(Codec {
        init,
        nonce: Some(nonce),
        encoder: Box::new(ObfuscatedEncoder {
            inner: encoder,
            ctr: enc,
        }),
        decoder: Box::new(ObfuscatedDecoder {
            inner: decoder,
            ctr: Ctr {
                key: dec_key,
                iv: dec_iv,
                state: 0,
            },
            plain: Vec::new(),
        }),
    })
}
