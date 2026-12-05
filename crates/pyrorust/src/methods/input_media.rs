//! Albums and media edits (port of pyrofork `send_media_group`,
//! `edit_message_media` and `edit_message_caption`, with
//! `utils.add_live_photo_video`).

use pyrorust_tl::{enums, functions, types};

use crate::client::random_id;
use crate::file_id::{FileId, FileType};
use crate::methods::files::{Progress, UploadSource};
use crate::methods::media::{input_media_from_file_id, InputFile};
use crate::methods::messages::RawMessages;
use crate::mime::guess_mime_type;
use crate::parser::ParseMode;
use crate::reply::ReplyParams;
use crate::types::{
    InlineKeyboardMarkup, InputMedia, InputMediaAudio, InputMediaPhoto, Message, MessageEntity,
    ReplyMarkup,
};
use crate::{Client, ClientError, PeerRef, SendOptions};

/// pyrofork sends albums with this flood-wait threshold.
const GROUP_SLEEP_THRESHOLD: i64 = 60;

/// Options of [`Client::send_media_group`].
#[derive(Clone, Default)]
pub struct SendMediaGroupOptions {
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
    /// Parse mode of the quote (pyrofork `send_media_group`'s `parse_mode`;
    /// each caption has its own).
    pub parse_mode: Option<ParseMode>,
    /// Schedule for this unix time.
    pub schedule_date: Option<i32>,
    /// Protect from forwarding and saving.
    pub protect_content: bool,
    /// Pay for sending above the free broadcast limit (bots).
    pub allow_paid_broadcast: bool,
    /// A message effect (private chats).
    pub message_effect_id: Option<i64>,
    /// Show the captions above the media.
    pub invert_media: bool,
    /// Progress of each upload (not of thumbnails), as pyrofork.
    pub progress: Option<Progress>,
    /// Send on behalf of the business account of this connection (bots).
    pub business_connection_id: Option<String>,
}

impl std::fmt::Debug for SendMediaGroupOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SendMediaGroupOptions")
            .field("disable_notification", &self.disable_notification)
            .field("reply_to_message_id", &self.reply_to_message_id)
            .field("schedule_date", &self.schedule_date)
            .finish_non_exhaustive()
    }
}

impl<'a> From<&'a SendMediaGroupOptions> for ReplyParams<'a> {
    fn from(o: &'a SendMediaGroupOptions) -> Self {
        ReplyParams {
            reply_to_message_id: o.reply_to_message_id,
            message_thread_id: o.message_thread_id,
            reply_to_story_id: o.reply_to_story_id,
            reply_to_chat_id: o.reply_to_chat_id.as_ref(),
            reply_to_monoforum_id: o.reply_to_monoforum_id.as_ref(),
            quote_text: o.quote_text.as_deref(),
            quote_entities: o.quote_entities.as_deref(),
            parse_mode: o.parse_mode,
            ..ReplyParams::default()
        }
    }
}

/// Options of [`Client::edit_message_media`].
#[derive(Debug, Clone, Default)]
pub struct EditMessageMediaOptions {
    /// The new inline keyboard.
    pub reply_markup: Option<InlineKeyboardMarkup>,
    /// File name of an upload; the media's `file_name`, then the path's or
    /// the bytes' name by default.
    pub file_name: Option<String>,
    /// Show the caption above the media.
    pub invert_media: bool,
    /// Edit on behalf of the business account of this connection (bots).
    pub business_connection_id: Option<String>,
}

/// Where the media goes: albums upload everything first, edits send URLs as
/// they are. Inline edits (pyrofork `edit_inline_media`) upload for the
/// account itself, send animations without sound, documents as files, and
/// don't guess the MIME type of bytes.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Target {
    Album,
    Edit,
    Inline,
}

/// What an uploaded document is sent as.
enum DocumentKind<'a> {
    Video {
        duration: f64,
        width: i32,
        height: i32,
        supports_streaming: bool,
        animation: bool,
    },
    Audio(&'a InputMediaAudio),
    Document,
}

fn video_attribute(
    duration: f64,
    w: i32,
    h: i32,
    supports_streaming: bool,
) -> enums::DocumentAttribute {
    types::DocumentAttributeVideo {
        round_message: false,
        supports_streaming,
        nosound: false,
        duration,
        w,
        h,
        preload_prefix_size: None,
        video_start_ts: None,
        video_codec: None,
    }
    .into()
}

fn input_photo(media: enums::MessageMedia) -> Result<types::InputPhoto, ClientError> {
    match media {
        enums::MessageMedia::MessageMediaPhoto(m) => match m.photo {
            Some(enums::Photo::Photo(p)) => Ok(types::InputPhoto {
                id: p.id,
                access_hash: p.access_hash,
                file_reference: p.file_reference.clone(),
            }),
            _ => Err(ClientError::UnexpectedAnswer(
                "no photo in the uploaded media",
            )),
        },
        _ => Err(ClientError::UnexpectedAnswer(
            "the uploaded media is not a photo",
        )),
    }
}

fn input_document(media: enums::MessageMedia) -> Result<types::InputDocument, ClientError> {
    match media {
        enums::MessageMedia::MessageMediaDocument(m) => match m.document {
            Some(enums::Document::Document(d)) => Ok(types::InputDocument {
                id: d.id,
                access_hash: d.access_hash,
                file_reference: d.file_reference.clone(),
            }),
            _ => Err(ClientError::UnexpectedAnswer(
                "no document in the uploaded media",
            )),
        },
        _ => Err(ClientError::UnexpectedAnswer(
            "the uploaded media is not a document",
        )),
    }
}

fn photo_media(id: types::InputPhoto, spoiler: bool) -> enums::InputMedia {
    types::InputMediaPhoto {
        spoiler,
        live_photo: false,
        id: id.into(),
        ttl_seconds: None,
        video: None,
    }
    .into()
}

fn document_media(id: types::InputDocument, spoiler: bool) -> enums::InputMedia {
    types::InputMediaDocument {
        spoiler,
        id: id.into(),
        video_cover: None,
        video_timestamp: None,
        ttl_seconds: None,
        query: None,
    }
    .into()
}

fn document_external(url: &str, spoiler: bool) -> enums::InputMedia {
    types::InputMediaDocumentExternal {
        spoiler,
        url: url.to_string(),
        ttl_seconds: None,
        video_cover: None,
        video_timestamp: None,
    }
    .into()
}

impl Client {
    /// Sends photos, videos, audios or documents as an album (pyrofork
    /// `send_media_group`); returns the sent messages. Each media is uploaded
    /// first with messages.uploadMedia, URLs too.
    pub async fn send_media_group(
        &self,
        chat: impl Into<PeerRef>,
        media: Vec<InputMedia>,
        options: SendMediaGroupOptions,
    ) -> Result<Vec<Message>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let business = options.business_connection_id.as_deref();
        let mut multi_media = Vec::with_capacity(media.len());
        for item in &media {
            let input = self
                .raw_input_media(
                    &peer,
                    item,
                    Target::Album,
                    None,
                    options.progress.clone(),
                    business,
                )
                .await?;
            let (caption, parse_mode, entities) = item.caption();
            let (message, entities) =
                self.parse_caption(caption.unwrap_or(""), parse_mode, entities)?;
            multi_media.push(
                types::InputSingleMedia {
                    media: input,
                    random_id: random_id(),
                    message,
                    entities,
                }
                .into(),
            );
        }
        let reply_to = self.reply_to(&peer, (&options).into()).await?;
        let request = functions::messages::SendMultiMedia {
            silent: options.disable_notification,
            background: false,
            clear_draft: false,
            noforwards: options.protect_content,
            update_stickersets_order: false,
            invert_media: options.invert_media,
            allow_paid_floodskip: options.allow_paid_broadcast,
            peer,
            reply_to,
            multi_media,
            schedule_date: options.schedule_date,
            send_as: None,
            quick_reply_shortcut: None,
            effect: options.message_effect_id,
            allow_paid_stars: None,
        };
        let mut messages = self.send_multi_media(&request, business).await?;
        for message in &mut messages {
            message.business_connection_id = message
                .business_connection_id
                .take()
                .or_else(|| business.map(str::to_string));
        }
        Ok(messages)
    }

    /// Sends an album and parses its new messages (pyrofork's
    /// `utils.parse_messages(..., replies=0)` of the answer).
    pub(crate) async fn send_multi_media(
        &self,
        request: &functions::messages::SendMultiMedia,
        business_connection_id: Option<&str>,
    ) -> Result<Vec<Message>, ClientError> {
        let answer = self
            .invoke_through(business_connection_id, request, Some(GROUP_SLEEP_THRESHOLD))
            .await?;
        self.parse_new_messages(answer).await
    }

    /// The new messages of an answer, parsed (pyrofork's
    /// `utils.parse_messages(..., replies=0)` of its new message updates).
    pub(crate) async fn parse_new_messages(
        &self,
        answer: enums::Updates,
    ) -> Result<Vec<Message>, ClientError> {
        let (updates, users, chats) = match answer {
            enums::Updates::Updates(u) => (u.updates, u.users, u.chats),
            enums::Updates::UpdatesCombined(u) => (u.updates, u.users, u.chats),
            _ => (Vec::new(), Vec::new(), Vec::new()),
        };
        let messages = updates
            .into_iter()
            .filter_map(|u| match u {
                enums::Update::UpdateNewMessage(u) => Some(u.message),
                enums::Update::UpdateNewChannelMessage(u) => Some(u.message),
                enums::Update::UpdateNewScheduledMessage(u) => Some(u.message),
                enums::Update::UpdateBotNewBusinessMessage(u) => Some(u.message),
                _ => None,
            })
            .collect();
        let raw = RawMessages {
            messages,
            topics: Vec::new(),
            users,
            chats,
        };
        self.parse_messages(raw, 0, 0).await
    }

    /// Replaces the media of a message, or the text of a text message with
    /// a media (pyrofork `edit_message_media`). A caption of `None` keeps the
    /// current one.
    pub async fn edit_message_media(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        media: impl Into<InputMedia>,
        options: EditMessageMediaOptions,
    ) -> Result<Message, ClientError> {
        let media = media.into();
        let peer = self.resolve_peer(chat).await?;
        let (caption, parse_mode, entities) = media.caption();
        let (message, entities) = match caption {
            Some(c) => {
                let (m, e) = self.parse_caption(c, parse_mode, entities)?;
                (Some(m), e)
            }
            None => (None, None),
        };
        let business = options.business_connection_id.as_deref();
        let input = self
            .raw_input_media(
                &peer,
                &media,
                Target::Edit,
                options.file_name,
                None,
                business,
            )
            .await?;
        let markup = options.reply_markup.map(ReplyMarkup::InlineKeyboard);
        let request = functions::messages::EditMessage {
            no_webpage: false,
            invert_media: options.invert_media,
            peer,
            id: message_id,
            message,
            media: Some(input),
            reply_markup: self.reply_markup_to_raw(markup.as_ref()).await?,
            entities,
            schedule_date: None,
            schedule_repeat_period: None,
            quick_reply_shortcut_id: None,
            rich_message: None,
        };
        let result = self.invoke_through(business, &request, None).await?;
        self.message_from_updates(&result, true)
            .await?
            .ok_or(ClientError::UnexpectedAnswer(
                "no edited message in the answer",
            ))
    }

    /// Edits the caption of a media message (pyrofork
    /// `edit_message_caption`, which is `edit_message_text` with the caption):
    /// `options.entities` are the caption's entities.
    pub async fn edit_message_caption(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        caption: &str,
        options: SendOptions,
    ) -> Result<Message, ClientError> {
        self.edit_message_text(chat, message_id, caption, options)
            .await
    }

    pub(crate) fn parse_caption(
        &self,
        caption: &str,
        parse_mode: Option<ParseMode>,
        entities: Option<&[MessageEntity]>,
    ) -> Result<(String, Option<Vec<enums::MessageEntity>>), ClientError> {
        let options = SendOptions {
            parse_mode,
            entities: entities.map(<[MessageEntity]>::to_vec),
            ..SendOptions::default()
        };
        self.parse_text(caption, &options)
    }

    async fn upload_media(
        &self,
        peer: &enums::InputPeer,
        media: enums::InputMedia,
        business_connection_id: Option<&str>,
    ) -> Result<enums::MessageMedia, ClientError> {
        self.invoke(&functions::messages::UploadMedia {
            business_connection_id: business_connection_id.map(str::to_string),
            peer: peer.clone(),
            media,
        })
        .await
    }

    /// The raw media of an album item or an edit, as pyrofork builds it.
    pub(crate) async fn raw_input_media(
        &self,
        peer: &enums::InputPeer,
        item: &InputMedia,
        target: Target,
        file_name: Option<String>,
        progress: Option<Progress>,
        // Only for the video of a live photo, as pyrofork.
        business_connection_id: Option<&str>,
    ) -> Result<enums::InputMedia, ClientError> {
        let (kind, thumb, spoiler, item_name, file_type) = match item {
            InputMedia::Photo(photo) => {
                if target == Target::Inline {
                    if let Some(source) = photo.media.upload() {
                        return self
                            .inline_uploaded_photo(peer, photo, source, progress)
                            .await;
                    }
                }
                let media = self.raw_photo(peer, photo, target, progress).await?;
                return match &photo.live_video {
                    Some(video) => {
                        self.add_live_photo_video(peer, media, video, business_connection_id)
                            .await
                    }
                    None => Ok(media),
                };
            }
            InputMedia::Video(v) => (
                DocumentKind::Video {
                    duration: v.duration,
                    width: v.width,
                    height: v.height,
                    supports_streaming: v.supports_streaming,
                    animation: false,
                },
                &v.thumb,
                v.has_spoiler,
                &v.file_name,
                FileType::Video,
            ),
            InputMedia::Animation(a) => (
                DocumentKind::Video {
                    duration: a.duration,
                    width: a.width,
                    height: a.height,
                    supports_streaming: true,
                    animation: true,
                },
                &a.thumb,
                a.has_spoiler,
                &None,
                FileType::Animation,
            ),
            // pyrofork sends no spoiler for audios and documents.
            InputMedia::Audio(a) => (
                DocumentKind::Audio(a),
                &a.thumb,
                false,
                &a.file_name,
                FileType::Audio,
            ),
            InputMedia::Document(d) => (
                DocumentKind::Document,
                &d.thumb,
                false,
                &d.file_name,
                FileType::Document,
            ),
        };
        let file = item.media();
        let source = match file {
            InputFile::FileId(id) => {
                // pyrofork's albums take video file ids for animations (and
                // refuse animation ones); both are taken here.
                let expected = match (target, file_type) {
                    (Target::Album, FileType::Animation) => FileId::decode(id)
                        .ok()
                        .map(|f| f.file_type)
                        .filter(|t| *t == FileType::Video)
                        .unwrap_or(FileType::Animation),
                    _ => file_type,
                };
                return input_media_from_file_id(id, Some(expected), spoiler, None);
            }
            InputFile::Url(url) if target != Target::Album => {
                return Ok(document_external(url, spoiler))
            }
            InputFile::Url(url) => {
                let uploaded = self
                    .upload_media(peer, document_external(url, spoiler), None)
                    .await?;
                return Ok(document_media(input_document(uploaded)?, spoiler));
            }
            InputFile::Path(_) | InputFile::Bytes { .. } => file.upload(),
        };
        let Some(source) = source else {
            return Err(ClientError::InvalidArgument("nothing to send"));
        };
        let thumb = match thumb.as_ref().and_then(InputFile::upload) {
            Some(t) => Some(self.save_file(t, None).await?),
            None => None,
        };
        let saved = self.save_file(source, progress).await?;
        let basename = file.file_name().unwrap_or_default();
        let name = match target {
            Target::Album => item_name.clone(),
            Target::Edit | Target::Inline => file_name.or_else(|| item_name.clone()),
        }
        .unwrap_or_else(|| basename.clone());
        let filename: enums::DocumentAttribute =
            types::DocumentAttributeFilename { file_name: name }.into();
        let force_file = target == Target::Inline && matches!(kind, DocumentKind::Document);
        let (default_mime, attributes, nosound_video) = match kind {
            DocumentKind::Video {
                duration,
                width,
                height,
                supports_streaming,
                animation,
            } => {
                // pyrofork's inline edits name the file after the animated
                // attribute, the other methods before it.
                let animated =
                    animation.then_some(enums::DocumentAttribute::DocumentAttributeAnimated);
                let mut attributes =
                    vec![video_attribute(duration, width, height, supports_streaming)];
                if target == Target::Inline {
                    attributes.extend(animated);
                    attributes.push(filename);
                } else {
                    attributes.push(filename);
                    attributes.extend(animated);
                }
                // Albums and inline edits send animations as videos without
                // sound.
                ("video/mp4", attributes, animation && target != Target::Edit)
            }
            DocumentKind::Audio(a) => (
                "audio/mpeg",
                vec![
                    types::DocumentAttributeAudio {
                        voice: false,
                        duration: a.duration,
                        title: Some(a.title.clone()),
                        performer: Some(a.performer.clone()),
                        waveform: None,
                    }
                    .into(),
                    filename,
                ],
                false,
            ),
            DocumentKind::Document => ("application/zip", vec![filename], false),
        };
        let mime = match file {
            InputFile::Bytes { .. } if target == Target::Inline => default_mime,
            _ => guess_mime_type(&basename).unwrap_or(default_mime),
        };
        let uploaded = types::InputMediaUploadedDocument {
            nosound_video,
            force_file,
            spoiler,
            file: saved,
            thumb,
            mime_type: mime.to_string(),
            attributes,
            stickers: None,
            video_cover: None,
            video_timestamp: None,
            ttl_seconds: None,
        };
        let answer = self.upload_media(peer, uploaded.into(), None).await?;
        Ok(document_media(input_document(answer)?, spoiler))
    }

    /// An uploaded photo of an inline edit (pyrofork `edit_inline_media`):
    /// its live video is attached before the photo goes through
    /// messages.uploadMedia, and kept in the media sent.
    async fn inline_uploaded_photo(
        &self,
        peer: &enums::InputPeer,
        photo: &InputMediaPhoto,
        source: UploadSource,
        progress: Option<Progress>,
    ) -> Result<enums::InputMedia, ClientError> {
        let spoiler = photo.has_spoiler;
        let mut media: enums::InputMedia = types::InputMediaUploadedPhoto {
            spoiler,
            live_photo: false,
            file: self.save_file(source, progress).await?,
            stickers: None,
            ttl_seconds: None,
            video: None,
        }
        .into();
        if let Some(video) = &photo.live_video {
            media = self.add_live_photo_video(peer, media, video, None).await?;
        }
        let (live_photo, video) = match &media {
            enums::InputMedia::InputMediaUploadedPhoto(u) => (u.live_photo, u.video.clone()),
            _ => (false, None),
        };
        let uploaded = self.upload_media(peer, media, None).await?;
        Ok(types::InputMediaPhoto {
            spoiler,
            live_photo,
            id: input_photo(uploaded)?.into(),
            ttl_seconds: None,
            video,
        }
        .into())
    }

    /// The raw media of a photo: uploads go through messages.uploadMedia;
    /// URLs too in albums.
    async fn raw_photo(
        &self,
        peer: &enums::InputPeer,
        photo: &InputMediaPhoto,
        target: Target,
        progress: Option<Progress>,
    ) -> Result<enums::InputMedia, ClientError> {
        let spoiler = photo.has_spoiler;
        let to_upload: enums::InputMedia = match &photo.media {
            InputFile::FileId(id) => {
                return input_media_from_file_id(id, Some(FileType::Photo), spoiler, None)
            }
            InputFile::Url(url) => {
                let external = types::InputMediaPhotoExternal {
                    spoiler,
                    url: url.clone(),
                    ttl_seconds: None,
                };
                if target != Target::Album {
                    return Ok(external.into());
                }
                external.into()
            }
            file => {
                let source = file
                    .upload()
                    .ok_or(ClientError::InvalidArgument("nothing to send"))?;
                types::InputMediaUploadedPhoto {
                    spoiler,
                    live_photo: false,
                    file: self.save_file(source, progress).await?,
                    stickers: None,
                    ttl_seconds: None,
                    video: None,
                }
                .into()
            }
        };
        let uploaded = self.upload_media(peer, to_upload, None).await?;
        Ok(photo_media(input_photo(uploaded)?, spoiler))
    }

    /// The cover of a video (pyrofork `send_video`'s `cover`): an upload or
    /// a URL goes through messages.uploadMedia, a photo file id is used as is.
    pub(crate) async fn video_cover(
        &self,
        peer: &enums::InputPeer,
        cover: &InputFile,
    ) -> Result<enums::InputPhoto, ClientError> {
        let media: enums::InputMedia = match cover {
            InputFile::FileId(id) => {
                return match input_media_from_file_id(id, Some(FileType::Photo), false, None)? {
                    enums::InputMedia::InputMediaPhoto(p) => Ok(p.id),
                    _ => Err(ClientError::InvalidArgument("not a photo file id")),
                }
            }
            InputFile::Url(url) => types::InputMediaPhotoExternal {
                spoiler: false,
                url: url.clone(),
                ttl_seconds: None,
            }
            .into(),
            file => {
                let source = file
                    .upload()
                    .ok_or(ClientError::InvalidArgument("no cover"))?;
                types::InputMediaUploadedPhoto {
                    spoiler: false,
                    live_photo: false,
                    file: self.save_file(source, None).await?,
                    stickers: None,
                    ttl_seconds: None,
                    video: None,
                }
                .into()
            }
        };
        Ok(input_photo(self.upload_media(peer, media, None).await?)?.into())
    }

    /// pyrofork `utils.add_live_photo_video`: makes a photo a live photo.
    /// The video is uploaded on its own first (a file id is used as is); a
    /// photo given by URL is uploaded too, since an external photo cannot
    /// carry the video.
    pub(crate) async fn add_live_photo_video(
        &self,
        peer: &enums::InputPeer,
        media: enums::InputMedia,
        video: &InputFile,
        business_connection_id: Option<&str>,
    ) -> Result<enums::InputMedia, ClientError> {
        let business = business_connection_id;
        let input_video: enums::InputDocument = match video {
            InputFile::FileId(id) => {
                match input_media_from_file_id(id, Some(FileType::Video), false, None)? {
                    enums::InputMedia::InputMediaDocument(d) => d.id,
                    _ => return Err(ClientError::InvalidArgument("not a video file id")),
                }
            }
            InputFile::Url(url) => {
                let uploaded = self
                    .upload_media(peer, document_external(url, false), business)
                    .await?;
                input_document(uploaded)?.into()
            }
            file => {
                let source = file
                    .upload()
                    .ok_or(ClientError::InvalidArgument("no live video"))?;
                // Like TDLib: an MPEG-4 video of unknown duration and size,
                // which must stay a video without sound.
                let uploaded = types::InputMediaUploadedDocument {
                    nosound_video: true,
                    force_file: false,
                    spoiler: false,
                    file: self.save_file(source, None).await?,
                    thumb: None,
                    mime_type: "video/mp4".into(),
                    attributes: vec![video_attribute(0.0, 0, 0, false)],
                    stickers: None,
                    video_cover: None,
                    video_timestamp: None,
                    ttl_seconds: None,
                };
                input_document(self.upload_media(peer, uploaded.into(), business).await?)?.into()
            }
        };
        let media = match media {
            enums::InputMedia::InputMediaPhotoExternal(e) => {
                let external = types::InputMediaPhotoExternal {
                    spoiler: false,
                    url: e.url.clone(),
                    ttl_seconds: None,
                };
                let uploaded = self.upload_media(peer, external.into(), business).await?;
                types::InputMediaPhoto {
                    spoiler: e.spoiler,
                    live_photo: false,
                    id: input_photo(uploaded)?.into(),
                    ttl_seconds: e.ttl_seconds,
                    video: None,
                }
                .into()
            }
            other => other,
        };
        match media {
            enums::InputMedia::InputMediaPhoto(mut p) => {
                p.live_photo = true;
                p.video = Some(input_video);
                Ok(enums::InputMedia::InputMediaPhoto(p))
            }
            enums::InputMedia::InputMediaUploadedPhoto(mut p) => {
                p.live_photo = true;
                p.video = Some(input_video);
                Ok(enums::InputMedia::InputMediaUploadedPhoto(p))
            }
            _ => Err(ClientError::InvalidArgument(
                "only photos can be live photos",
            )),
        }
    }
}

impl Client {
    /// pyrofork `utils.get_input_poll_media`: the media of a poll, of one of
    /// its options or of a quiz explanation. File ids and URLs are sent as
    /// they are; files are uploaded to the chat with messages.uploadMedia
    /// first. Photos keep their live video.
    pub(crate) async fn poll_input_media(
        &self,
        peer: &enums::InputPeer,
        media: Option<&InputMedia>,
    ) -> Result<Option<enums::InputMedia>, ClientError> {
        let Some(item) = media else { return Ok(None) };
        let file_type = match item {
            InputMedia::Photo(_) => FileType::Photo,
            InputMedia::Video(_) => FileType::Video,
            InputMedia::Animation(_) => FileType::Animation,
            InputMedia::Audio(_) => FileType::Audio,
            InputMedia::Document(_) => FileType::Document,
        };
        let is_photo = file_type == FileType::Photo;
        let file = item.media();
        let input = match file {
            InputFile::Url(url) if is_photo => types::InputMediaPhotoExternal {
                spoiler: false,
                url: url.clone(),
                ttl_seconds: None,
            }
            .into(),
            InputFile::Url(url) => document_external(url, false),
            InputFile::FileId(id) => input_media_from_file_id(id, Some(file_type), false, None)?,
            InputFile::Path(_) | InputFile::Bytes { .. } => {
                let source = file
                    .upload()
                    .ok_or(ClientError::InvalidArgument("nothing to send"))?;
                let saved = self.save_file(source, None).await?;
                let uploaded: enums::InputMedia = if is_photo {
                    types::InputMediaUploadedPhoto {
                        spoiler: false,
                        live_photo: false,
                        file: saved,
                        stickers: None,
                        ttl_seconds: None,
                        video: None,
                    }
                    .into()
                } else {
                    self.poll_uploaded_document(item, saved).await?
                };
                match self.upload_media(peer, uploaded, None).await? {
                    photo @ enums::MessageMedia::MessageMediaPhoto(_) => {
                        photo_media(input_photo(photo)?, false)
                    }
                    other => document_media(input_document(other)?, false),
                }
            }
        };
        match item {
            InputMedia::Photo(InputMediaPhoto {
                live_video: Some(video),
                ..
            }) => Ok(Some(
                self.add_live_photo_video(peer, input, video, None).await?,
            )),
            _ => Ok(Some(input)),
        }
    }

    /// The uploaded document of a poll media (pyrofork's attributes, name
    /// and MIME type).
    async fn poll_uploaded_document(
        &self,
        item: &InputMedia,
        saved: enums::InputFile,
    ) -> Result<enums::InputMedia, ClientError> {
        let (custom_name, thumb) = match item {
            InputMedia::Photo(_) => (None, &None),
            InputMedia::Video(v) => (v.file_name.clone(), &v.thumb),
            InputMedia::Animation(a) => (None, &a.thumb),
            InputMedia::Audio(a) => (a.file_name.clone(), &a.thumb),
            InputMedia::Document(d) => (d.file_name.clone(), &d.thumb),
        };
        let file_name = custom_name
            .filter(|n| !n.is_empty())
            .or_else(|| item.media().file_name())
            .unwrap_or_else(|| "file".into());
        let mut mime_type = guess_mime_type(&file_name).map(String::from);
        let mut attributes: Vec<enums::DocumentAttribute> =
            vec![types::DocumentAttributeFilename {
                file_name: file_name.clone(),
            }
            .into()];
        match item {
            InputMedia::Video(v) => {
                attributes.push(video_attribute(
                    v.duration,
                    v.width,
                    v.height,
                    v.supports_streaming,
                ));
                mime_type = mime_type.or_else(|| Some("video/mp4".into()));
            }
            InputMedia::Animation(a) => {
                attributes.push(video_attribute(a.duration, a.width, a.height, false));
                attributes.push(enums::DocumentAttribute::DocumentAttributeAnimated);
                mime_type = mime_type.or_else(|| Some("video/mp4".into()));
            }
            InputMedia::Audio(a) => {
                attributes.push(
                    types::DocumentAttributeAudio {
                        voice: false,
                        duration: a.duration,
                        title: Some(a.title.clone()),
                        performer: Some(a.performer.clone()),
                        waveform: None,
                    }
                    .into(),
                );
                mime_type = mime_type.or_else(|| Some("audio/mpeg".into()));
            }
            _ => {}
        }
        let thumb = match thumb.as_ref().and_then(InputFile::upload) {
            Some(t) => Some(self.save_file(t, None).await?),
            None => None,
        };
        Ok(types::InputMediaUploadedDocument {
            nosound_video: false,
            force_file: false,
            spoiler: false,
            file: saved,
            thumb,
            mime_type: mime_type.unwrap_or_else(|| "application/zip".into()),
            attributes,
            stickers: None,
            video_cover: None,
            video_timestamp: None,
            ttl_seconds: None,
        }
        .into())
    }
}
