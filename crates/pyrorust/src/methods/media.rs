//! Sending media (port of pyrogram/methods/messages send_photo, send_document,
//! send_video, send_audio, send_voice, send_animation, send_video_note,
//! send_sticker and send_cached_media): from a file to upload, a URL, or a
//! file id.

use std::path::PathBuf;

use pyrorust_errors::RpcErrorKind;
use pyrorust_tl::{enums, functions, types};

use crate::client::random_id;
use crate::file_id::{FileId, FileLocation, FileType};
use crate::methods::files::{Progress, UploadSource, UPLOAD_PART};
use crate::mime::guess_mime_type;
use crate::parser::ParseMode;
use crate::reply::ReplyParams;
use crate::types::{Message, MessageEntity, ReplyMarkup};
use crate::{Client, ClientError, PeerRef, SendOptions};

/// The `ttl_seconds` of view-once media (pyrofork `(1 << 31) - 1`).
pub const VIEW_ONCE_TTL: i32 = i32::MAX;

/// A media to send (pyrofork accepts a path, a URL, a file id or a file object).
#[derive(Debug, Clone, PartialEq)]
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
    pub(crate) fn upload(&self) -> Option<UploadSource> {
        match self {
            InputFile::Path(p) => Some(UploadSource::Path(p.clone())),
            InputFile::Bytes { data, name } => Some(UploadSource::Bytes {
                data: data.clone(),
                name: name.clone(),
            }),
            _ => None,
        }
    }

    pub(crate) fn file_name(&self) -> Option<String> {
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
    /// Reply in this forum topic / thread (pyrofork `message_thread_id`);
    /// alone, it replies to the thread's first message.
    pub message_thread_id: Option<i32>,
    /// Reply to this story of the chat.
    pub reply_to_story_id: Option<i32>,
    /// The chat of the replied message, when it is another chat.
    pub reply_to_chat_id: Option<PeerRef>,
    /// Reply in the direct messages of a channel, to this user (channel
    /// administrators).
    pub reply_to_monoforum_id: Option<PeerRef>,
    /// Quote this part of the replied message.
    pub quote_text: Option<String>,
    /// Entities of the quote instead of parsing.
    pub quote_entities: Option<Vec<MessageEntity>>,
    /// Parse mode of the quote (`parse_mode` when `None`).
    pub quote_parse_mode: Option<ParseMode>,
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
    /// Where a video starts playing, in seconds (videos sent from a file or
    /// a URL, as pyrofork).
    pub start_timestamp: Option<i32>,
    /// A cover of a video sent from a file or a URL (a path, bytes, a URL or
    /// a photo file id), uploaded first as pyrofork does.
    pub cover: Option<InputFile>,
    /// File name of uploads (the path's or the bytes' name by default).
    pub file_name: Option<String>,
    /// MIME type of uploads (guessed from the file name by default).
    pub mime_type: Option<String>,
    /// A thumbnail uploaded with documents, videos, audios, animations and
    /// video notes (a path or bytes; a URL or file id is ignored).
    pub thumb: Option<InputFile>,
    /// Upload progress.
    pub progress: Option<Progress>,
    /// A short video sent with a photo, which makes it a live photo
    /// (photos and cached photos; a path, bytes, a URL or a video file id).
    pub live_video: Option<InputFile>,
    /// Send on behalf of the business account of this connection (bots;
    /// [`Client::invoke_with_business_connection`]): uploads are made files
    /// first, as pyrofork's `utils.get_business_media`.
    pub business_connection_id: Option<String>,
}

impl std::fmt::Debug for SendMediaOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SendMediaOptions")
            .field("caption", &self.caption)
            .field("file_name", &self.file_name)
            .finish_non_exhaustive()
    }
}

/// Attributes of a general file (pyrofork `send_document`'s own parameters).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DocumentAttributes {
    /// Send as a file even if Telegram could show it as media.
    pub force_document: bool,
}

/// Attributes of a video (pyrofork `send_video`'s own parameters).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoAttributes {
    /// Duration in seconds.
    pub duration: f64,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
    /// Can be streamed (pyrofork's default: yes).
    pub supports_streaming: bool,
}

impl Default for VideoAttributes {
    fn default() -> Self {
        VideoAttributes {
            duration: 0.0,
            width: 0,
            height: 0,
            supports_streaming: true,
        }
    }
}

/// Attributes of a music file (pyrofork `send_audio`'s own parameters).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioAttributes {
    /// Duration in seconds.
    pub duration: i32,
    /// Performer.
    pub performer: Option<String>,
    /// Title.
    pub title: Option<String>,
}

/// Attributes of a voice note (pyrofork `send_voice`'s own parameters).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VoiceAttributes {
    /// Duration in seconds.
    pub duration: i32,
}

/// Attributes of an animation (pyrofork `send_animation`'s own parameters).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnimationAttributes {
    /// Duration in seconds.
    pub duration: f64,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
}

/// Attributes of a round video note (pyrofork `send_video_note`'s own
/// parameters).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoNoteAttributes {
    /// Duration in seconds.
    pub duration: f64,
    /// Diameter (pyrofork's default: 1).
    pub length: i32,
}

impl Default for VideoNoteAttributes {
    fn default() -> Self {
        VideoNoteAttributes {
            duration: 0.0,
            length: 1,
        }
    }
}

/// Attributes of a sticker (pyrofork `send_sticker`'s own parameters).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StickerAttributes {
    /// The emoji of an uploaded sticker.
    pub emoji: String,
}

/// What is sent, with its attributes.
#[derive(Debug, Clone, PartialEq)]
pub enum MediaKind {
    /// A photo.
    Photo,
    /// A general file.
    Document(DocumentAttributes),
    /// A video.
    Video(VideoAttributes),
    /// A music file.
    Audio(AudioAttributes),
    /// A voice note.
    Voice(VoiceAttributes),
    /// An animation.
    Animation(AnimationAttributes),
    /// A round video note.
    VideoNote(VideoNoteAttributes),
    /// A sticker.
    Sticker(StickerAttributes),
}

impl MediaKind {
    /// The file type a file id must have for this kind (pyrofork checks it).
    pub fn file_type(&self) -> FileType {
        match self {
            MediaKind::Photo => FileType::Photo,
            MediaKind::Document(_) => FileType::Document,
            MediaKind::Video(_) => FileType::Video,
            MediaKind::Audio(_) => FileType::Audio,
            MediaKind::Voice(_) => FileType::Voice,
            MediaKind::Animation(_) => FileType::Animation,
            MediaKind::VideoNote(_) => FileType::VideoNote,
            MediaKind::Sticker(_) => FileType::Sticker,
        }
    }

    fn default_mime(&self) -> &'static str {
        match self {
            MediaKind::Photo => "image/jpeg",
            MediaKind::Document(_) => "application/zip",
            MediaKind::Video(_) | MediaKind::Animation(_) | MediaKind::VideoNote(_) => "video/mp4",
            MediaKind::Audio(_) | MediaKind::Voice(_) => "audio/mpeg",
            MediaKind::Sticker(_) => "image/webp",
        }
    }

    fn has_thumb(&self) -> bool {
        matches!(
            self,
            MediaKind::Document(_)
                | MediaKind::Video(_)
                | MediaKind::Audio(_)
                | MediaKind::Animation(_)
                | MediaKind::VideoNote(_)
        )
    }

    /// The ttl sent: view-once photos and videos, else the given one.
    fn ttl(&self, options: &SendMediaOptions) -> Option<i32> {
        match self {
            MediaKind::Photo | MediaKind::Video(_) if options.view_once => Some(VIEW_ONCE_TTL),
            MediaKind::Photo | MediaKind::Video(_) | MediaKind::VideoNote(_) => options.ttl_seconds,
            _ => None,
        }
    }

    fn spoiler(&self, options: &SendMediaOptions) -> bool {
        options.has_spoiler
            && matches!(
                self,
                MediaKind::Photo | MediaKind::Video(_) | MediaKind::Animation(_)
            )
    }

    fn video_timestamp(&self, options: &SendMediaOptions) -> Option<i32> {
        match self {
            MediaKind::Video(_) => options.start_timestamp,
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
        MediaKind::Photo | MediaKind::Document(_) => vec![name],
        MediaKind::Sticker(s) => vec![
            name,
            types::DocumentAttributeSticker {
                mask: false,
                alt: s.emoji.clone(),
                stickerset: enums::InputStickerSet::InputStickerSetEmpty,
                mask_coords: None,
            }
            .into(),
        ],
        MediaKind::Video(v) => vec![
            video(v.duration, v.width, v.height, false, v.supports_streaming),
            name,
        ],
        MediaKind::Animation(a) => vec![
            video(a.duration, a.width, a.height, false, true),
            name,
            enums::DocumentAttribute::DocumentAttributeAnimated,
        ],
        MediaKind::VideoNote(v) => vec![video(v.duration, v.length, v.length, true, false)],
        MediaKind::Audio(a) => vec![
            types::DocumentAttributeAudio {
                voice: false,
                duration: a.duration,
                title: a.title.clone(),
                performer: a.performer.clone(),
                waveform: None,
            }
            .into(),
            name,
        ],
        MediaKind::Voice(v) => vec![types::DocumentAttributeAudio {
            voice: true,
            duration: v.duration,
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
        attributes: DocumentAttributes,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let kind = MediaKind::Document(attributes);
        self.send_media(chat, document, kind, options).await
    }

    /// Sends a video (pyrofork `send_video`).
    pub async fn send_video(
        &self,
        chat: impl Into<PeerRef>,
        video: InputFile,
        attributes: VideoAttributes,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        self.send_media(chat, video, MediaKind::Video(attributes), options)
            .await
    }

    /// Sends a music file (pyrofork `send_audio`).
    pub async fn send_audio(
        &self,
        chat: impl Into<PeerRef>,
        audio: InputFile,
        attributes: AudioAttributes,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        self.send_media(chat, audio, MediaKind::Audio(attributes), options)
            .await
    }

    /// Sends a voice note (pyrofork `send_voice`).
    pub async fn send_voice(
        &self,
        chat: impl Into<PeerRef>,
        voice: InputFile,
        attributes: VoiceAttributes,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        self.send_media(chat, voice, MediaKind::Voice(attributes), options)
            .await
    }

    /// Sends an animation (pyrofork `send_animation`).
    pub async fn send_animation(
        &self,
        chat: impl Into<PeerRef>,
        animation: InputFile,
        attributes: AnimationAttributes,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let kind = MediaKind::Animation(attributes);
        self.send_media(chat, animation, kind, options).await
    }

    /// Sends a round video note (pyrofork `send_video_note`).
    pub async fn send_video_note(
        &self,
        chat: impl Into<PeerRef>,
        video_note: InputFile,
        attributes: VideoNoteAttributes,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let kind = MediaKind::VideoNote(attributes);
        self.send_media(chat, video_note, kind, options).await
    }

    /// Sends a sticker (pyrofork `send_sticker`).
    pub async fn send_sticker(
        &self,
        chat: impl Into<PeerRef>,
        sticker: InputFile,
        attributes: StickerAttributes,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let kind = MediaKind::Sticker(attributes);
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
        let mut media = input_media_from_file_id(file_id, None, options.has_spoiler, None)?;
        if let Some(video) = &options.live_video {
            if !matches!(media, enums::InputMedia::InputMediaPhoto(_)) {
                return Err(ClientError::InvalidArgument(
                    "only photos can be sent with a live video",
                ));
            }
            let business = options.business_connection_id.as_deref();
            media = self
                .add_live_photo_video(&peer, media, video, business)
                .await?;
        }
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
        // pyrofork uploads the cover of a file id video too, then leaves it
        // out; it is not uploaded here (D55).
        let cover = match (&kind, &options.cover, &file) {
            (MediaKind::Video(_), Some(_), InputFile::FileId(_)) => None,
            (MediaKind::Video(_), Some(cover), _) => Some(self.video_cover(&peer, cover).await?),
            _ => None,
        };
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
                        video_cover: cover,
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
                    .uploaded_media(&file, &kind, saved.clone(), cover, &options)
                    .await?;
                (media, Some((source, saved)))
            }
            _ => return Err(ClientError::InvalidArgument("nothing to send")),
        };
        let media = match (&kind, &options.live_video) {
            (MediaKind::Photo, Some(video)) => {
                let business = options.business_connection_id.as_deref();
                self.add_live_photo_video(&peer, media, video, business)
                    .await?
            }
            _ => media,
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
        cover: Option<enums::InputPhoto>,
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
                MediaKind::Document(DocumentAttributes {
                    force_document: true
                })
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
            video_cover: cover,
            video_timestamp: kind.video_timestamp(options),
            ttl_seconds: kind.ttl(options),
        }
        .into())
    }

    /// messages.sendMedia, uploading missing parts again (at most once per
    /// part, so a server repeating FILE_PART_X_MISSING can't loop forever).
    pub(crate) async fn send_media_request(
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
        let reply_to = self.reply_to(&peer, options.into()).await?;
        let business = options.business_connection_id.as_deref();
        let mut request = functions::messages::SendMedia {
            silent: options.disable_notification,
            background: false,
            clear_draft: false,
            noforwards: options.protect_content,
            update_stickersets_order: false,
            invert_media: options.invert_media,
            allow_paid_floodskip: options.allow_paid_broadcast,
            peer,
            reply_to,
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
        let media = request.media.clone();
        loop {
            let answer = match business {
                // pyrofork asks for the file again at each try.
                Some(id) => match self.business_media(&request.peer, media.clone(), id).await {
                    Ok(media) => {
                        request.media = media;
                        self.invoke_through(business, &request, None).await
                    }
                    Err(e) => Err(e),
                },
                None => self.invoke(&request).await,
            };
            let error = match answer {
                Ok(updates) => {
                    let mut message = self
                        .message_from_updates(&updates, false)
                        .await?
                        .ok_or(ClientError::UnexpectedAnswer("no message in the answer"))?;
                    message.business_connection_id = message
                        .business_connection_id
                        .or_else(|| business.map(str::to_string));
                    return Ok(message);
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

impl<'a> From<&'a SendMediaOptions> for ReplyParams<'a> {
    fn from(o: &'a SendMediaOptions) -> Self {
        ReplyParams {
            reply_to_message_id: o.reply_to_message_id,
            message_thread_id: o.message_thread_id,
            reply_to_story_id: o.reply_to_story_id,
            reply_to_chat_id: o.reply_to_chat_id.as_ref(),
            reply_to_monoforum_id: o.reply_to_monoforum_id.as_ref(),
            quote_text: o.quote_text.as_deref(),
            quote_entities: o.quote_entities.as_deref(),
            parse_mode: o.quote_parse_mode.or(o.parse_mode),
            ..ReplyParams::default()
        }
    }
}
