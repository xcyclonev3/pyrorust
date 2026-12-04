//! Deserialisation of TL values from untrusted bytes.

use crate::serialize::{BOOL_FALSE, BOOL_TRUE, VECTOR};

/// Maximum nesting of boxed objects; deeper input is rejected instead of
/// risking a stack overflow on hostile data.
pub const MAX_DEPTH: u32 = 64;

/// Why bytes could not be read as a TL value.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum DeserializeError {
    /// The data ended before the value did.
    #[error("unexpected end of data")]
    UnexpectedEof,
    /// A constructor id that is not valid here.
    #[error("unexpected constructor {id:#010x}")]
    UnexpectedConstructor {
        /// The id read.
        id: u32,
    },
    /// A vector with a negative item count.
    #[error("invalid vector length {len}")]
    InvalidLength {
        /// The count read.
        len: i32,
    },
    /// Objects nested deeper than [`MAX_DEPTH`].
    #[error("objects nested deeper than {MAX_DEPTH}")]
    TooDeep,
    /// A `gzip_packed` payload that is not valid gzip.
    #[error("invalid gzip data")]
    Gzip,
    /// A `gzip_packed` payload that decompresses to more than the allowed size.
    #[error("gzip data decompresses to more than {limit} bytes")]
    GzipTooLarge {
        /// The limit in bytes.
        limit: usize,
    },
}

/// A cursor over TL data.
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    depth: u32,
}

impl<'a> Reader<'a> {
    /// A reader at the start of `data`.
    pub fn new(data: &'a [u8]) -> Self {
        Reader {
            data,
            pos: 0,
            depth: 0,
        }
    }

    /// Bytes read so far.
    pub fn position(&self) -> usize {
        self.pos
    }

    /// The bytes not read yet.
    pub fn remaining(&self) -> &'a [u8] {
        self.data.get(self.pos..).unwrap_or_default()
    }

    /// Reads exactly `n` bytes.
    pub fn read(&mut self, n: usize) -> Result<&'a [u8], DeserializeError> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or(DeserializeError::UnexpectedEof)?;
        let bytes = self
            .data
            .get(self.pos..end)
            .ok_or(DeserializeError::UnexpectedEof)?;
        self.pos = end;
        Ok(bytes)
    }

    /// Reads all remaining bytes.
    pub fn read_rest(&mut self) -> &'a [u8] {
        let rest = self.remaining();
        self.pos = self.data.len();
        rest
    }

    fn read_array<const N: usize>(&mut self) -> Result<[u8; N], DeserializeError> {
        let mut out = [0u8; N];
        out.copy_from_slice(self.read(N)?);
        Ok(out)
    }

    /// Runs `f` one nesting level deeper, failing with
    /// [`DeserializeError::TooDeep`] past [`MAX_DEPTH`].
    pub fn nested<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, DeserializeError>,
    ) -> Result<T, DeserializeError> {
        if self.depth >= MAX_DEPTH {
            return Err(DeserializeError::TooDeep);
        }
        self.depth += 1;
        let result = f(self);
        self.depth -= 1;
        result
    }
}

/// A value that can be read from TL data.
pub trait Deserializable: Sized {
    /// Reads one value, advancing `reader`.
    fn deserialize(reader: &mut Reader<'_>) -> Result<Self, DeserializeError>;

    /// Reads one value from the start of `data` (trailing bytes are ignored).
    fn from_bytes(data: &[u8]) -> Result<Self, DeserializeError> {
        Self::deserialize(&mut Reader::new(data))
    }
}

impl Deserializable for u32 {
    fn deserialize(reader: &mut Reader<'_>) -> Result<Self, DeserializeError> {
        Ok(u32::from_le_bytes(reader.read_array()?))
    }
}

impl Deserializable for i32 {
    fn deserialize(reader: &mut Reader<'_>) -> Result<Self, DeserializeError> {
        Ok(i32::from_le_bytes(reader.read_array()?))
    }
}

impl Deserializable for i64 {
    fn deserialize(reader: &mut Reader<'_>) -> Result<Self, DeserializeError> {
        Ok(i64::from_le_bytes(reader.read_array()?))
    }
}

impl Deserializable for f64 {
    fn deserialize(reader: &mut Reader<'_>) -> Result<Self, DeserializeError> {
        Ok(f64::from_le_bytes(reader.read_array()?))
    }
}

impl<const N: usize> Deserializable for [u8; N] {
    fn deserialize(reader: &mut Reader<'_>) -> Result<Self, DeserializeError> {
        reader.read_array()
    }
}

/// `Bool`: only `boolTrue`/`boolFalse` are accepted (pyrofork reads any other id as false).
impl Deserializable for bool {
    fn deserialize(reader: &mut Reader<'_>) -> Result<Self, DeserializeError> {
        match u32::deserialize(reader)? {
            BOOL_TRUE => Ok(true),
            BOOL_FALSE => Ok(false),
            id => Err(DeserializeError::UnexpectedConstructor { id }),
        }
    }
}

impl Deserializable for Vec<u8> {
    fn deserialize(reader: &mut Reader<'_>) -> Result<Self, DeserializeError> {
        let first = reader.read(1)?[0];
        let (len, header) = if first <= 253 {
            (usize::from(first), 1)
        } else {
            let b = reader.read(3)?;
            (
                usize::from(b[0]) | usize::from(b[1]) << 8 | usize::from(b[2]) << 16,
                4,
            )
        };
        let data = reader.read(len)?.to_vec();
        reader.read((4 - (header + len) % 4) % 4)?;
        Ok(data)
    }
}

/// TL `string`: invalid UTF-8 is replaced with U+FFFD, as pyrofork does.
impl Deserializable for String {
    fn deserialize(reader: &mut Reader<'_>) -> Result<Self, DeserializeError> {
        let bytes = Vec::<u8>::deserialize(reader)?;
        Ok(match String::from_utf8(bytes) {
            Ok(s) => s,
            Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
        })
    }
}

/// Boxed `Vector<T>`.
impl<T: Deserializable> Deserializable for Vec<T> {
    fn deserialize(reader: &mut Reader<'_>) -> Result<Self, DeserializeError> {
        let id = u32::deserialize(reader)?;
        if id != VECTOR {
            return Err(DeserializeError::UnexpectedConstructor { id });
        }
        let len = i32::deserialize(reader)?;
        let count = usize::try_from(len).map_err(|_| DeserializeError::InvalidLength { len })?;
        // Every item takes at least 4 bytes: do not let a forged count allocate more than the data.
        let mut items = Vec::with_capacity(count.min(reader.remaining().len() / 4));
        for _ in 0..count {
            items.push(T::deserialize(reader)?);
        }
        Ok(items)
    }
}

impl<T: Deserializable> Deserializable for Box<T> {
    fn deserialize(reader: &mut Reader<'_>) -> Result<Self, DeserializeError> {
        T::deserialize(reader).map(Box::new)
    }
}
