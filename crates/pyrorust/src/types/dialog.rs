//! Dialogs (pyrofork `types.Dialog` and `types.DraftMessage`).

use pyrorust_tl::{enums, types};

use crate::types::{Chat, Message, MessageEntity, RichMessage};

/// A message draft (pyrofork `DraftMessage`).
#[derive(Debug, Clone, PartialEq)]
pub struct DraftMessage {
    /// When the draft was saved (unix time).
    pub date: i32,
    /// The text of the draft.
    pub text: Option<String>,
    /// The entities of the text.
    pub entities: Vec<MessageEntity>,
    /// The message the draft replies to.
    pub reply_to_message_id: Option<i32>,
    /// The forum topic of the draft.
    pub message_thread_id: Option<i32>,
    /// Whether link previews are disabled.
    pub disable_web_page_preview: bool,
    /// Whether the link preview is shown above the text.
    pub invert_media: bool,
    /// The effect of the message once sent.
    pub effect_id: Option<i64>,
    /// The rich message of a rich message draft.
    pub rich_message: Option<Box<RichMessage>>,
}

impl DraftMessage {
    /// pyrofork `DraftMessage._parse`: `None` for an empty draft.
    pub fn from_raw(draft: &enums::DraftMessage) -> Option<DraftMessage> {
        let enums::DraftMessage::DraftMessage(d) = draft else {
            return None;
        };
        let reply_to = match &d.reply_to {
            Some(enums::InputReplyTo::InputReplyToMessage(r)) => Some(r),
            _ => None,
        };
        Some(DraftMessage {
            date: d.date,
            text: Some(d.message.clone()).filter(|t| !t.is_empty()),
            entities: d
                .entities
                .iter()
                .flatten()
                .map(MessageEntity::from_raw)
                .collect(),
            reply_to_message_id: reply_to.map(|r| r.reply_to_msg_id),
            message_thread_id: reply_to.and_then(|r| r.top_msg_id),
            disable_web_page_preview: d.no_webpage,
            invert_media: d.invert_media,
            effect_id: d.effect,
            rich_message: d
                .rich_message
                .as_ref()
                .map(|r| Box::new(RichMessage::from_raw(r))),
        })
    }
}

/// A chat in the account's chat list (pyrofork `Dialog`).
#[derive(Debug, Clone, PartialEq)]
pub struct Dialog {
    /// The chat.
    pub chat: Chat,
    /// Its last message; `None` when it has none, or it didn't come along.
    pub top_message: Option<Box<Message>>,
    /// How many messages are unread.
    pub unread_messages_count: i32,
    /// How many unread messages mention the account.
    pub unread_mentions_count: i32,
    /// Whether the chat is marked as unread.
    pub unread_mark: bool,
    /// Whether the chat is pinned.
    pub is_pinned: bool,
    /// How many polls have votes the account didn't see yet.
    pub unread_poll_votes_count: i32,
    /// The draft of the chat.
    pub draft: Option<DraftMessage>,
}

impl Dialog {
    /// pyrofork `Dialog._parse`, with its chat and last message parsed
    /// (pyrofork lists dialogs, not the folder of archived chats).
    pub fn from_raw(dialog: &types::Dialog, chat: Chat, top_message: Option<Message>) -> Dialog {
        Dialog {
            chat,
            top_message: top_message.map(Box::new),
            unread_messages_count: dialog.unread_count,
            unread_mentions_count: dialog.unread_mentions_count,
            unread_mark: dialog.unread_mark,
            is_pinned: dialog.pinned,
            unread_poll_votes_count: dialog.unread_poll_votes_count,
            draft: dialog.draft.as_ref().and_then(DraftMessage::from_raw),
        }
    }
}
