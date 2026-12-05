//! More chat methods (pyrofork `methods/chats/set_chat_photo.py`,
//! `get_guard_bot_web_app_url.py`,
//! `process_chat_protected_content_disable_request.py` and
//! `get_chat_share_theme_backdrops.py`).

use pyrorust_tl::{enums, functions, types};

use crate::file_id::FileType;
use crate::methods::media::{input_media_from_file_id, InputFile};
use crate::types::{ChatShareThemeBackdrop, Message};
use crate::utils::{input_channel, py_json_dumps};
use crate::{Client, ClientError, PeerRef};

/// What [`Client::set_chat_photo`] sets: a photo, a video or an emoji (in
/// this order of precedence), as pyrofork's keyword arguments.
#[derive(Debug, Clone, Default)]
pub struct SetChatPhotoOptions {
    /// A photo to upload, or the file id of a photo.
    pub photo: Option<InputFile>,
    /// A custom emoji id, shown animated on a background.
    pub emoji: Option<i64>,
    /// The background colors of the emoji (RGB, up to 4 for a gradient;
    /// white by default).
    pub emoji_background: Option<Vec<i32>>,
    /// A video to upload (a square MPEG4 of up to 10 s).
    pub video: Option<InputFile>,
    /// The second of the video shown as a still.
    pub video_start_ts: Option<f64>,
}

/// pyrofork's ValueError of set_chat_photo for a user.
fn belongs_to_a_user() -> ClientError {
    ClientError::InvalidArgument("the chat belongs to a user")
}

impl Client {
    /// Sets the photo of a group, supergroup or channel (pyrofork
    /// `set_chat_photo`): the service message announcing it, or `None` when
    /// the answer has no new message (pyrofork: True).
    pub async fn set_chat_photo(
        &self,
        chat: impl Into<PeerRef>,
        options: SetChatPhotoOptions,
    ) -> Result<Option<Message>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let uploaded = |file: Option<enums::InputFile>, video: Option<enums::InputFile>| {
            types::InputChatUploadedPhoto {
                file,
                video,
                video_start_ts: options.video_start_ts,
                video_emoji_markup: None,
            }
        };
        let photo: enums::InputChatPhoto = if let Some(photo) = &options.photo {
            match photo.upload() {
                Some(source) => uploaded(Some(self.save_file(source, None).await?), None).into(),
                None => {
                    let InputFile::FileId(file_id) = photo else {
                        return Err(ClientError::InvalidArgument(
                            "the photo must be a file or a file id",
                        ));
                    };
                    let media =
                        input_media_from_file_id(file_id, Some(FileType::Photo), false, None)?;
                    let enums::InputMedia::InputMediaPhoto(m) = media else {
                        return Err(ClientError::InvalidArgument("the file id is not a photo"));
                    };
                    types::InputChatPhoto { id: m.id }.into()
                }
            }
        } else if let Some(video) = &options.video {
            let source = video.upload().ok_or(ClientError::InvalidArgument(
                "You must provide a valid file path for the video",
            ))?;
            uploaded(None, Some(self.save_file(source, None).await?)).into()
        } else if let Some(emoji) = options.emoji {
            types::InputChatUploadedPhoto {
                file: None,
                video: None,
                video_start_ts: None,
                video_emoji_markup: Some(
                    types::VideoSizeEmojiMarkup {
                        emoji_id: emoji,
                        background_colors: options
                            .emoji_background
                            .clone()
                            .unwrap_or_else(|| vec![0xFF_FFFF]),
                    }
                    .into(),
                ),
            }
            .into()
        } else {
            return Err(ClientError::InvalidArgument(
                "You must provide either a photo, a video or an emoji",
            ));
        };
        let answer = match &peer {
            enums::InputPeer::InputPeerChat(c) => {
                self.invoke(&functions::messages::EditChatPhoto {
                    chat_id: c.chat_id,
                    photo,
                })
                .await?
            }
            enums::InputPeer::InputPeerChannel(_) => {
                self.invoke(&functions::channels::EditPhoto {
                    channel: input_channel(&peer).ok_or_else(belongs_to_a_user)?,
                    photo,
                })
                .await?
            }
            _ => return Err(belongs_to_a_user()),
        };
        Ok(self.new_messages(&answer, false).await.into_iter().next())
    }

    /// The URL of the web app of a guard bot, for a join request it handles
    /// (pyrofork `get_guard_bot_web_app_url`). `platform` is pyrofork's
    /// "unknown" by default; `theme_params` (name and color pairs, in
    /// pyrofork's dict order) are sent as Python's `json.dumps` writes them
    /// (D86).
    pub async fn get_guard_bot_web_app_url(
        &self,
        query_id: i64,
        platform: Option<&str>,
        theme_params: Option<&[(&str, &str)]>,
    ) -> Result<String, ClientError> {
        let result = self
            .invoke(&functions::messages::RequestChatJoinWebView {
                query_id,
                // pyrofork sends no theme for an empty one.
                theme_params: theme_params.filter(|t| !t.is_empty()).map(|t| {
                    types::DataJSON {
                        data: py_json_dumps(t),
                    }
                    .into()
                }),
                platform: platform.unwrap_or("unknown").to_string(),
            })
            .await?;
        let enums::WebViewResult::WebViewResultUrl(r) = result;
        Ok(r.url)
    }

    /// Approves or declines a request to let a chat's content be forwarded
    /// and saved (pyrofork `process_chat_protected_content_disable_request`).
    pub async fn process_chat_protected_content_disable_request(
        &self,
        chat: impl Into<PeerRef>,
        request_message_id: i32,
        approve: bool,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        self.invoke(&functions::messages::ToggleNoForwards {
            peer,
            enabled: !approve,
            request_msg_id: Some(request_message_id),
        })
        .await?;
        Ok(true)
    }

    /// The backdrops of the share themes of chats (pyrofork
    /// `get_chat_share_theme_backdrops`).
    pub async fn get_chat_share_theme_backdrops(
        &self,
    ) -> Result<Vec<ChatShareThemeBackdrop>, ClientError> {
        let result = self
            .invoke(&functions::messages::GetShareThemeBackdrops { hash: 0 })
            .await?;
        Ok(match result {
            enums::ShareThemeBackdrops::ShareThemeBackdrops(r) => r
                .backdrops
                .iter()
                .map(ChatShareThemeBackdrop::from_raw)
                .collect(),
            enums::ShareThemeBackdrops::ShareThemeBackdropsNotModified => Vec::new(),
        })
    }
}
