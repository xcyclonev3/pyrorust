//! Serialisation of TL values.

/// A value that can be written in TL form.
pub trait Serializable {
    /// Appends the TL encoding of `self` to `buf`.
    fn serialize(&self, buf: &mut Vec<u8>);

    /// The TL encoding of `self`.
    fn to_bytes(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        self.serialize(&mut buf);
        buf
    }
}

/// `Bool` constructor ids.
pub(crate) const BOOL_TRUE: u32 = 0x997275b5;
pub(crate) const BOOL_FALSE: u32 = 0xbc799737;
/// `Vector` constructor id.
pub(crate) const VECTOR: u32 = 0x1cb5c415;

impl Serializable for u32 {
    fn serialize(&self, buf: &mut Vec<u8>) {
        buf.extend_from_slice(&self.to_le_bytes());
    }
}

impl Serializable for i32 {
    fn serialize(&self, buf: &mut Vec<u8>) {
        buf.extend_from_slice(&self.to_le_bytes());
    }
}

impl Serializable for i64 {
    fn serialize(&self, buf: &mut Vec<u8>) {
        buf.extend_from_slice(&self.to_le_bytes());
    }
}

impl Serializable for f64 {
    fn serialize(&self, buf: &mut Vec<u8>) {
        buf.extend_from_slice(&self.to_le_bytes());
    }
}

/// `int128` / `int256` (little-endian, as on the wire).
impl<const N: usize> Serializable for [u8; N] {
    fn serialize(&self, buf: &mut Vec<u8>) {
        buf.extend_from_slice(self);
    }
}

impl Serializable for bool {
    fn serialize(&self, buf: &mut Vec<u8>) {
        let id = if *self { BOOL_TRUE } else { BOOL_FALSE };
        id.serialize(buf);
    }
}

/// TL `bytes`: 1-byte length (or 254 + 3-byte length), data, padding to 4 bytes.
impl Serializable for [u8] {
    fn serialize(&self, buf: &mut Vec<u8>) {
        let len = self.len();
        let header = if len <= 253 {
            // len <= 253 fits in one byte.
            buf.push(len as u8);
            1
        } else {
            buf.push(254);
            // TL limits bytes to 2^24 - 1; longer input is a caller bug, truncated like pyrofork.
            buf.extend_from_slice(&(len as u32).to_le_bytes()[..3]);
            4
        };
        buf.extend_from_slice(self);
        let padding = (4 - (header + len) % 4) % 4;
        buf.extend(std::iter::repeat_n(0u8, padding));
    }
}

impl Serializable for Vec<u8> {
    fn serialize(&self, buf: &mut Vec<u8>) {
        self.as_slice().serialize(buf);
    }
}

impl Serializable for str {
    fn serialize(&self, buf: &mut Vec<u8>) {
        self.as_bytes().serialize(buf);
    }
}

impl Serializable for String {
    fn serialize(&self, buf: &mut Vec<u8>) {
        self.as_bytes().serialize(buf);
    }
}

/// Boxed `Vector<T>`: constructor id, count, items.
impl<T: Serializable> Serializable for Vec<T> {
    fn serialize(&self, buf: &mut Vec<u8>) {
        VECTOR.serialize(buf);
        // More than i32::MAX items cannot be sent anyway.
        (self.len() as i32).serialize(buf);
        for item in self {
            item.serialize(buf);
        }
    }
}

impl<T: Serializable + ?Sized> Serializable for &T {
    fn serialize(&self, buf: &mut Vec<u8>) {
        (**self).serialize(buf);
    }
}

impl<T: Serializable + ?Sized> Serializable for Box<T> {
    fn serialize(&self, buf: &mut Vec<u8>) {
        (**self).serialize(buf);
    }
}
