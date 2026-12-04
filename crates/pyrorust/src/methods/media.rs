//! Sending media (port of pyrogram/methods/messages send_photo, send_document,
//! send_video, send_audio, send_voice, send_animation, send_video_note,
//! send_sticker and send_cached_media): from a file to upload, a URL, or a
//! file id.

use std::path::PathBuf;

use pyrorust_errors::RpcErrorKind;
use pyrorust_tl::{enums, functions, types};

use crate::client::{random_id, reply_to_message};
use crate::file_id::{FileId, FileLocation, FileType};
use crate::methods::files::{Progress, UploadSource, UPLOAD_PART};
use crate::mime::guess_mime_type;
use crate::parser::ParseMode;
use crate::types::{Message, MessageEntity, ReplyMarkup};
use crate::{Client, ClientError, PeerRef, SendOptions};

/// The `ttl_seconds` of view-once media (pyrofork `(1 << 31) - 1`).
pub const VIEW_ONCE_TTL: i32 = i32::MAX;

/// A media to send (pyrofork accepts a path, a URL, a file id or a file object).
#[derive(Debug, Clone)]
pub enum InputFile {
    /// A file on disk, uploaded.
    Path(PathBuf),
    /// Bytes, uploaded with this file name.
    Bytes {
        /// The content.
        data: Vec<u8>,
        /// File name.
        name: String,
    },
    /// A URL Telegram downloads.
    Url(String),
    /// A file already on Telegram (a `file_id`).
    FileId(String),
}

impl InputFile {
    fn upload(&self) -> Option<UploadSource> {
        match self {
            InputFile::Path(p) => Some(UploadSource::Path(p.clone())),
            InputFile::Bytes { data, name } => Some(UploadSource::Bytes {
                data: data.clone(),
                name: name.clone(),
            }),
            _ => None,
        }
    }

    fn file_name(&self) -> Option<String> {
        match self {
            InputFile::Path(p) => p.file_name().map(|n| n.to_string_lossy().into_owned()),
            InputFile::Bytes { name, .. } => Some(name.clone()),
            _ => None,
        }
    }
}

/// Options of the send_* media methods.
#[derive(Clone, Default)]
pub struct SendMediaOptions {
    /// Caption.
    pub caption: Option<String>,
    /// Parse mode of the caption (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    /// Send silently.
    pub disable_notification: bool,
    /// Reply to this message.
    pub reply_to_message_id: Option<i32>,
    /// Schedule for this unix time.
    pub schedule_date: Option<i32>,
    /// Protect from forwarding and saving.
    pub protect_content: bool,
    /// Pay for sending above the free broadcast limit (bots).
    pub allow_paid_broadcast: bool,
    /// A message effect (private chats).
    pub message_effect_id: Option<i64>,
    /// Show the caption above the media.
    pub invert_media: bool,
    /// A keyboard.
    pub reply_markup: Option<ReplyMarkup>,
    /// Hide the media under a spoiler (photos, videos, animations).
    pub has_spoiler: bool,
    /// Self-destruct timer (photos, videos, video notes).
    pub ttl_seconds: Option<i32>,
    /// Viewable once (photos, videos): `ttl_seconds` becomes [`VIEW_ONCE_TTL`].
    pub view_once: bool,
    /// Where a video starts playing, in seconds (videos).
    pub start_timestamp: Option<i32>,
    /// File name of uploads (the path's or the bytes' name by default).
    pub file_name: Option<String>,
    /// MIME type of uploads (guessed from the file name by default).
    pub mime_type: Option<String>,
    /// A thumbnail uploaded with documents, videos, audios, animations and
    /// video notes (a path or bytes; a URL or file id is ignored).
    pub thumb: Option<InputFile>,
    /// Upload progress.
    pub progress: Option<Progress>,
}

impl std::fmt::Debug for SendMediaOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SendMediaOptions")
            .field("caption", &self.caption)
            .field("file_name", &self.file_name)
            .finish_non_exhaustive()
    }
}

/// What is sent and its attributes.
#[derive(Debug, Clone, PartialEq)]
pub enum MediaKind {
    /// A photo.
    Photo,
    /// A general file; `force_document` sends videos and images as files too.
    Document {
        /// Send as a file even if Telegram could show it as media.
        force_document: bool,
    },
    /// A video.
    Video {
        /// Duration in seconds.
        duration: f64,
        /// Width.
        width: i32,
        /// Height.
        height: i32,
        /// Can be streamed.
        supports_streaming: bool,
    },
    /// A music file.
    Audio {
        /// Duration in seconds.
        duration: i32,
        /// Performer.
        performer: Option<String>,
        /// Title.
        title: Option<String>,
    },
    /// A voice note.
    Voice {
        /// Duration in seconds.
        duration: i32,
    },
    /// An animation.
    Animation {
        /// Duration in seconds.
        duration: f64,
        /// Width.
        width: i32,
        /// Height.
        height: i32,
    },
    /// A round video note.
    VideoNote {
        /// Duration in seconds.
        duration: f64,
        /// Diameter.
        length: i32,
    },
    /// A sticker.
    Sticker {
        /// The emoji of an uploaded sticker.
        emoji: String,
    },
}

impl MediaKind {
    /// The file type a file id must have for this kind (pyrofork checks it).
    pub fn file_type(&self) -> FileType {
        match self {
            MediaKind::Photo => FileType::Photo,
            MediaKind::Document { .. } => FileType::Document,
            MediaKind::Video { .. } => FileType::Video,
            MediaKind::Audio { .. } => FileType::Audio,
            MediaKind::Voice { .. } => FileType::Voice,
            MediaKind::Animation { .. } => FileType::Animation,
            MediaKind::VideoNote { .. } => FileType::VideoNote,
            MediaKind::Sticker { .. } => FileType::Sticker,
        }
    }

    fn default_mime(&self) -> &'static str {
        match self {
            MediaKind::Photo => "image/jpeg",
            MediaKind::Document { .. } => "application/zip",
            MediaKind::Video { .. } | MediaKind::Animation { .. } | MediaKind::VideoNote { .. } => {
                "video/mp4"
            }
            MediaKind::Audio { .. } | MediaKind::Voice { .. } => "audio/mpeg",
            MediaKind::Sticker { .. } => "image/webp",
        }
    }

    fn has_thumb(&self) -> bool {
        matches!(
            self,
            MediaKind::Document { .. }
                | MediaKind::Video { .. }
                | MediaKind::Audio { .. }
                | MediaKind::Animation { .. }
                | MediaKind::VideoNote { .. }
        )
    }

    /// The ttl sent: view-once photos and videos, else the given one.
    fn ttl(&self, options: &SendMediaOptions) -> Option<i32> {
        match self {
            MediaKind::Photo | MediaKind::Video { .. } if options.view_once => Some(VIEW_ONCE_TTL),
            MediaKind::Photo | MediaKind::Video { .. } | MediaKind::VideoNote { .. } => {
                options.ttl_seconds
            }
            _ => None,
        }
    }

    fn spoiler(&self, options: &SendMediaOptions) -> bool {
        options.has_spoiler
            && matches!(
                self,
                MediaKind::Photo | MediaKind::Video { .. } | MediaKind::Animation { .. }
            )
    }

    fn video_timestamp(&self, options: &SendMediaOptions) -> Option<i32> {
        match self {
            MediaKind::Video { .. } => options.start_timestamp,
            _ => None,
        }
    }
}

/// pyrofork `utils.get_input_media_from_file_id`: the media of a file id,
/// which must be of `expected` type when given. Thumbnails and chat photos
/// can only be downloaded.
pub fn input_media_from_file_id(
    file_id: &str,
    expected: Option<FileType>,
    has_spoiler: bool,
    ttl_seconds: Option<i32>,
) -> Result<enums::InputMedia, ClientError> {
    let decoded =
        FileId::decode(file_id).map_err(|_| ClientError::InvalidArgument("invalid file id"))?;
    if expected.is_some_and(|e| e != decoded.file_type) {
        return Err(ClientError::InvalidArgument(
            "the file id is of another kind of media",
        ));
    }
    if matches!(decoded.file_type, FileType::Thumbnail | FileType::ChatPhoto) {
        return Err(ClientError::InvalidArgument(
            "this file id can only be used for download",
        ));
    }
    let (id, access_hash) = match decoded.location {
        FileLocation::Document {
            media_id,
            access_hash,
        }
        | FileLocation::Photo {
            media_id,
            access_hash,
            ..
        } => (media_id, access_hash),
        FileLocation::Web { .. } => {
            return Err(ClientError::InvalidArgument("web file ids can't be sent"))
        }
    };
    let photo = matches!(
        decoded.file_type,
        FileType::Photo | FileType::Wallpaper | FileType::EncryptedThumbnail
    );
    Ok(if photo {
        types::InputMediaPhoto {
            spoiler: has_spoiler,
            live_photo: false,
            id: types::InputPhoto {
                id,
                access_hash,
                file_reference: decoded.file_reference,
            }
            .into(),
            ttl_seconds,
            video: None,
        }
        .into()
    } else {
        types::InputMediaDocument {
            spoiler: has_spoiler,
            id: types::InputDocument {
                id,
                access_hash,
                file_reference: decoded.file_reference,
            }
            .into(),
            video_cover: None,
            video_timestamp: None,
            ttl_seconds,
            query: None,
        }
        .into()
    })
}

/// The document attributes pyrofork sends for an uploaded file of this kind.
fn attributes(kind: &MediaKind, file_name: &str) -> Vec<enums::DocumentAttribute> {
    let name: enums::DocumentAttribute = types::DocumentAttributeFilename {
        file_name: file_name.to_string(),
    }
    .into();
    let video = |duration: f64, w: i32, h: i32, round: bool, streaming: bool| {
        enums::DocumentAttribute::from(types::DocumentAttributeVideo {
            round_message: round,
            supports_streaming: streaming,
            nosound: false,
            duration,
            w,
            h,
            preload_prefix_size: None,
            video_start_ts: None,
            video_codec: None,
        })
    };
    match kind {
        MediaKind::Photo | MediaKind::Document { .. } => vec![name],
        MediaKind::Sticker { emoji } => vec![
            name,
            types::DocumentAttributeSticker {
                mask: false,
                alt: emoji.clone(),
                stickerset: enums::InputStickerSet::InputStickerSetEmpty,
                mask_coords: None,
            }
            .into(),
        ],
        MediaKind::Video {
            duration,
            width,
            height,
            supports_streaming,
        } => vec![
            video(*duration, *width, *height, false, *supports_streaming),
            name,
        ],
        MediaKind::Animation {
            duration,
            width,
            height,
        } => vec![
            video(*duration, *width, *height, false, true),
            name,
            enums::DocumentAttribute::DocumentAttributeAnimated,
        ],
        MediaKind::VideoNote { duration, length } => {
            vec![video(*duration, *length, *length, true, false)]
        }
        MediaKind::Audio {
            duration,
            performer,
            title,
        } => vec![
            types::DocumentAttributeAudio {
                voice: false,
                duration: *duration,
                title: title.clone(),
                performer: performer.clone(),
                waveform: None,
            }
            .into(),
            name,
        ],
        MediaKind::Voice { duration } => vec![types::DocumentAttributeAudio {
            voice: true,
            duration: *duration,
            title: None,
            performer: None,
            waveform: None,
        }
        .into()],
    }
}

impl Client {
    /// Sends a photo (pyrofork `send_photo`).
    pub async fn send_photo(
        &self,
        chat: impl Into<PeerRef>,
        photo: InputFile,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        self.send_media(chat, photo, MediaKind::Photo, options)
            .await
    }

    /// Sends a general file (pyrofork `send_document`).
    pub async fn send_document(
        &self,
        chat: impl Into<PeerRef>,
        document: InputFile,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let kind = MediaKind::Document {
            force_document: false,
        };
        self.send_media(chat, document, kind, options).await
    }

    /// Sends a sticker (pyrofork `send_sticker`) without an emoji; use
    /// [`Client::send_media`] with [`MediaKind::Sticker`] for one.
    pub async fn send_sticker(
        &self,
        chat: impl Into<PeerRef>,
        sticker: InputFile,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let kind = MediaKind::Sticker {
            emoji: String::new(),
        };
        self.send_media(chat, sticker, kind, options).await
    }

    /// Sends a file already on Telegram, of any kind (pyrofork
    /// `send_cached_media`).
    pub async fn send_cached_media(
        &self,
        chat: impl Into<PeerRef>,
        file_id: &str,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let media = input_media_from_file_id(file_id, None, options.has_spoiler, None)?;
        self.send_media_request(peer, media, None, &options).await
    }

    /// Sends a media of the given kind (what send_photo, send_video,
    /// send_audio, send_voice, send_animation, send_video_note, send_sticker
    /// and send_document do). Uploads go through [`Client::save_file`]; a
    /// FILE_PART_X_MISSING answer uploads that part again, as pyrofork.
    pub async fn send_media(
        &self,
        chat: impl Into<PeerRef>,
        file: InputFile,
        kind: MediaKind,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let spoiler = kind.spoiler(&options);
        let ttl_seconds = kind.ttl(&options);
        let (media, uploaded) = match (&file, file.upload()) {
            (InputFile::FileId(id), _) => (
                input_media_from_file_id(id, Some(kind.file_type()), spoiler, ttl_seconds)?,
                None,
            ),
            (InputFile::Url(url), _) => (
                if kind == MediaKind::Photo {
                    types::InputMediaPhotoExternal {
                        spoiler,
                        url: url.clone(),
                        ttl_seconds,
                    }
                    .into()
                } else {
                    types::InputMediaDocumentExternal {
                        spoiler,
                        url: url.clone(),
                        ttl_seconds,
                        video_cover: None,
                        video_timestamp: kind.video_timestamp(&options),
                    }
                    .into()
                },
                None,
            ),
            (_, Some(source)) => {
                let saved = self
                    .save_file(source.clone(), options.progress.clone())
                    .await?;
                let media = self
                    .uploaded_media(&file, &kind, saved.clone(), &options)
                    .await?;
                (media, Some((source, saved)))
            }
            _ => return Err(ClientError::InvalidArgument("nothing to send")),
        };
        self.send_media_request(peer, media, uploaded, &options)
            .await
    }

    /// The media of an uploaded file.
    async fn uploaded_media(
        &self,
        file: &InputFile,
        kind: &MediaKind,
        saved: enums::InputFile,
        options: &SendMediaOptions,
    ) -> Result<enums::InputMedia, ClientError> {
        if *kind == MediaKind::Photo {
            return Ok(types::InputMediaUploadedPhoto {
                spoiler: kind.spoiler(options),
                live_photo: false,
                file: saved,
                stickers: None,
                ttl_seconds: kind.ttl(options),
                video: None,
            }
            .into());
        }
        let name = options
            .file_name
            .clone()
            .or_else(|| file.file_name())
            .unwrap_or_else(|| "file".into());
        // pyrofork guesses from the path of a file on disk, from the custom
        // name or the object's name otherwise.
        let guess_from = match file {
            InputFile::Path(_) => file.file_name().unwrap_or_default(),
            _ => name.clone(),
        };
        let thumb = match options.thumb.as_ref().and_then(InputFile::upload) {
            Some(t) if kind.has_thumb() => Some(self.save_file(t, None).await?),
            _ => None,
        };
        Ok(types::InputMediaUploadedDocument {
            nosound_video: false,
            force_file: matches!(
                kind,
                MediaKind::Document {
                    force_document: true
                }
            ),
            spoiler: kind.spoiler(options),
            file: saved,
            thumb,
            mime_type: options
                .mime_type
                .clone()
                .or_else(|| guess_mime_type(&guess_from).map(String::from))
                .unwrap_or_else(|| kind.default_mime().into()),
            attributes: attributes(kind, &name),
            stickers: None,
            video_cover: None,
            video_timestamp: kind.video_timestamp(options),
            ttl_seconds: kind.ttl(options),
        }
        .into())
    }

    /// messages.sendMedia, uploading missing parts again (at most once per
    /// part, so a server repeating FILE_PART_X_MISSING can't loop forever).
    async fn send_media_request(
        &self,
        peer: enums::InputPeer,
        media: enums::InputMedia,
        uploaded: Option<(UploadSource, enums::InputFile)>,
        options: &SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let text_options = SendOptions {
            parse_mode: options.parse_mode,
            entities: options.caption_entities.clone(),
            ..SendOptions::default()
        };
        let (message, entities) =
            self.parse_text(options.caption.as_deref().unwrap_or(""), &text_options)?;
        let request = functions::messages::SendMedia {
            silent: options.disable_notification,
            background: false,
            clear_draft: false,
            noforwards: options.protect_content,
            update_stickersets_order: false,
            invert_media: options.invert_media,
            allow_paid_floodskip: options.allow_paid_broadcast,
            peer,
            reply_to: options.reply_to_message_id.map(reply_to_message),
            media,
            message,
            random_id: random_id(),
            reply_markup: self
                .reply_markup_to_raw(options.reply_markup.as_ref())
                .await?,
            entities,
            schedule_date: options.schedule_date,
            schedule_repeat_period: None,
            send_as: None,
            quick_reply_shortcut: None,
            effect: options.message_effect_id,
            allow_paid_stars: None,
            suggested_post: None,
        };
        let mut reuploaded = std::collections::HashSet::new();
        loop {
            let error = match self.invoke(&request).await {
                Ok(updates) => {
                    return self
                        .message_from_updates(&updates, false)?
                        .ok_or(ClientError::UnexpectedAnswer("no message in the answer"))
                }
                Err(e) => e,
            };
            let missing = error
                .rpc()
                .filter(|r| r.is(RpcErrorKind::FilePartMissing))
                .and_then(|r| r.value);
            match (missing, &uploaded) {
                (Some(part), Some((source, saved))) if reuploaded.insert(part) => {
                    self.upload_part_again(source, saved, part).await?
                }
                _ => return Err(error),
            }
        }
    }

    /// pyrofork `save_file(..., file_id=..., file_part=...)`: one part again.
    async fn upload_part_again(
        &self,
        source: &UploadSource,
        saved: &enums::InputFile,
        part: u64,
    ) -> Result<(), ClientError> {
        let (file_id, parts, big) = match saved {
            enums::InputFile::InputFile(f) => (f.id, f.parts, false),
            enums::InputFile::InputFileBig(f) => (f.id, f.parts, true),
            enums::InputFile::InputFileStoryDocument(_) => {
                return Err(ClientError::UnexpectedAnswer(
                    "a story document has no parts",
                ))
            }
        };
        let part_no = i32::try_from(part)
            .ok()
            .filter(|p| *p < parts)
            .ok_or(ClientError::UnexpectedAnswer("a missing part out of range"))?;
        let start = UPLOAD_PART as u64 * part;
        let bytes = match source {
            UploadSource::Bytes { data, .. } => {
                let s = usize::try_from(start).unwrap_or(usize::MAX).min(data.len());
                data[s..(s + UPLOAD_PART).min(data.len())].to_vec()
            }
            UploadSource::Path(path) => {
                use tokio::io::{AsyncReadExt, AsyncSeekExt};
                let mut f = tokio::fs::File::open(path)
                    .await
                    .map_err(|e| ClientError::Io(e.to_string()))?;
                f.seek(std::io::SeekFrom::Start(start))
                    .await
                    .map_err(|e| ClientError::Io(e.to_string()))?;
                let mut buf = Vec::with_capacity(UPLOAD_PART);
                f.take(UPLOAD_PART as u64)
                    .read_to_end(&mut buf)
                    .await
                    .map_err(|e| ClientError::Io(e.to_string()))?;
                buf
            }
        };
        let home = self.with_storage(|s| s.dc_id())??;
        let session = self.media_session(home).await?;
        if big {
            session
                .invoke(&functions::upload::SaveBigFilePart {
                    file_id,
                    file_part: part_no,
                    file_total_parts: parts,
                    bytes,
                })
                .await?;
        } else {
            session
                .invoke(&functions::upload::SaveFilePart {
                    file_id,
                    file_part: part_no,
                    bytes,
                })
                .await?;
        }
        Ok(())
    }
}
