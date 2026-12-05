//! Users (pyrofork `methods/users`). `get_me` is on [`Client`] itself.

use pyrorust_tl::{enums, functions};

use crate::file_id::FileType;
use crate::methods::media::input_media_from_file_id;
use crate::types::{Birthday, Chat, EmojiStatus, User, WebBrowserSettings};
use crate::utils::{input_channel, input_user};
use crate::{Client, ClientError, PeerRef};

impl Client {
    /// The users of these ids or usernames, in one users.getUsers (pyrofork
    /// `get_users`; its single-user form is a list of one). Each is `None`
    /// where Telegram gives an empty user, as pyrofork's `User._parse`.
    /// Something not a user is `InvalidArgument` (pyrofork sends its
    /// InputPeer, D47).
    pub async fn get_users<P: Into<PeerRef>>(
        &self,
        user_ids: impl IntoIterator<Item = P>,
    ) -> Result<Vec<Option<User>>, ClientError> {
        let mut id = Vec::new();
        for user in user_ids {
            let peer = self.resolve_peer(user).await?;
            id.push(input_user(&peer).ok_or(ClientError::InvalidArgument(
                "the user id must belong to a user",
            ))?);
        }
        let users = self.invoke(&functions::users::GetUsers { id }).await?;
        Ok(users.iter().map(User::from_raw).collect())
    }

    /// Blocks a user (pyrofork `block_user`).
    pub async fn block_user(&self, user: impl Into<PeerRef>) -> Result<bool, ClientError> {
        let id = self.resolve_peer(user).await?;
        self.invoke(&functions::contacts::Block {
            my_stories_from: false,
            id,
        })
        .await
    }

    /// Unblocks a user (pyrofork `unblock_user`).
    pub async fn unblock_user(&self, user: impl Into<PeerRef>) -> Result<bool, ClientError> {
        let id = self.resolve_peer(user).await?;
        self.invoke(&functions::contacts::Unblock {
            my_stories_from: false,
            id,
        })
        .await
    }

    /// Sets the user's username; `None` (or empty) removes it (pyrofork
    /// `set_username`).
    pub async fn set_username(&self, username: Option<&str>) -> Result<bool, ClientError> {
        self.invoke(&functions::account::UpdateUsername {
            username: username.unwrap_or_default().to_owned(),
        })
        .await?;
        Ok(true)
    }

    /// Sets the user's birthday (pyrofork `update_birthday`).
    pub async fn update_birthday(
        &self,
        day: i32,
        month: i32,
        year: Option<i32>,
    ) -> Result<bool, ClientError> {
        let birthday = Birthday { day, month, year };
        self.invoke(&functions::account::UpdateBirthday {
            birthday: Some(birthday.to_raw()),
        })
        .await
    }

    /// Shows a channel on the user's profile (pyrofork
    /// `update_personal_chat`). Something not a channel is
    /// `InvalidArgument` (pyrofork sends its InputPeer).
    pub async fn update_personal_chat(
        &self,
        chat: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let channel = input_channel(&peer).ok_or(ClientError::InvalidArgument(
            "the chat id must belong to a channel",
        ))?;
        self.invoke(&functions::account::UpdatePersonalChannel { channel })
            .await
    }

    /// Changes the user's names and bio; `None` keeps each (pyrofork
    /// `update_profile`).
    pub async fn update_profile(
        &self,
        first_name: Option<&str>,
        last_name: Option<&str>,
        bio: Option<&str>,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::account::UpdateProfile {
            first_name: first_name.map(str::to_owned),
            last_name: last_name.map(str::to_owned),
            about: bio.map(str::to_owned),
        })
        .await?;
        Ok(true)
    }

    /// Sets the user's emoji status; `None` removes it (pyrofork
    /// `set_emoji_status`).
    pub async fn set_emoji_status(
        &self,
        emoji_status: Option<&EmojiStatus>,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::account::UpdateEmojiStatus {
            emoji_status: emoji_status
                .map_or(enums::EmojiStatus::EmojiStatusEmpty, EmojiStatus::to_raw),
        })
        .await?;
        Ok(true)
    }

    /// The default emoji statuses (pyrofork `get_default_emoji_statuses`;
    /// none when Telegram answers "not modified").
    pub async fn get_default_emoji_statuses(&self) -> Result<Vec<EmojiStatus>, ClientError> {
        let statuses = self
            .invoke(&functions::account::GetDefaultEmojiStatuses { hash: 0 })
            .await?;
        let enums::account::EmojiStatuses::EmojiStatuses(r) = statuses else {
            return Ok(Vec::new());
        };
        Ok(r.statuses
            .iter()
            .filter_map(EmojiStatus::from_raw)
            .collect())
    }

    /// The chats in common with a user, up to 100 (pyrofork
    /// `get_common_chats`). Something not a user is `InvalidArgument`.
    pub async fn get_common_chats(
        &self,
        user: impl Into<PeerRef>,
    ) -> Result<Vec<Chat>, ClientError> {
        let peer = self.resolve_peer(user).await?;
        let user_id = input_user(&peer).ok_or(ClientError::InvalidArgument(
            "the user id doesn't belong to a user",
        ))?;
        let chats = self
            .invoke(&functions::messages::GetCommonChats {
                user_id,
                max_id: 0,
                limit: 100,
            })
            .await?;
        let chats = match &chats {
            enums::messages::Chats::Chats(c) => &c.chats,
            enums::messages::Chats::ChatsSlice(c) => &c.chats,
        };
        Ok(chats.iter().filter_map(Chat::from_raw).collect())
    }

    /// Deletes profile photos by their file ids (pyrofork
    /// `delete_profile_photos`; one id is a list of one).
    pub async fn delete_profile_photos(
        &self,
        photo_ids: &[impl AsRef<str>],
    ) -> Result<bool, ClientError> {
        let mut id = Vec::with_capacity(photo_ids.len());
        for photo in photo_ids {
            let enums::InputMedia::InputMediaPhoto(m) =
                input_media_from_file_id(photo.as_ref(), Some(FileType::Photo), false, None)?
            else {
                return Err(ClientError::InvalidArgument("not a photo file id"));
            };
            id.push(m.id);
        }
        let deleted = self.invoke(&functions::photos::DeletePhotos { id }).await?;
        Ok(!deleted.is_empty())
    }

    /// How links are opened (pyrofork `get_web_browser_settings`; `None`
    /// when Telegram answers "not modified").
    pub async fn get_web_browser_settings(
        &self,
    ) -> Result<Option<WebBrowserSettings>, ClientError> {
        let settings = self
            .invoke(&functions::account::GetWebBrowserSettings { hash: 0 })
            .await?;
        Ok(WebBrowserSettings::from_raw(&settings))
    }

    /// Changes how links are opened (pyrofork
    /// `change_web_browser_settings`).
    pub async fn change_web_browser_settings(
        &self,
        open_external_browser: bool,
        display_close_button: bool,
    ) -> Result<Option<WebBrowserSettings>, ClientError> {
        let settings = self
            .invoke(&functions::account::UpdateWebBrowserSettings {
                open_external_browser,
                display_close_button,
            })
            .await?;
        Ok(WebBrowserSettings::from_raw(&settings))
    }

    /// Opens a site's links in the external browser or in the app
    /// (pyrofork `add_web_browser_settings_exception`).
    pub async fn add_web_browser_settings_exception(
        &self,
        url: &str,
        open_external_browser: bool,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::account::ToggleWebBrowserSettingsException {
            delete: false,
            open_external_browser: Some(open_external_browser),
            url: url.to_owned(),
        })
        .await?;
        Ok(true)
    }

    /// Removes a site's exception (pyrofork
    /// `remove_web_browser_settings_exception`).
    pub async fn remove_web_browser_settings_exception(
        &self,
        url: &str,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::account::ToggleWebBrowserSettingsException {
            delete: true,
            open_external_browser: None,
            url: url.to_owned(),
        })
        .await?;
        Ok(true)
    }

    /// Removes every site's exception (pyrofork
    /// `remove_all_web_browser_settings_exceptions`).
    pub async fn remove_all_web_browser_settings_exceptions(
        &self,
    ) -> Result<Option<WebBrowserSettings>, ClientError> {
        let settings = self
            .invoke(&functions::account::DeleteWebBrowserSettingsExceptions {})
            .await?;
        Ok(WebBrowserSettings::from_raw(&settings))
    }
}
