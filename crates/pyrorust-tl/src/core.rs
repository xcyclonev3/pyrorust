//! TL objects pyrofork parses by hand (`pyrogram/raw/core`): they are
//! commented out in `sys_msgs.tl` because their bodies are untyped.

use std::io::Read;

use crate::{Deserializable, DeserializeError, Identifiable, Reader, Serializable};

/// Most a `gzip_packed` payload may decompress to (hostile servers could
/// otherwise send a decompression bomb).
pub const MAX_DECOMPRESSED_SIZE: usize = 64 * 1024 * 1024;

/// One message of a container: `msg_id:long seqno:int bytes:int body:Object`
/// (id 0x5bb8e511, bare inside containers).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    /// Message id.
    pub msg_id: i64,
    /// Sequence number.
    pub seq_no: i32,
    /// The serialised body (its length is written before it).
    pub body: Vec<u8>,
}

impl Serializable for Message {
    fn serialize(&self, buf: &mut Vec<u8>) {
        self.msg_id.serialize(buf);
        self.seq_no.serialize(buf);
        // Bodies are far below 2 GiB (MTProto packets are limited to a few MiB).
        (self.body.len() as i32).serialize(buf);
        buf.extend_from_slice(&self.body);
    }
}

impl Deserializable for Message {
    fn deserialize(reader: &mut Reader<'_>) -> Result<Self, DeserializeError> {
        let msg_id = i64::deserialize(reader)?;
        let seq_no = i32::deserialize(reader)?;
        let len = i32::deserialize(reader)?;
        let len = usize::try_from(len).map_err(|_| DeserializeError::InvalidLength { len })?;
        let body = reader.read(len)?.to_vec();
        Ok(Message {
            msg_id,
            seq_no,
            body,
        })
    }
}

/// `msg_container#73f1f8dc messages:vector<message>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageContainer {
    /// The contained messages.
    pub messages: Vec<Message>,
}

impl Identifiable for MessageContainer {
    const CONSTRUCTOR_ID: u32 = 0x73f1f8dc;
}

impl Serializable for MessageContainer {
    fn serialize(&self, buf: &mut Vec<u8>) {
        Self::CONSTRUCTOR_ID.serialize(buf);
        (self.messages.len() as i32).serialize(buf);
        for message in &self.messages {
            message.serialize(buf);
        }
    }
}

impl Deserializable for MessageContainer {
    fn deserialize(reader: &mut Reader<'_>) -> Result<Self, DeserializeError> {
        let id = u32::deserialize(reader)?;
        if id != Self::CONSTRUCTOR_ID {
            return Err(DeserializeError::UnexpectedConstructor { id });
        }
        let len = i32::deserialize(reader)?;
        let count = usize::try_from(len).map_err(|_| DeserializeError::InvalidLength { len })?;
        // A message header alone is 16 bytes.
        let mut messages = Vec::with_capacity(count.min(reader.remaining().len() / 16));
        for _ in 0..count {
            messages.push(Message::deserialize(reader)?);
        }
        Ok(MessageContainer { messages })
    }
}

/// `rpc_result#f35c6d01 req_msg_id:long result:Object`.
///
/// The result is kept serialised: its type depends on the request, which
/// only the session knows (see [`crate::RemoteCall::Return`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RpcResult {
    /// The msg_id of the request answered.
    pub req_msg_id: i64,
    /// The serialised result (possibly `gzip_packed` or `rpc_error`).
    pub result: Vec<u8>,
}

impl Identifiable for RpcResult {
    const CONSTRUCTOR_ID: u32 = 0xf35c6d01;
}

impl Serializable for RpcResult {
    fn serialize(&self, buf: &mut Vec<u8>) {
        Self::CONSTRUCTOR_ID.serialize(buf);
        self.req_msg_id.serialize(buf);
        buf.extend_from_slice(&self.result);
    }
}

impl Deserializable for RpcResult {
    /// Reads the id and `req_msg_id`, then takes **all remaining bytes** as
    /// the result: call it on the body of one message.
    fn deserialize(reader: &mut Reader<'_>) -> Result<Self, DeserializeError> {
        let id = u32::deserialize(reader)?;
        if id != Self::CONSTRUCTOR_ID {
            return Err(DeserializeError::UnexpectedConstructor { id });
        }
        let req_msg_id = i64::deserialize(reader)?;
        Ok(RpcResult {
            req_msg_id,
            result: reader.read_rest().to_vec(),
        })
    }
}

/// `gzip_packed#3072cfa1 packed_data:bytes`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GzipPacked {
    /// The gzip stream.
    pub packed_data: Vec<u8>,
}

impl GzipPacked {
    /// Compresses serialised data.
    pub fn new(unpacked: &[u8]) -> Self {
        use std::io::Write;
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        // Writing to a Vec cannot fail.
        let _ = encoder.write_all(unpacked);
        GzipPacked {
            packed_data: encoder.finish().unwrap_or_default(),
        }
    }

    /// Decompresses the payload, refusing more than [`MAX_DECOMPRESSED_SIZE`] bytes.
    pub fn decompress(&self) -> Result<Vec<u8>, DeserializeError> {
        let limit = MAX_DECOMPRESSED_SIZE;
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(self.packed_data.as_slice())
            .take(limit as u64 + 1)
            .read_to_end(&mut out)
            .map_err(|_| DeserializeError::Gzip)?;
        if out.len() > limit {
            return Err(DeserializeError::GzipTooLarge { limit });
        }
        Ok(out)
    }
}

impl Identifiable for GzipPacked {
    const CONSTRUCTOR_ID: u32 = 0x3072cfa1;
}

impl Serializable for GzipPacked {
    fn serialize(&self, buf: &mut Vec<u8>) {
        Self::CONSTRUCTOR_ID.serialize(buf);
        self.packed_data.serialize(buf);
    }
}

impl Deserializable for GzipPacked {
    fn deserialize(reader: &mut Reader<'_>) -> Result<Self, DeserializeError> {
        let id = u32::deserialize(reader)?;
        if id != Self::CONSTRUCTOR_ID {
            return Err(DeserializeError::UnexpectedConstructor { id });
        }
        Ok(GzipPacked {
            packed_data: Vec::<u8>::deserialize(reader)?,
        })
    }
}

/// `future_salt#0949d9dc valid_since:int valid_until:int salt:long` (bare in `future_salts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FutureSalt {
    /// Unix time from which the salt is valid.
    pub valid_since: i32,
    /// Unix time until which the salt is valid.
    pub valid_until: i32,
    /// The salt.
    pub salt: i64,
}

impl Serializable for FutureSalt {
    fn serialize(&self, buf: &mut Vec<u8>) {
        self.valid_since.serialize(buf);
        self.valid_until.serialize(buf);
        self.salt.serialize(buf);
    }
}

impl Deserializable for FutureSalt {
    fn deserialize(reader: &mut Reader<'_>) -> Result<Self, DeserializeError> {
        Ok(FutureSalt {
            valid_since: i32::deserialize(reader)?,
            valid_until: i32::deserialize(reader)?,
            salt: i64::deserialize(reader)?,
        })
    }
}

/// `future_salts#ae500895 req_msg_id:long now:int salts:vector<future_salt>`
/// (the answer of `get_future_salts`; the vector is bare).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FutureSalts {
    /// The request answered.
    pub req_msg_id: i64,
    /// Server time.
    pub now: i32,
    /// Upcoming salts.
    pub salts: Vec<FutureSalt>,
}

impl Identifiable for FutureSalts {
    const CONSTRUCTOR_ID: u32 = 0xae500895;
}

impl Serializable for FutureSalts {
    fn serialize(&self, buf: &mut Vec<u8>) {
        Self::CONSTRUCTOR_ID.serialize(buf);
        self.req_msg_id.serialize(buf);
        self.now.serialize(buf);
        (self.salts.len() as i32).serialize(buf);
        for salt in &self.salts {
            salt.serialize(buf);
        }
    }
}

impl Deserializable for FutureSalts {
    fn deserialize(reader: &mut Reader<'_>) -> Result<Self, DeserializeError> {
        let id = u32::deserialize(reader)?;
        if id != Self::CONSTRUCTOR_ID {
            return Err(DeserializeError::UnexpectedConstructor { id });
        }
        let req_msg_id = i64::deserialize(reader)?;
        let now = i32::deserialize(reader)?;
        let len = i32::deserialize(reader)?;
        let count = usize::try_from(len).map_err(|_| DeserializeError::InvalidLength { len })?;
        let mut salts = Vec::with_capacity(count.min(reader.remaining().len() / 16));
        for _ in 0..count {
            salts.push(FutureSalt::deserialize(reader)?);
        }
        Ok(FutureSalts {
            req_msg_id,
            now,
            salts,
        })
    }
}
