//! Sticker sets and sticker files (pyrofork `methods/stickers`).

use pyrorust_tl::{enums, functions, types};

use crate::file_id::{FileId, FileLocation, FileType};
use crate::methods::media::{
    input_media_from_file_id, DocumentAttributes, InputFile, SendMediaOptions,
};
use crate::mime::guess_mime_type;
use crate::types::{
    document_file_name, Document, MaskPosition, Sticker, StickerFormat, StickerSet,
};
use crate::{Client, ClientError, PeerRef};

/// The emoji pyrofork gives a sticker when none is given.
pub const DEFAULT_STICKER_EMOJI: &str = "🤔";

/// What [`Client::replace_sticker_in_set`] sets besides the sticker
/// (pyrofork's keyword arguments).
#[derive(Debug, Clone)]
pub struct ReplaceStickerOptions {
    /// The owner of the set, whose chat a bot uploads into (required for
    /// bots uploading a file).
    pub user_id: Option<PeerRef>,
    /// The sticker's emoji ([`DEFAULT_STICKER_EMOJI`] by default).
    pub emoji: String,
    /// Its search keywords.
    pub keywords: Vec<String>,
    /// Where it is placed, for a mask.
    pub mask_position: Option<MaskPosition>,
    /// What kind of sticker the file is; `None` tells it from the file name.
    pub sticker_format: Option<StickerFormat>,
}

impl Default for ReplaceStickerOptions {
    fn default() -> Self {
        ReplaceStickerOptions {
            user_id: None,
            emoji: DEFAULT_STICKER_EMOJI.to_owned(),
            keywords: Vec::new(),
            mask_position: None,
            sticker_format: None,
        }
    }
}

/// The InputDocument of a sticker given by file id: any file id of a
/// document goes, as TDLib's (pyrofork `sticker_inputs.get_input_document`).
pub(crate) fn input_document(sticker: &str) -> Result<enums::InputDocument, ClientError> {
    let decoded = FileId::decode(sticker).map_err(|_| {
        ClientError::InvalidArgument("failed to decode the sticker: not a valid file id")
    })?;
    match decoded.location {
        FileLocation::Document {
            media_id,
            access_hash,
        } => Ok(types::InputDocument {
            id: media_id,
            access_hash,
            file_reference: decoded.file_reference,
        }
        .into()),
        FileLocation::Photo { .. } => Err(ClientError::InvalidArgument(
            "expected a sticker, got the file id of a photo",
        )),
        FileLocation::Web { .. } => Err(ClientError::InvalidArgument(
            "the file id belongs to a web file, which can't be a sticker",
        )),
    }
}

/// The emoji of a sticker in one string (pyrofork
/// `sticker_inputs.get_emojis`); none is `InvalidArgument`.
pub(crate) fn emojis(emoji_list: &[impl AsRef<str>]) -> Result<String, ClientError> {
    let emojis: String = emoji_list.iter().map(AsRef::as_ref).collect();
    if emojis.is_empty() {
        return Err(ClientError::InvalidArgument(
            "at least one emoji is required",
        ));
    }
    Ok(emojis)
}

/// The search keywords of a sticker, separated by commas; commas and line
/// breaks within one become spaces, as TDLib's (pyrofork
/// `sticker_inputs.get_keywords`).
pub(crate) fn keywords(keywords: &[impl AsRef<str>]) -> String {
    keywords
        .iter()
        .map(|k| k.as_ref().replace([',', '\n'], " "))
        .collect::<Vec<_>>()
        .join(",")
}

fn short_name(set_short_name: &str) -> enums::InputStickerSet {
    types::InputStickerSetShortName {
        short_name: set_short_name.to_owned(),
    }
    .into()
}

fn sticker_set(answer: enums::messages::StickerSet) -> Result<StickerSet, ClientError> {
    match answer {
        enums::messages::StickerSet::StickerSet(r) => Ok(StickerSet::from_raw(&r.set)),
        enums::messages::StickerSet::StickerSetNotModified => Err(ClientError::UnexpectedAnswer(
            "the sticker set was not modified",
        )),
    }
}

impl Client {
    /// A sticker set by its short name (pyrofork `get_sticker_set`).
    pub async fn get_sticker_set(&self, set_short_name: &str) -> Result<StickerSet, ClientError> {
        let answer = self
            .invoke(&functions::messages::GetStickerSet {
                stickerset: short_name(set_short_name),
                hash: 0,
            })
            .await?;
        sticker_set(answer)
    }

    /// Deletes a sticker set the user made (pyrofork `delete_sticker_set`).
    pub async fn delete_sticker_set(&self, set_short_name: &str) -> Result<bool, ClientError> {
        self.invoke(&functions::stickers::DeleteStickerSet {
            stickerset: short_name(set_short_name),
        })
        .await
    }

    /// The custom emoji stickers a forum topic can have as icon (pyrofork
    /// `get_forum_topic_icon_stickers`): the set's name is kept, as
    /// pyrofork's, so only the stickers of other sets read theirs (D165).
    pub async fn get_forum_topic_icon_stickers(&self) -> Result<Vec<Sticker>, ClientError> {
        let answer = self
            .invoke(&functions::messages::GetStickerSet {
                stickerset: enums::InputStickerSet::InputStickerSetEmojiDefaultTopicIcons,
                hash: 0,
            })
            .await?;
        let enums::messages::StickerSet::StickerSet(r) = answer else {
            return Err(ClientError::UnexpectedAnswer(
                "the sticker set was not modified",
            ));
        };
        self.keep_sticker_set_name(&r.set);
        let mut stickers: Vec<Sticker> = r
            .documents
            .iter()
            .filter_map(|d| match d {
                enums::Document::Document(d) => Sticker::from_document(d),
                enums::Document::DocumentEmpty(_) => None,
            })
            .collect();
        self.name_stickers(&mut stickers).await;
        Ok(stickers)
    }

    /// Sets the sticker set of a supergroup (pyrofork
    /// `set_chat_sticker_set`). Another chat is `InvalidArgument`, before
    /// anything is sent.
    pub async fn set_chat_sticker_set(
        &self,
        chat: impl Into<PeerRef>,
        set_short_name: &str,
    ) -> Result<bool, ClientError> {
        self.set_supergroup_sticker_set(chat, short_name(set_short_name))
            .await
    }

    /// Removes the sticker set of a supergroup (pyrofork
    /// `delete_chat_sticker_set`). Another chat is `InvalidArgument`.
    pub async fn delete_chat_sticker_set(
        &self,
        chat: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        self.set_supergroup_sticker_set(chat, enums::InputStickerSet::InputStickerSetEmpty)
            .await
    }

    async fn set_supergroup_sticker_set(
        &self,
        chat: impl Into<PeerRef>,
        stickerset: enums::InputStickerSet,
    ) -> Result<bool, ClientError> {
        let enums::InputPeer::InputPeerChannel(c) = self.resolve_peer(chat).await? else {
            return Err(ClientError::InvalidArgument(
                "the chat id doesn't belong to a supergroup",
            ));
        };
        self.invoke(&functions::channels::SetStickers {
            channel: types::InputChannel {
                channel_id: c.channel_id,
                access_hash: c.access_hash,
            }
            .into(),
            stickerset,
        })
        .await
    }

    /// Renames a sticker set (pyrofork `set_sticker_set_title`).
    pub async fn set_sticker_set_title(
        &self,
        set_short_name: &str,
        title: &str,
    ) -> Result<StickerSet, ClientError> {
        let answer = self
            .invoke(&functions::stickers::RenameStickerSet {
                stickerset: short_name(set_short_name),
                title: title.to_owned(),
            })
            .await?;
        sticker_set(answer)
    }

    /// Changes the emoji of a sticker (pyrofork `set_sticker_emoji_list`).
    /// None is `InvalidArgument`.
    pub async fn set_sticker_emoji_list(
        &self,
        sticker: &str,
        emoji_list: &[impl AsRef<str>],
    ) -> Result<StickerSet, ClientError> {
        let sticker = input_document(sticker)?;
        let emoji = Some(emojis(emoji_list)?);
        self.change_sticker(sticker, emoji, None, None).await
    }

    /// Changes the search keywords of a sticker; none removes them
    /// (pyrofork `set_sticker_keywords`).
    pub async fn set_sticker_keywords(
        &self,
        sticker: &str,
        keywords: &[impl AsRef<str>],
    ) -> Result<StickerSet, ClientError> {
        let sticker = input_document(sticker)?;
        let keywords = Some(self::keywords(keywords));
        self.change_sticker(sticker, None, None, keywords).await
    }

    /// Changes where a mask is placed; `None` removes it (pyrofork
    /// `set_sticker_mask_position`).
    pub async fn set_sticker_mask_position(
        &self,
        sticker: &str,
        mask_position: Option<&MaskPosition>,
    ) -> Result<StickerSet, ClientError> {
        let sticker = input_document(sticker)?;
        let mask_coords = mask_position.map(MaskPosition::to_raw);
        self.change_sticker(sticker, None, mask_coords, None).await
    }

    async fn change_sticker(
        &self,
        sticker: enums::InputDocument,
        emoji: Option<String>,
        mask_coords: Option<enums::MaskCoords>,
        keywords: Option<String>,
    ) -> Result<StickerSet, ClientError> {
        let answer = self
            .invoke(&functions::stickers::ChangeSticker {
                sticker,
                emoji,
                mask_coords,
                keywords,
            })
            .await?;
        sticker_set(answer)
    }

    /// Moves a sticker in its set, 0 being the first place (pyrofork
    /// `set_sticker_position_in_set`). A negative position is
    /// `InvalidArgument`.
    pub async fn set_sticker_position_in_set(
        &self,
        sticker: &str,
        position: i32,
    ) -> Result<StickerSet, ClientError> {
        if position < 0 {
            return Err(ClientError::InvalidArgument(
                "the position must be zero or positive",
            ));
        }
        let answer = self
            .invoke(&functions::stickers::ChangeStickerPosition {
                sticker: input_document(sticker)?,
                position,
            })
            .await?;
        sticker_set(answer)
    }

    /// Removes a sticker from its set (pyrofork `delete_sticker_from_set`).
    pub async fn delete_sticker_from_set(&self, sticker: &str) -> Result<StickerSet, ClientError> {
        let answer = self
            .invoke(&functions::stickers::RemoveStickerFromSet {
                sticker: input_document(sticker)?,
            })
            .await?;
        sticker_set(answer)
    }

    /// Sets the thumbnail of a custom emoji set to one of its emoji; `None`
    /// sets its first (pyrofork `set_custom_emoji_sticker_set_thumbnail`).
    pub async fn set_custom_emoji_sticker_set_thumbnail(
        &self,
        set_short_name: &str,
        custom_emoji_id: Option<i64>,
    ) -> Result<StickerSet, ClientError> {
        let answer = self
            .invoke(&functions::stickers::SetStickerSetThumb {
                stickerset: short_name(set_short_name),
                thumb: None,
                thumb_document_id: Some(custom_emoji_id.unwrap_or(0)),
            })
            .await?;
        sticker_set(answer)
    }

    /// Uploads a sticker file without sending it (pyrofork
    /// `upload_sticker_file`), as TDLib's uploadStickerFile: a static
    /// sticker as an image/png document whatever its image, a video sticker
    /// as video/webm and an animated one as a 512x512 sticker. A bot needs
    /// `user_id`, the owner of the set, whose chat it uploads into. A file id
    /// or a missing file is `InvalidArgument`, and so are animated and video
    /// stickers by URL.
    pub async fn upload_sticker_file(
        &self,
        sticker: InputFile,
        user_id: Option<PeerRef>,
        sticker_format: Option<StickerFormat>,
    ) -> Result<Document, ClientError> {
        let document = self
            .upload_sticker(&sticker, user_id, sticker_format, false)
            .await?;
        Ok(Document::from_document(
            &document,
            document_file_name(&document),
        ))
    }

    /// Replaces a sticker of a set by another, given by file id or uploaded
    /// as [`Client::upload_sticker_file`] does (pyrofork
    /// `replace_sticker_in_set`). No emoji is `InvalidArgument`.
    pub async fn replace_sticker_in_set(
        &self,
        old_sticker: &str,
        sticker: InputFile,
        options: ReplaceStickerOptions,
    ) -> Result<StickerSet, ClientError> {
        let old_document = input_document(old_sticker)?;
        let emoji = emojis(&[&options.emoji])?;
        let keywords = Some(keywords(&options.keywords)).filter(|k| !k.is_empty());
        let mask_coords = options.mask_position.as_ref().map(MaskPosition::to_raw);
        let document = self
            .new_input_document(&sticker, options.user_id, options.sticker_format, false)
            .await?;
        let answer = self
            .invoke(&functions::stickers::ReplaceSticker {
                sticker: old_document,
                new_sticker: types::InputStickerSetItem {
                    document,
                    emoji,
                    mask_coords,
                    keywords,
                }
                .into(),
            })
            .await?;
        sticker_set(answer)
    }

    /// Sets the thumbnail of a sticker set, given by file id or uploaded
    /// (an animated one as a 100x100 sticker); `None` removes it (pyrofork
    /// `set_sticker_set_thumbnail`).
    pub async fn set_sticker_set_thumbnail(
        &self,
        set_short_name: &str,
        thumbnail: Option<InputFile>,
        user_id: Option<PeerRef>,
        sticker_format: Option<StickerFormat>,
    ) -> Result<StickerSet, ClientError> {
        let thumb = match thumbnail {
            Some(thumbnail) => {
                self.new_input_document(&thumbnail, user_id, sticker_format, true)
                    .await?
            }
            None => enums::InputDocument::InputDocumentEmpty,
        };
        let answer = self
            .invoke(&functions::stickers::SetStickerSetThumb {
                stickerset: short_name(set_short_name),
                thumb: Some(thumb),
                thumb_document_id: None,
            })
            .await?;
        sticker_set(answer)
    }

    /// Adds a sticker to a set (pyrofork `add_sticker_to_set`). A file to
    /// upload is sent as a document to `user_id` (the user's own chat by
    /// default), then deleted. Bots need `user_id`.
    pub async fn add_sticker_to_set(
        &self,
        set_short_name: &str,
        sticker: InputFile,
        user_id: Option<PeerRef>,
        emoji: &str,
    ) -> Result<StickerSet, ClientError> {
        if user_id.is_none() && self.is_bot_session() {
            return Err(ClientError::InvalidArgument("user_id is required for bots"));
        }
        let document = self.sent_document(&sticker, user_id).await?;
        let answer = self
            .invoke(&functions::stickers::AddStickerToSet {
                stickerset: short_name(set_short_name),
                sticker: types::InputStickerSetItem {
                    document,
                    emoji: emoji.to_owned(),
                    mask_coords: None,
                    keywords: None,
                }
                .into(),
            })
            .await?;
        sticker_set(answer)
    }

    /// Makes a sticker set of one sticker, owned by `user_id` (the user by
    /// default; required for bots) (pyrofork `create_sticker_set`). A file to
    /// upload is sent as a document to `user_id`, then deleted.
    pub async fn create_sticker_set(
        &self,
        title: &str,
        short_name: &str,
        sticker: InputFile,
        user_id: Option<PeerRef>,
        emoji: &str,
        masks: bool,
    ) -> Result<StickerSet, ClientError> {
        if user_id.is_none() && self.is_bot_session() {
            return Err(ClientError::InvalidArgument("user_id is required for bots"));
        }
        let document = self.sent_document(&sticker, user_id.clone()).await?;
        let peer = self.resolve_peer(user_id.unwrap_or(PeerRef::Me)).await?;
        let user_id = crate::utils::input_user(&peer).ok_or(ClientError::InvalidArgument(
            "the user id must belong to a user",
        ))?;
        let answer = self
            .invoke(&functions::stickers::CreateStickerSet {
                masks,
                emojis: false,
                text_color: false,
                user_id,
                title: title.to_owned(),
                short_name: short_name.to_owned(),
                thumb: None,
                stickers: vec![types::InputStickerSetItem {
                    document,
                    emoji: emoji.to_owned(),
                    mask_coords: None,
                    keywords: None,
                }
                .into()],
                software: None,
            })
            .await?;
        sticker_set(answer)
    }

    fn is_bot_session(&self) -> bool {
        self.me().is_some_and(|m| m.is_bot)
    }

    /// The InputDocument of a sticker given by file id, or of a file once
    /// uploaded (pyrofork `sticker_inputs.get_new_input_document`).
    async fn new_input_document(
        &self,
        sticker: &InputFile,
        user_id: Option<PeerRef>,
        sticker_format: Option<StickerFormat>,
        is_thumbnail: bool,
    ) -> Result<enums::InputDocument, ClientError> {
        if let InputFile::FileId(id) = sticker {
            return input_document(id);
        }
        let document = self
            .upload_sticker(sticker, user_id, sticker_format, is_thumbnail)
            .await?;
        Ok(types::InputDocument {
            id: document.id,
            access_hash: document.access_hash,
            file_reference: document.file_reference,
        }
        .into())
    }

    /// pyrofork `sticker_inputs.upload_sticker`: messages.uploadMedia into
    /// the chat with `user_id` (the user's own by default).
    async fn upload_sticker(
        &self,
        sticker: &InputFile,
        user_id: Option<PeerRef>,
        sticker_format: Option<StickerFormat>,
        is_thumbnail: bool,
    ) -> Result<types::Document, ClientError> {
        if user_id.is_none() && self.is_bot_session() {
            return Err(ClientError::InvalidArgument("user_id is required for bots"));
        }
        let missing = ClientError::InvalidArgument(
            "the sticker is neither an existing local file nor an HTTP URL",
        );
        let name = match sticker {
            InputFile::FileId(_) => return Err(missing),
            InputFile::Path(p) if !p.is_file() => return Err(missing),
            InputFile::Path(p) => p.to_string_lossy().into_owned(),
            InputFile::Bytes { name, .. } => name.clone(),
            InputFile::Url(url) => url.clone(),
        };
        let format =
            sticker_format.unwrap_or_else(|| StickerFormat::from_mime_type(guess_mime_type(&name)));
        let is_url = matches!(sticker, InputFile::Url(_));
        if is_url && format != StickerFormat::Static {
            return Err(ClientError::InvalidArgument(
                "animated and video stickers can't be uploaded by URL",
            ));
        }
        // Before the upload, which a wrong user_id would waste.
        let peer = self.resolve_peer(user_id.unwrap_or(PeerRef::Me)).await?;
        let media: enums::InputMedia = match sticker.upload() {
            None => types::InputMediaDocumentExternal {
                spoiler: false,
                url: name,
                ttl_seconds: None,
                video_cover: None,
                video_timestamp: None,
            }
            .into(),
            Some(upload) => {
                let file = self.save_file(upload, None).await?;
                let (mime_type, attributes) = match format {
                    StickerFormat::Animated => {
                        let size = if is_thumbnail { 100 } else { 512 };
                        (
                            "application/x-tgsticker",
                            vec![
                                types::DocumentAttributeImageSize { w: size, h: size }.into(),
                                types::DocumentAttributeSticker {
                                    mask: false,
                                    alt: String::new(),
                                    stickerset: enums::InputStickerSet::InputStickerSetEmpty,
                                    mask_coords: None,
                                }
                                .into(),
                            ],
                        )
                    }
                    StickerFormat::Video => ("video/webm", file_name("sticker.webm")),
                    StickerFormat::Static => ("image/png", file_name("sticker.png")),
                };
                types::InputMediaUploadedDocument {
                    nosound_video: false,
                    force_file: false,
                    spoiler: false,
                    file,
                    thumb: None,
                    mime_type: mime_type.to_owned(),
                    attributes,
                    stickers: None,
                    video_cover: None,
                    video_timestamp: None,
                    ttl_seconds: None,
                }
                .into()
            }
        };
        let answer = self
            .invoke(&functions::messages::UploadMedia {
                business_connection_id: None,
                peer,
                media,
            })
            .await?;
        if let enums::MessageMedia::MessageMediaDocument(m) = answer {
            if let Some(enums::Document::Document(d)) = m.document {
                return Ok(*d);
            }
        }
        Err(ClientError::InvalidArgument(
            "Telegram didn't take the file for a sticker file",
        ))
    }

    /// The InputDocument of a sticker given by file id (of any kind, as
    /// pyrofork's), or sent as a document to `user_id` (the user's own chat
    /// by default) and deleted, as pyrofork's `add_sticker_to_set` and
    /// `create_sticker_set` do.
    async fn sent_document(
        &self,
        sticker: &InputFile,
        user_id: Option<PeerRef>,
    ) -> Result<enums::InputDocument, ClientError> {
        if let InputFile::FileId(id) = sticker {
            let decoded = FileId::decode(id).map_err(|_| {
                ClientError::InvalidArgument("failed to decode the sticker: not a valid file id")
            })?;
            let (FileLocation::Document {
                media_id,
                access_hash,
            }
            | FileLocation::Photo {
                media_id,
                access_hash,
                ..
            }) = decoded.location
            else {
                return Err(ClientError::InvalidArgument(
                    "the file id belongs to a web file, which can't be a sticker",
                ));
            };
            return Ok(types::InputDocument {
                id: media_id,
                access_hash,
                file_reference: decoded.file_reference,
            }
            .into());
        }
        let message = self
            .send_document(
                user_id.unwrap_or(PeerRef::Me),
                sticker.clone(),
                DocumentAttributes {
                    force_document: true,
                },
                SendMediaOptions {
                    disable_notification: true,
                    ..SendMediaOptions::default()
                },
            )
            .await?;
        let document = message
            .document
            .as_ref()
            .ok_or(ClientError::UnexpectedAnswer("the message has no document"))?;
        let enums::InputMedia::InputMediaDocument(media) = input_media_from_file_id(
            &document.info.file_id,
            Some(FileType::Document),
            false,
            None,
        )?
        else {
            return Err(ClientError::UnexpectedAnswer("the message has no document"));
        };
        let chat = message
            .chat
            .as_ref()
            .ok_or(ClientError::UnexpectedAnswer("the message has no chat"))?;
        self.delete_messages(chat.id, vec![message.id], true)
            .await?;
        Ok(media.id)
    }
}

fn file_name(name: &str) -> Vec<enums::DocumentAttribute> {
    vec![types::DocumentAttributeFilename {
        file_name: name.to_owned(),
    }
    .into()]
}
