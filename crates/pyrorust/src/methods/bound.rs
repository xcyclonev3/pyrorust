//! Bound methods of chats, users, gifts and queries (pyrofork's
//! `Chat.archive` ... `Chat.unpin_all_messages`, `Chat.full_name`,
//! `User.archive` / `unarchive` / `block` / `unblock` / `get_common_chats` /
//! `mention`, `Gift.show` / `hide` / `convert` / `upgrade` / `transfer` /
//! `wear`, `InlineQuery.answer`, `CallbackQuery.answer` and its
//! `edit_message_*`; D182): shortcuts that give the client's methods the
//! object's own id.

use crate::methods::bots::{AnswerCallbackOptions, AnswerInlineQueryOptions};
use crate::methods::chat_extras::SetChatPhotoOptions;
use crate::methods::chat_members::GetChatMembersOptions;
use crate::methods::ephemeral_messages::EditEphemeralMessageOptions;
use crate::methods::input_media::EditMessageMediaOptions;
use crate::parser::ParseMode;
use crate::types::{
    CallbackQuery, Chat, ChatMember, ChatPrivileges, EmojiStatus, EphemeralMessage, Gift,
    InlineKeyboardMarkup, InlineQuery, InlineQueryResult, InputMedia, Message, ReplyMarkup, User,
};
use crate::{Client, ClientError, InputChatPermissions, PeerRef, SendOptions};

impl Chat {
    /// The names of a user, or the title (pyrofork `Chat.full_name`): none
    /// without either.
    pub fn full_name(&self) -> Option<String> {
        let names: Vec<&str> = [&self.first_name, &self.last_name]
            .into_iter()
            .filter_map(|n| n.as_deref())
            .filter(|n| !n.is_empty())
            .collect();
        if !names.is_empty() {
            return Some(names.join(" "));
        }
        self.title.clone().filter(|t| !t.is_empty())
    }

    /// pyrofork `Chat.archive`.
    pub async fn archive(&self, client: &Client) -> Result<bool, ClientError> {
        client.archive_chats([self.id]).await
    }

    /// pyrofork `Chat.unarchive`.
    pub async fn unarchive(&self, client: &Client) -> Result<bool, ClientError> {
        client.unarchive_chats([self.id]).await
    }

    /// pyrofork `Chat.set_title`.
    pub async fn set_title(&self, client: &Client, title: &str) -> Result<bool, ClientError> {
        client.set_chat_title(self.id, title).await
    }

    /// pyrofork `Chat.set_description`.
    pub async fn set_description(
        &self,
        client: &Client,
        description: &str,
    ) -> Result<bool, ClientError> {
        client.set_chat_description(self.id, description).await
    }

    /// pyrofork `Chat.set_photo`.
    pub async fn set_photo(
        &self,
        client: &Client,
        options: SetChatPhotoOptions,
    ) -> Result<Option<Message>, ClientError> {
        client.set_chat_photo(self.id, options).await
    }

    /// pyrofork `Chat.ban_member` (`until_date` 0: forever).
    pub async fn ban_member(
        &self,
        client: &Client,
        user: impl Into<PeerRef>,
        until_date: i32,
        revoke_messages: bool,
    ) -> Result<Option<Message>, ClientError> {
        client
            .ban_chat_member(self.id, user, until_date, revoke_messages)
            .await
    }

    /// pyrofork `Chat.unban_member`.
    pub async fn unban_member(
        &self,
        client: &Client,
        user: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        client.unban_chat_member(self.id, user).await
    }

    /// pyrofork `Chat.restrict_member` (`until_date` 0: forever).
    pub async fn restrict_member(
        &self,
        client: &Client,
        user: impl Into<PeerRef>,
        permissions: InputChatPermissions,
        until_date: i32,
    ) -> Result<Chat, ClientError> {
        client
            .restrict_chat_member(self.id, user, permissions, until_date)
            .await
    }

    /// pyrofork `Chat.promote_member` (its `title` default `""`: none).
    pub async fn promote_member(
        &self,
        client: &Client,
        user: impl Into<PeerRef>,
        privileges: Option<ChatPrivileges>,
        title: Option<&str>,
    ) -> Result<bool, ClientError> {
        client
            .promote_chat_member(self.id, user, privileges, title)
            .await
    }

    /// pyrofork `Chat.join`: by its username, else its id.
    pub async fn join(&self, client: &Client) -> Result<Chat, ClientError> {
        match &self.username {
            Some(username) if !username.is_empty() => client.join_chat(username.as_str()).await,
            _ => client.join_chat(self.id).await,
        }
    }

    /// pyrofork `Chat.leave`.
    pub async fn leave(&self, client: &Client) -> Result<(), ClientError> {
        client.leave_chat(self.id, false).await
    }

    /// pyrofork `Chat.export_invite_link`.
    pub async fn export_invite_link(&self, client: &Client) -> Result<String, ClientError> {
        client.export_chat_invite_link(self.id).await
    }

    /// pyrofork `Chat.get_member`.
    pub async fn get_member(
        &self,
        client: &Client,
        user: impl Into<PeerRef>,
    ) -> Result<ChatMember, ClientError> {
        client.get_chat_member(self.id, user).await
    }

    /// pyrofork `Chat.get_members`.
    pub async fn get_members(
        &self,
        client: &Client,
        options: GetChatMembersOptions,
    ) -> Result<Vec<ChatMember>, ClientError> {
        client.get_chat_members(self.id, options).await
    }

    /// pyrofork `Chat.add_members` (its `forward_limit` default 100).
    pub async fn add_members<P: Into<PeerRef>>(
        &self,
        client: &Client,
        users: impl IntoIterator<Item = P>,
        forward_limit: i32,
    ) -> Result<bool, ClientError> {
        client.add_chat_members(self.id, users, forward_limit).await
    }

    /// pyrofork `Chat.mark_unread`.
    pub async fn mark_unread(&self, client: &Client) -> Result<bool, ClientError> {
        client.mark_chat_unread(self.id).await
    }

    /// pyrofork `Chat.set_protected_content`.
    pub async fn set_protected_content(
        &self,
        client: &Client,
        enabled: bool,
    ) -> Result<bool, ClientError> {
        client.set_chat_protected_content(self.id, enabled).await
    }

    /// pyrofork `Chat.unpin_all_messages`.
    pub async fn unpin_all_messages(&self, client: &Client) -> Result<i32, ClientError> {
        client.unpin_all_chat_messages(self.id, None).await
    }
}

/// pyrofork `Link.format`: Markdown for its Markdown style, else HTML, the
/// text escaped as HTML.
fn link(url: &str, text: &str, style: ParseMode) -> String {
    let text = text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;");
    match style {
        ParseMode::Markdown => format!("[{text}]({url})"),
        _ => format!("<a href={url}>{text}</a>"),
    }
}

impl User {
    /// A link to the user with its first name, "Deleted Account" without one,
    /// in this style (pyrofork `User.mention`, in the client's parse mode).
    pub fn mention(&self, style: ParseMode) -> String {
        self.mention_as(
            self.first_name
                .as_deref()
                .filter(|n| !n.is_empty())
                .unwrap_or("Deleted Account"),
            style,
        )
    }

    /// A link to the user with this text (pyrofork `user.mention("text")`).
    pub fn mention_as(&self, text: &str, style: ParseMode) -> String {
        link(&format!("tg://user?id={}", self.id), text, style)
    }

    /// pyrofork `User.archive`.
    pub async fn archive(&self, client: &Client) -> Result<bool, ClientError> {
        client.archive_chats([self.id]).await
    }

    /// pyrofork `User.unarchive`.
    pub async fn unarchive(&self, client: &Client) -> Result<bool, ClientError> {
        client.unarchive_chats([self.id]).await
    }

    /// pyrofork `User.block`.
    pub async fn block(&self, client: &Client) -> Result<bool, ClientError> {
        client.block_user(self.id).await
    }

    /// pyrofork `User.unblock`.
    pub async fn unblock(&self, client: &Client) -> Result<bool, ClientError> {
        client.unblock_user(self.id).await
    }

    /// pyrofork `User.get_common_chats`.
    pub async fn get_common_chats(&self, client: &Client) -> Result<Vec<Chat>, ClientError> {
        client.get_common_chats(self.id).await
    }
}

impl Gift {
    /// The message of a received gift, which its methods act on.
    fn received(&self) -> Result<i32, ClientError> {
        self.message_id.ok_or(ClientError::InvalidArgument(
            "only a received gift has a message",
        ))
    }

    /// pyrofork `Gift.show`.
    pub async fn show(&self, client: &Client) -> Result<bool, ClientError> {
        client.show_gift(self.received()?).await
    }

    /// pyrofork `Gift.hide`.
    pub async fn hide(&self, client: &Client) -> Result<bool, ClientError> {
        client.hide_gift(self.received()?).await
    }

    /// pyrofork `Gift.convert`.
    pub async fn convert(&self, client: &Client) -> Result<bool, ClientError> {
        client.convert_gift(self.received()?).await
    }

    /// pyrofork `Gift.upgrade`.
    pub async fn upgrade(&self, client: &Client) -> Result<bool, ClientError> {
        client.upgrade_gift(self.received()?, false).await
    }

    /// pyrofork `Gift.transfer`.
    pub async fn transfer(
        &self,
        client: &Client,
        to_chat: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        client.transfer_gift(self.received()?, to_chat).await
    }

    /// Wears the gift as the account's emoji status (pyrofork `Gift.wear`).
    pub async fn wear(&self, client: &Client) -> Result<bool, ClientError> {
        client
            .set_emoji_status(Some(&EmojiStatus {
                gift_id: Some(self.id),
                ..EmojiStatus::default()
            }))
            .await
    }
}

impl InlineQuery {
    /// pyrofork `InlineQuery.answer`.
    pub async fn answer(
        &self,
        client: &Client,
        results: Vec<InlineQueryResult>,
        options: AnswerInlineQueryOptions,
    ) -> Result<bool, ClientError> {
        client.answer_inline_query(self.id, results, options).await
    }
}

/// What an edit of a callback query's message gives (pyrofork: the message,
/// `True` for an inline message, or the ephemeral message).
#[derive(Debug, Clone, PartialEq)]
pub enum CallbackEdit {
    /// The edited message (none when Telegram gave none back).
    Message(Option<Box<Message>>),
    /// An inline message: Telegram's answer.
    Inline(bool),
    /// The edited ephemeral message.
    Ephemeral(Option<Box<EphemeralMessage>>),
}

/// Options of [`CallbackQuery::edit_message_text`] and
/// [`CallbackQuery::edit_message_caption`].
#[derive(Debug, Clone, Default)]
pub struct CallbackEditOptions {
    /// Parse mode of the text.
    pub parse_mode: Option<ParseMode>,
    /// No link preview (texts).
    pub disable_web_page_preview: bool,
    /// The new inline keyboard.
    pub reply_markup: Option<InlineKeyboardMarkup>,
}

impl CallbackQuery {
    /// The chat and id of the query's message, and its business connection.
    fn bound_message(&self) -> Result<(i64, i32, Option<String>), ClientError> {
        let message = self.message.as_deref().ok_or(ClientError::InvalidArgument(
            "the callback query has no message",
        ))?;
        let chat = message.chat.as_ref().ok_or(ClientError::InvalidArgument(
            "the message of the callback query has no chat",
        ))?;
        Ok((chat.id, message.id, message.business_connection_id.clone()))
    }

    /// pyrofork `CallbackQuery.answer` (its `cache_time` default 0).
    pub async fn answer(
        &self,
        client: &Client,
        options: AnswerCallbackOptions,
    ) -> Result<bool, ClientError> {
        client.answer_callback_query(self.id, options).await
    }

    /// Edits the text of the query's message: its ephemeral message, its
    /// inline message, or its message with the message's business connection
    /// (pyrofork `CallbackQuery.edit_message_text`, which takes no other).
    pub async fn edit_message_text(
        &self,
        client: &Client,
        text: &str,
        options: CallbackEditOptions,
    ) -> Result<CallbackEdit, ClientError> {
        if let Some(ephemeral) = &self.ephemeral_message {
            return ephemeral
                .edit(
                    client,
                    EditEphemeralMessageOptions {
                        text: Some(text.to_string()),
                        parse_mode: options.parse_mode,
                        reply_markup: options.reply_markup,
                        ..EditEphemeralMessageOptions::default()
                    },
                )
                .await
                .map(|m| CallbackEdit::Ephemeral(m.map(Box::new)));
        }
        let send = |business_connection_id| SendOptions {
            parse_mode: options.parse_mode,
            disable_web_page_preview: options.disable_web_page_preview,
            reply_markup: options
                .reply_markup
                .clone()
                .map(ReplyMarkup::InlineKeyboard),
            business_connection_id,
            ..SendOptions::default()
        };
        if let Some(inline) = &self.inline_message_id {
            return client
                .edit_inline_text(inline, text, send(None))
                .await
                .map(CallbackEdit::Inline);
        }
        let (chat, message_id, business) = self.bound_message()?;
        client
            .edit_message_text(chat, message_id, text, send(business))
            .await
            .map(|m| CallbackEdit::Message(Some(Box::new(m))))
    }

    /// Edits the caption of the query's message (pyrofork
    /// `CallbackQuery.edit_message_caption`: its `edit_message_text`, with
    /// link previews).
    pub async fn edit_message_caption(
        &self,
        client: &Client,
        caption: &str,
        options: CallbackEditOptions,
    ) -> Result<CallbackEdit, ClientError> {
        self.edit_message_text(
            client,
            caption,
            CallbackEditOptions {
                disable_web_page_preview: false,
                ..options
            },
        )
        .await
    }

    /// Edits the media of the query's message (pyrofork
    /// `CallbackQuery.edit_message_media`): the message's business
    /// connection by default.
    pub async fn edit_message_media(
        &self,
        client: &Client,
        media: impl Into<InputMedia>,
        reply_markup: Option<InlineKeyboardMarkup>,
        business_connection_id: Option<&str>,
    ) -> Result<CallbackEdit, ClientError> {
        let media = media.into();
        if let Some(ephemeral) = &self.ephemeral_message {
            return ephemeral
                .edit(
                    client,
                    EditEphemeralMessageOptions {
                        media: Some(media),
                        reply_markup,
                        ..EditEphemeralMessageOptions::default()
                    },
                )
                .await
                .map(|m| CallbackEdit::Ephemeral(m.map(Box::new)));
        }
        if let Some(inline) = &self.inline_message_id {
            return client
                .edit_inline_media(inline, media, reply_markup)
                .await
                .map(CallbackEdit::Inline);
        }
        let (chat, message_id, business) = self.bound_message()?;
        client
            .edit_message_media(
                chat,
                message_id,
                media,
                EditMessageMediaOptions {
                    reply_markup,
                    business_connection_id: business_connection_id.map(str::to_string).or(business),
                    ..EditMessageMediaOptions::default()
                },
            )
            .await
            .map(|m| CallbackEdit::Message(Some(Box::new(m))))
    }

    /// Edits the keyboard of the query's message (pyrofork
    /// `CallbackQuery.edit_message_reply_markup`): the message's business
    /// connection by default.
    pub async fn edit_message_reply_markup(
        &self,
        client: &Client,
        reply_markup: Option<InlineKeyboardMarkup>,
        business_connection_id: Option<&str>,
    ) -> Result<CallbackEdit, ClientError> {
        if let Some(ephemeral) = &self.ephemeral_message {
            return ephemeral
                .edit(
                    client,
                    EditEphemeralMessageOptions {
                        reply_markup,
                        ..EditEphemeralMessageOptions::default()
                    },
                )
                .await
                .map(|m| CallbackEdit::Ephemeral(m.map(Box::new)));
        }
        if let Some(inline) = &self.inline_message_id {
            return client
                .edit_inline_reply_markup(inline, reply_markup)
                .await
                .map(CallbackEdit::Inline);
        }
        let (chat, message_id, business) = self.bound_message()?;
        let business = business_connection_id.map(str::to_string).or(business);
        client
            .edit_message_reply_markup(chat, message_id, reply_markup, business.as_deref())
            .await
            .map(|m| CallbackEdit::Message(m.map(Box::new)))
    }
}
