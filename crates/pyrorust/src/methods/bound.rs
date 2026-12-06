//! Bound methods of chats, users, gifts and queries: shortcuts that give the client's methods the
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
    /// The names of a user, or the title: none without either.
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

    /// Moves the chat to the archive.
    pub async fn archive(&self, client: &Client) -> Result<bool, ClientError> {
        client.archive_chats([self.id]).await
    }

    /// Moves the chat out of the archive.
    pub async fn unarchive(&self, client: &Client) -> Result<bool, ClientError> {
        client.unarchive_chats([self.id]).await
    }

    /// Changes the title of the chat.
    pub async fn set_title(&self, client: &Client, title: &str) -> Result<bool, ClientError> {
        client.set_chat_title(self.id, title).await
    }

    /// Changes the description of the chat.
    pub async fn set_description(
        &self,
        client: &Client,
        description: &str,
    ) -> Result<bool, ClientError> {
        client.set_chat_description(self.id, description).await
    }

    /// Sets the photo of the chat.
    pub async fn set_photo(
        &self,
        client: &Client,
        options: SetChatPhotoOptions,
    ) -> Result<Option<Message>, ClientError> {
        client.set_chat_photo(self.id, options).await
    }

    /// Bans a member (`until_date` 0: forever).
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

    /// Lifts a user's ban in the chat.
    pub async fn unban_member(
        &self,
        client: &Client,
        user: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        client.unban_chat_member(self.id, user).await
    }

    /// Restricts a member (`until_date` 0: forever).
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

    /// Promotes a member (`title` `""`: none).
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

    /// Joins the chat: by its username, else its id.
    pub async fn join(&self, client: &Client) -> Result<Chat, ClientError> {
        match &self.username {
            Some(username) if !username.is_empty() => client.join_chat(username.as_str()).await,
            _ => client.join_chat(self.id).await,
        }
    }

    /// Leaves the chat.
    pub async fn leave(&self, client: &Client) -> Result<(), ClientError> {
        client.leave_chat(self.id, false).await
    }

    /// A new primary invite link of the chat.
    pub async fn export_invite_link(&self, client: &Client) -> Result<String, ClientError> {
        client.export_chat_invite_link(self.id).await
    }

    /// A member of the chat.
    pub async fn get_member(
        &self,
        client: &Client,
        user: impl Into<PeerRef>,
    ) -> Result<ChatMember, ClientError> {
        client.get_chat_member(self.id, user).await
    }

    /// The members of the chat.
    pub async fn get_members(
        &self,
        client: &Client,
        options: GetChatMembersOptions,
    ) -> Result<Vec<ChatMember>, ClientError> {
        client.get_chat_members(self.id, options).await
    }

    /// Adds members (`forward_limit` 100 by default).
    pub async fn add_members<P: Into<PeerRef>>(
        &self,
        client: &Client,
        users: impl IntoIterator<Item = P>,
        forward_limit: i32,
    ) -> Result<bool, ClientError> {
        client.add_chat_members(self.id, users, forward_limit).await
    }

    /// Marks the chat unread.
    pub async fn mark_unread(&self, client: &Client) -> Result<bool, ClientError> {
        client.mark_chat_unread(self.id).await
    }

    /// Turns content protection of the chat on or off.
    pub async fn set_protected_content(
        &self,
        client: &Client,
        enabled: bool,
    ) -> Result<bool, ClientError> {
        client.set_chat_protected_content(self.id, enabled).await
    }

    /// Unpins every message of the chat.
    pub async fn unpin_all_messages(&self, client: &Client) -> Result<i32, ClientError> {
        client.unpin_all_chat_messages(self.id, None).await
    }
}

/// Markdown for its Markdown style, else HTML, the text escaped as HTML.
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
    /// A link to the user with its first name, "Deleted Account" without one, in this style (in the
    /// client's parse mode).
    pub fn mention(&self, style: ParseMode) -> String {
        self.mention_as(
            self.first_name
                .as_deref()
                .filter(|n| !n.is_empty())
                .unwrap_or("Deleted Account"),
            style,
        )
    }

    /// A link to the user with this text.
    pub fn mention_as(&self, text: &str, style: ParseMode) -> String {
        link(&format!("tg://user?id={}", self.id), text, style)
    }

    /// Moves the user's chat to the archive.
    pub async fn archive(&self, client: &Client) -> Result<bool, ClientError> {
        client.archive_chats([self.id]).await
    }

    /// Moves the user's chat out of the archive.
    pub async fn unarchive(&self, client: &Client) -> Result<bool, ClientError> {
        client.unarchive_chats([self.id]).await
    }

    /// Blocks the user.
    pub async fn block(&self, client: &Client) -> Result<bool, ClientError> {
        client.block_user(self.id).await
    }

    /// Unblocks the user.
    pub async fn unblock(&self, client: &Client) -> Result<bool, ClientError> {
        client.unblock_user(self.id).await
    }

    /// The chats in common with the user.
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

    /// Shows the gift on the profile.
    pub async fn show(&self, client: &Client) -> Result<bool, ClientError> {
        client.show_gift(self.received()?).await
    }

    /// Hides the gift from the profile.
    pub async fn hide(&self, client: &Client) -> Result<bool, ClientError> {
        client.hide_gift(self.received()?).await
    }

    /// Converts the gift to Stars.
    pub async fn convert(&self, client: &Client) -> Result<bool, ClientError> {
        client.convert_gift(self.received()?).await
    }

    /// Upgrades the gift.
    pub async fn upgrade(&self, client: &Client) -> Result<bool, ClientError> {
        client.upgrade_gift(self.received()?, false).await
    }

    /// Gives the upgraded gift to a user.
    pub async fn transfer(
        &self,
        client: &Client,
        to_chat: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        client.transfer_gift(self.received()?, to_chat).await
    }

    /// Wears the gift as the account's emoji status.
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
    /// Answers the inline query.
    pub async fn answer(
        &self,
        client: &Client,
        results: Vec<InlineQueryResult>,
        options: AnswerInlineQueryOptions,
    ) -> Result<bool, ClientError> {
        client.answer_inline_query(self.id, results, options).await
    }
}

/// What an edit of a callback query's message gives (the message, `True` for an inline message, or
/// the ephemeral message).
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

    /// Answers the query (`cache_time` 0 by default).
    pub async fn answer(
        &self,
        client: &Client,
        options: AnswerCallbackOptions,
    ) -> Result<bool, ClientError> {
        client.answer_callback_query(self.id, options).await
    }

    /// Edits the text of the query's message: its ephemeral message, its inline message, or its
    /// message with the message's business connection (which takes no other).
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

    /// Edits the caption of the query's message (its `edit_message_text`, with link previews).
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

    /// Edits the media of the query's message: the message's business connection by default.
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

    /// Edits the keyboard of the query's message: the message's business connection by default.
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
