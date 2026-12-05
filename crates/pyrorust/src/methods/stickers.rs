//! Sticker sets (pyrofork `methods/stickers`): the methods that take
//! stickers by file id.

use pyrorust_tl::{enums, functions, types};

use crate::file_id::{FileId, FileLocation};
use crate::types::{MaskPosition, Sticker, StickerSet};
use crate::{Client, ClientError, PeerRef};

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
    /// `get_forum_topic_icon_stickers`; without their set's name, D112).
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
        Ok(r.documents
            .iter()
            .filter_map(|d| match d {
                enums::Document::Document(d) => Sticker::from_document(d),
                enums::Document::DocumentEmpty(_) => None,
            })
            .collect())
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
}
