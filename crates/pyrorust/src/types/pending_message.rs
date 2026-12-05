//! Message drafts streamed to the bot (pyrofork `PendingMessage` and
//! `MessageDraftStopped`, of updateUserTyping, D145).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{Chat, ChatType, MessageEntity, RichMessage};

/// The private chat of a user, or one with only its id when the user
/// didn't come along or was deleted (pyrofork `PendingMessage._parse_chat`).
fn chat_of(user_id: i64, users: &HashMap<i64, enums::User>) -> Chat {
    users
        .get(&user_id)
        .and_then(Chat::from_raw_user)
        .unwrap_or_else(|| Chat::new(user_id, ChatType::Private))
}

/// A message a user is writing to the bot, as it goes (pyrofork
/// `PendingMessage`).
#[derive(Debug, Clone, PartialEq)]
pub struct PendingMessage {
    /// The chat with the user.
    pub chat: Chat,
    /// The draft's id.
    pub draft_id: i64,
    /// Its text so far (empty for a rich message).
    pub text: String,
    /// The entities of the text (`None` without any).
    pub entities: Option<Vec<MessageEntity>>,
    /// The thread of the message.
    pub message_thread_id: Option<i32>,
    /// The user may stop it.
    pub can_stop: bool,
    /// It is kept when stopped.
    pub keep_on_stop: bool,
    /// The rich message so far, for drafts of rich messages.
    pub rich_message: Option<RichMessage>,
}

impl PendingMessage {
    /// pyrofork `PendingMessage._parse`: `None` for actions other than
    /// drafts of texts and rich messages.
    pub fn from_raw(
        update: &types::UpdateUserTyping,
        users: &HashMap<i64, enums::User>,
    ) -> Option<PendingMessage> {
        let message = |draft_id, can_stop, keep_on_stop| PendingMessage {
            chat: chat_of(update.user_id, users),
            draft_id,
            text: String::new(),
            entities: None,
            message_thread_id: update.top_msg_id,
            can_stop,
            keep_on_stop,
            rich_message: None,
        };
        match &update.action {
            enums::SendMessageAction::SendMessageRichMessageDraftAction(a) => {
                Some(PendingMessage {
                    rich_message: Some(RichMessage::from_raw(&a.rich_message)),
                    ..message(a.random_id, a.can_stop, a.keep_on_stop)
                })
            }
            enums::SendMessageAction::SendMessageTextDraftAction(a) => {
                let enums::TextWithEntities::TextWithEntities(t) = &a.text;
                let entities: Vec<MessageEntity> =
                    t.entities.iter().map(MessageEntity::from_raw).collect();
                Some(PendingMessage {
                    text: t.text.clone(),
                    entities: Some(entities).filter(|e| !e.is_empty()),
                    ..message(a.random_id, a.can_stop, a.keep_on_stop)
                })
            }
            _ => None,
        }
    }
}

/// A user stopped a draft (pyrofork `MessageDraftStopped`).
#[derive(Debug, Clone, PartialEq)]
pub struct MessageDraftStopped {
    /// The chat with the user.
    pub chat: Chat,
    /// The draft's id.
    pub draft_id: i64,
    /// The thread of the message.
    pub message_thread_id: Option<i32>,
}

impl MessageDraftStopped {
    /// pyrofork `MessageDraftStopped._parse`: `None` for other actions and
    /// for a draft id of 0 (TDLib takes it as a cancelled chat action).
    pub fn from_raw(
        update: &types::UpdateUserTyping,
        users: &HashMap<i64, enums::User>,
    ) -> Option<MessageDraftStopped> {
        match &update.action {
            enums::SendMessageAction::SendMessageStopDraftAction(a) if a.random_id != 0 => {
                Some(MessageDraftStopped {
                    chat: chat_of(update.user_id, users),
                    draft_id: a.random_id,
                    message_thread_id: update.top_msg_id,
                })
            }
            _ => None,
        }
    }
}
