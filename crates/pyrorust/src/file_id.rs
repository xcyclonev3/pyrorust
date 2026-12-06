//! Bot API compatible `file_id` / `file_unique_id`.
//!
//! A file id is url-safe base64 (no padding) of a zero-run-length-encoded little-endian structure
//! ending with the minor and major version. Encoding gives the same ids as Pyrogram and pyrofork
//! byte for byte, including their quirks (see the notes on [`FileId::encode`] and
//! [`FileUniqueId::encode`]).

/// Why a file id could not be decoded.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum FileIdError {
    /// Not url-safe base64.
    #[error("invalid base64")]
    InvalidBase64,
    /// The data ends too early.
    #[error("file id too short")]
    Truncated,
    /// An unknown file type.
    #[error("unknown file_type {0}")]
    UnknownFileType(i32),
    /// An unknown thumbnail source.
    #[error("unknown thumbnail_source {0}")]
    UnknownThumbnailSource(i32),
    /// A file unique type without a decoder.
    #[error("unknown file_unique_type {0}")]
    UnknownUniqueType(i32),
    /// A thumbnail size that is not a character.
    #[error("invalid thumbnail size {0}")]
    InvalidThumbnailSize(i32),
}

/// File types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
#[non_exhaustive]
pub enum FileType {
    Thumbnail = 0,
    ChatPhoto = 1,
    Photo = 2,
    Voice = 3,
    Video = 4,
    Document = 5,
    Encrypted = 6,
    Temp = 7,
    Sticker = 8,
    Audio = 9,
    Animation = 10,
    EncryptedThumbnail = 11,
    Wallpaper = 12,
    VideoNote = 13,
    SecureRaw = 14,
    Secure = 15,
    Background = 16,
    DocumentAsFile = 17,
}

impl FileType {
    const ALL: [FileType; 18] = [
        FileType::Thumbnail,
        FileType::ChatPhoto,
        FileType::Photo,
        FileType::Voice,
        FileType::Video,
        FileType::Document,
        FileType::Encrypted,
        FileType::Temp,
        FileType::Sticker,
        FileType::Audio,
        FileType::Animation,
        FileType::EncryptedThumbnail,
        FileType::Wallpaper,
        FileType::VideoNote,
        FileType::SecureRaw,
        FileType::Secure,
        FileType::Background,
        FileType::DocumentAsFile,
    ];

    fn from_i32(value: i32) -> Option<Self> {
        Self::ALL.iter().copied().find(|t| *t as i32 == value)
    }

    /// The lower-case name of the type (`"video_note"`), used in generated
    /// download file names.
    pub fn name(self) -> &'static str {
        match self {
            FileType::Thumbnail => "thumbnail",
            FileType::ChatPhoto => "chat_photo",
            FileType::Photo => "photo",
            FileType::Voice => "voice",
            FileType::Video => "video",
            FileType::Document => "document",
            FileType::Encrypted => "encrypted",
            FileType::Temp => "temp",
            FileType::Sticker => "sticker",
            FileType::Audio => "audio",
            FileType::Animation => "animation",
            FileType::EncryptedThumbnail => "encrypted_thumbnail",
            FileType::Wallpaper => "wallpaper",
            FileType::VideoNote => "video_note",
            FileType::SecureRaw => "secure_raw",
            FileType::Secure => "secure",
            FileType::Background => "background",
            FileType::DocumentAsFile => "document_as_file",
        }
    }

    /// Photo-like types carry a volume id and a thumbnail source.
    pub fn is_photo(self) -> bool {
        matches!(
            self,
            FileType::Thumbnail
                | FileType::ChatPhoto
                | FileType::Photo
                | FileType::Wallpaper
                | FileType::EncryptedThumbnail
        )
    }
}

/// Where a photo-like file comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhotoSource {
    /// Legacy location (major version < 4, or source 0).
    Legacy {
        /// Secret.
        secret: i64,
        /// Local id.
        local_id: i32,
    },
    /// A thumbnail of a document (source 1).
    Thumbnail {
        /// The file type of the thumbnail (raw value).
        thumbnail_file_type: i32,
        /// Size letter (`m`, `s`, ...).
        thumbnail_size: char,
        /// Local id.
        local_id: i32,
    },
    /// A chat photo (sources 2 small and 3 big).
    ChatPhoto {
        /// Big (3) or small (2).
        big: bool,
        /// Bot-API style chat id.
        chat_id: i64,
        /// Access hash of the chat.
        chat_access_hash: i64,
        /// Local id.
        local_id: i32,
    },
    /// A sticker set thumbnail (source 4).
    StickerSetThumbnail {
        /// Sticker set id.
        sticker_set_id: i64,
        /// Sticker set access hash.
        sticker_set_access_hash: i64,
        /// Local id.
        local_id: i32,
    },
}

/// What a file id points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileLocation {
    /// A web file.
    Web {
        /// URL.
        url: String,
        /// Access hash.
        access_hash: i64,
    },
    /// A document-like file.
    Document {
        /// Document id.
        media_id: i64,
        /// Access hash.
        access_hash: i64,
    },
    /// A photo-like file.
    Photo {
        /// Photo id.
        media_id: i64,
        /// Access hash.
        access_hash: i64,
        /// Volume id.
        volume_id: i64,
        /// Source and its fields.
        source: PhotoSource,
    },
}

/// A decoded file id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileId {
    /// Major version (4 for current ids).
    pub major: u8,
    /// Minor version.
    pub minor: u8,
    /// File type.
    pub file_type: FileType,
    /// Data center of the file.
    pub dc_id: i32,
    /// File reference (empty if none).
    pub file_reference: Vec<u8>,
    /// What it points at.
    pub location: FileLocation,
}

const WEB_LOCATION_FLAG: i32 = 1 << 24;
const FILE_REFERENCE_FLAG: i32 = 1 << 25;

/// The major version written at the end of file ids.
pub const MAJOR: u8 = 4;
/// The minor version written at the end of file ids.
pub const MINOR: u8 = 30;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Url-safe base64 without padding.
pub fn b64_encode(data: &[u8]) -> String {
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

/// Decodes url-safe base64 with or without padding, as pyrofork does: standard base64 (`+`, `/`)
/// reads too, and other characters are skipped (see
/// [`pyrorust_storage::urlsafe_b64decode`]).
pub fn b64_decode(text: &str) -> Result<Vec<u8>, FileIdError> {
    pyrorust_storage::urlsafe_b64decode(text).ok_or(FileIdError::InvalidBase64)
}

/// Zero-run-length encoding: each run of zeros becomes `0, count`. A run longer than 255 becomes
/// several (`0, 255, 0, rest`), which every decoder reads back (Pyrogram fails to encode it: `bytes
/// must be in range(0, 256)`).
pub fn rle_encode(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut zeros = 0u8;
    for &b in data {
        if b == 0 {
            if zeros == u8::MAX {
                out.extend([0, zeros]);
                zeros = 0;
            }
            zeros += 1;
        } else {
            if zeros > 0 {
                out.extend([0, zeros]);
                zeros = 0;
            }
            out.push(b);
        }
    }
    if zeros > 0 {
        out.extend([0, zeros]);
    }
    out
}

/// Inverse of [`rle_encode`].
pub fn rle_decode(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() * 2);
    let mut zero = false;
    for &b in data {
        if b == 0 {
            zero = true;
            continue;
        }
        if zero {
            out.extend(std::iter::repeat_n(0, usize::from(b)));
            zero = false;
        } else {
            out.push(b);
        }
    }
    out
}

struct Cursor<'a> {
    data: &'a [u8],
}

impl Cursor<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], FileIdError> {
        if self.data.len() < n {
            return Err(FileIdError::Truncated);
        }
        let (head, tail) = self.data.split_at(n);
        self.data = tail;
        Ok(head)
    }
    fn i32(&mut self) -> Result<i32, FileIdError> {
        let b = self.take(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn i64(&mut self) -> Result<i64, FileIdError> {
        let b = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        Ok(i64::from_le_bytes(a))
    }
    /// TL `bytes`.
    fn bytes(&mut self) -> Result<Vec<u8>, FileIdError> {
        let mut reader = pyrorust_tl::Reader::new(self.data);
        let value = <Vec<u8> as pyrorust_tl::Deserializable>::deserialize(&mut reader)
            .map_err(|_| FileIdError::Truncated)?;
        self.data = &self.data[reader.position()..];
        Ok(value)
    }
    /// TL `bytes` read as pyrofork reads them: what is left when the data stops early (no length
    /// byte reads as empty).
    fn bytes_lenient(&mut self) -> Vec<u8> {
        let Some((&first, rest)) = self.data.split_first() else {
            return Vec::new();
        };
        let (len, header, rest) = if first <= 253 {
            (usize::from(first), 1, rest)
        } else {
            let n = rest.len().min(3);
            let mut b = [0u8; 4];
            b[..n].copy_from_slice(&rest[..n]);
            (u32::from_le_bytes(b) as usize, 4, &rest[n..])
        };
        let n = len.min(rest.len());
        let value = rest[..n].to_vec();
        let padding = (header + len).next_multiple_of(4) - header - len;
        self.data = &rest[n + padding.min(rest.len() - n)..];
        value
    }
}

fn tl_bytes(data: &[u8]) -> Vec<u8> {
    pyrorust_tl::Serializable::to_bytes(data)
}

impl FileId {
    /// Decodes a Bot API file id.
    pub fn decode(file_id: &str) -> Result<Self, FileIdError> {
        let decoded = rle_decode(&b64_decode(file_id)?);
        let &major = decoded.last().ok_or(FileIdError::Truncated)?;
        let (minor, body) = if major < 4 {
            (0, &decoded[..decoded.len() - 1])
        } else {
            if decoded.len() < 2 {
                return Err(FileIdError::Truncated);
            }
            (decoded[decoded.len() - 2], &decoded[..decoded.len() - 2])
        };
        let mut c = Cursor { data: body };
        let raw_type = c.i32()?;
        let dc_id = c.i32()?;
        let web = raw_type & WEB_LOCATION_FLAG != 0;
        let has_reference = raw_type & FILE_REFERENCE_FLAG != 0;
        let type_value = raw_type & !WEB_LOCATION_FLAG & !FILE_REFERENCE_FLAG;
        let file_type =
            FileType::from_i32(type_value).ok_or(FileIdError::UnknownFileType(type_value))?;

        if web {
            let url = String::from_utf8_lossy(&c.bytes()?).into_owned();
            let access_hash = c.i64()?;
            return Ok(FileId {
                major,
                minor,
                file_type,
                dc_id,
                file_reference: Vec::new(),
                location: FileLocation::Web { url, access_hash },
            });
        }
        let file_reference = if has_reference {
            c.bytes()?
        } else {
            Vec::new()
        };
        let media_id = c.i64()?;
        let access_hash = c.i64()?;
        let location = if file_type.is_photo() {
            let volume_id = c.i64()?;
            let source = if major < 4 { 0 } else { c.i32()? };
            let source = match source {
                0 => PhotoSource::Legacy {
                    secret: c.i64()?,
                    local_id: c.i32()?,
                },
                1 => {
                    let thumbnail_file_type = c.i32()?;
                    let size = c.i32()?;
                    let thumbnail_size = u32::try_from(size)
                        .ok()
                        .and_then(char::from_u32)
                        .ok_or(FileIdError::InvalidThumbnailSize(size))?;
                    PhotoSource::Thumbnail {
                        thumbnail_file_type,
                        thumbnail_size,
                        local_id: c.i32()?,
                    }
                }
                2 | 3 => PhotoSource::ChatPhoto {
                    big: source == 3,
                    chat_id: c.i64()?,
                    chat_access_hash: c.i64()?,
                    local_id: c.i32()?,
                },
                4 => PhotoSource::StickerSetThumbnail {
                    sticker_set_id: c.i64()?,
                    sticker_set_access_hash: c.i64()?,
                    local_id: c.i32()?,
                },
                other => return Err(FileIdError::UnknownThumbnailSource(other)),
            };
            FileLocation::Photo {
                media_id,
                access_hash,
                volume_id,
                source,
            }
        } else {
            FileLocation::Document {
                media_id,
                access_hash,
            }
        };
        Ok(FileId {
            major,
            minor,
            file_type,
            dc_id,
            file_reference,
            location,
        })
    }

    /// Encodes with the id's own version.
    ///
    /// A document id with neither URL nor file reference gets `minor, major` written
    /// twice, so decoded ids encode back to the same string.
    pub fn encode(&self) -> String {
        let mut out = Vec::with_capacity(64);
        let mut raw_type = self.file_type as i32;
        let url = match &self.location {
            FileLocation::Web { url, .. } => Some(url),
            _ => None,
        };
        if url.is_some() {
            raw_type |= WEB_LOCATION_FLAG;
        }
        if !self.file_reference.is_empty() {
            raw_type |= FILE_REFERENCE_FLAG;
        }
        out.extend_from_slice(&raw_type.to_le_bytes());
        out.extend_from_slice(&self.dc_id.to_le_bytes());
        if let Some(url) = url {
            out.extend(tl_bytes(url.as_bytes()));
        }
        if !self.file_reference.is_empty() {
            out.extend(tl_bytes(&self.file_reference));
        }
        match &self.location {
            FileLocation::Web { access_hash, .. } => {
                out.extend_from_slice(&access_hash.to_le_bytes())
            }
            FileLocation::Document {
                media_id,
                access_hash,
            } => {
                out.extend_from_slice(&media_id.to_le_bytes());
                out.extend_from_slice(&access_hash.to_le_bytes());
                if raw_type == self.file_type as i32 {
                    out.extend_from_slice(&i32::from(self.minor).to_le_bytes());
                    out.extend_from_slice(&i32::from(self.major).to_le_bytes());
                }
            }
            FileLocation::Photo {
                media_id,
                access_hash,
                volume_id,
                source,
            } => {
                out.extend_from_slice(&media_id.to_le_bytes());
                out.extend_from_slice(&access_hash.to_le_bytes());
                out.extend_from_slice(&volume_id.to_le_bytes());
                let source_value: i32 = match source {
                    PhotoSource::Legacy { .. } => 0,
                    PhotoSource::Thumbnail { .. } => 1,
                    PhotoSource::ChatPhoto { big: false, .. } => 2,
                    PhotoSource::ChatPhoto { big: true, .. } => 3,
                    PhotoSource::StickerSetThumbnail { .. } => 4,
                };
                if self.major >= 4 {
                    out.extend_from_slice(&source_value.to_le_bytes());
                }
                match source {
                    PhotoSource::Legacy { secret, local_id } => {
                        out.extend_from_slice(&secret.to_le_bytes());
                        out.extend_from_slice(&local_id.to_le_bytes());
                    }
                    PhotoSource::Thumbnail {
                        thumbnail_file_type,
                        thumbnail_size,
                        local_id,
                    } => {
                        out.extend_from_slice(&thumbnail_file_type.to_le_bytes());
                        out.extend_from_slice(&(*thumbnail_size as i32).to_le_bytes());
                        out.extend_from_slice(&local_id.to_le_bytes());
                    }
                    PhotoSource::ChatPhoto {
                        chat_id,
                        chat_access_hash,
                        local_id,
                        ..
                    } => {
                        out.extend_from_slice(&chat_id.to_le_bytes());
                        out.extend_from_slice(&chat_access_hash.to_le_bytes());
                        out.extend_from_slice(&local_id.to_le_bytes());
                    }
                    PhotoSource::StickerSetThumbnail {
                        sticker_set_id,
                        sticker_set_access_hash,
                        local_id,
                    } => {
                        out.extend_from_slice(&sticker_set_id.to_le_bytes());
                        out.extend_from_slice(&sticker_set_access_hash.to_le_bytes());
                        out.extend_from_slice(&local_id.to_le_bytes());
                    }
                }
            }
        }
        out.push(self.minor);
        out.push(self.major);
        b64_encode(&rle_encode(&out))
    }

    /// The media id (document or photo id), if any.
    pub fn media_id(&self) -> Option<i64> {
        match &self.location {
            FileLocation::Document { media_id, .. } | FileLocation::Photo { media_id, .. } => {
                Some(*media_id)
            }
            FileLocation::Web { .. } => None,
        }
    }

    /// The access hash.
    pub fn access_hash(&self) -> i64 {
        match &self.location {
            FileLocation::Web { access_hash, .. }
            | FileLocation::Document { access_hash, .. }
            | FileLocation::Photo { access_hash, .. } => *access_hash,
        }
    }

    /// The photo source, for photo-like ids.
    pub fn photo_source(&self) -> Option<&PhotoSource> {
        match &self.location {
            FileLocation::Photo { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// File unique types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum FileUniqueType {
    Web = 0,
    Photo = 1,
    Document = 2,
    Secure = 3,
    Encrypted = 4,
    Temp = 5,
}

/// A decoded `file_unique_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileUniqueId {
    /// A web file.
    Web {
        /// URL.
        url: String,
    },
    /// A photo-like file.
    Photo {
        /// Volume id.
        volume_id: i64,
        /// Local id.
        local_id: i32,
    },
    /// A document-like file.
    Document {
        /// Document id.
        media_id: i64,
    },
}

impl FileUniqueId {
    /// The type.
    pub fn file_unique_type(&self) -> FileUniqueType {
        match self {
            FileUniqueId::Web { .. } => FileUniqueType::Web,
            FileUniqueId::Photo { .. } => FileUniqueType::Photo,
            FileUniqueId::Document { .. } => FileUniqueType::Document,
        }
    }

    /// Decodes a `file_unique_id`.
    pub fn decode(file_unique_id: &str) -> Result<Self, FileIdError> {
        let decoded = rle_decode(&b64_decode(file_unique_id)?);
        let mut c = Cursor { data: &decoded };
        match c.i32()? {
            // A web id holds only the first byte of its URL (see `encode`): as pyrofork, the URL
            // reads as what follows that byte, usually nothing.
            0 => Ok(FileUniqueId::Web {
                url: String::from_utf8_lossy(&c.bytes_lenient()).into_owned(),
            }),
            1 if c.data.len() == 12 => Ok(FileUniqueId::Photo {
                volume_id: c.i64()?,
                local_id: c.i32()?,
            }),
            2 if c.data.len() == 8 => Ok(FileUniqueId::Document { media_id: c.i64()? }),
            1 | 2 => Err(FileIdError::Truncated),
            other => Err(FileIdError::UnknownUniqueType(other)),
        }
    }

    /// Encodes the unique id. For web ids only the first byte of the serialised URL is packed, as
    /// Pyrogram does; this is kept so the ids are the same.
    pub fn encode(&self) -> String {
        let mut out = Vec::with_capacity(16);
        out.extend_from_slice(&(self.file_unique_type() as i32).to_le_bytes());
        match self {
            FileUniqueId::Web { url } => out.extend(tl_bytes(url.as_bytes()).into_iter().take(1)),
            FileUniqueId::Photo {
                volume_id,
                local_id,
            } => {
                out.extend_from_slice(&volume_id.to_le_bytes());
                out.extend_from_slice(&local_id.to_le_bytes());
            }
            FileUniqueId::Document { media_id } => out.extend_from_slice(&media_id.to_le_bytes()),
        }
        b64_encode(&rle_encode(&out))
    }
}
