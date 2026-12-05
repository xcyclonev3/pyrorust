//! Updates of the decisions of guard bots and of subscriptions to bots
//! (pyrofork `ChatJoinResult` and `UserSubscriptionUpdated`, D144).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{Chat, ChatJoinResultType, User};

/// The decision of a guard bot about joining a chat (pyrofork
/// `ChatJoinResult`, of updateJoinChatWebViewDecision): it follows a
/// [`crate::ClientError::GuardBotApprovalRequired`] of `join_chat`.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatJoinResult {
    /// The chat the user asked to join.
    pub chat: Chat,
    /// The id of the join request.
    pub query_id: i64,
    /// The decision.
    pub r#type: ChatJoinResultType,
    /// The URL of the Web App to open, for [`ChatJoinResultType::WebApp`].
    pub url: Option<String>,
}

impl ChatJoinResult {
    /// pyrofork `ChatJoinResult._parse`: the chat, or one with only its id
    /// when it didn't come along.
    pub fn from_raw(
        update: &types::UpdateJoinChatWebViewDecision,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> ChatJoinResult {
        let (r#type, url) = match &update.result {
            enums::JoinChatBotResult::JoinChatBotResultApproved => {
                (ChatJoinResultType::Approved, None)
            }
            enums::JoinChatBotResult::JoinChatBotResultDeclined => {
                (ChatJoinResultType::Declined, None)
            }
            enums::JoinChatBotResult::JoinChatBotResultQueued => (ChatJoinResultType::Queued, None),
            enums::JoinChatBotResult::JoinChatBotResultWebView(w) => {
                (ChatJoinResultType::WebApp, Some(w.url.clone()))
            }
        };
        ChatJoinResult {
            chat: Chat::from_peer(&update.peer, users, chats)
                .unwrap_or_else(|| Chat::minimal(&update.peer)),
            query_id: update.query_id,
            r#type,
            url,
        }
    }
}

/// A user's subscription to the bot changed (pyrofork
/// `UserSubscriptionUpdated`, of updateBotStarsSubscription): exactly one of
/// `is_canceled`, `is_restored` and `is_payment_failed` is true.
#[derive(Debug, Clone, PartialEq)]
pub struct UserSubscriptionUpdated {
    /// The subscribed user (one with only its id when it didn't come along
    /// or was deleted).
    pub user: User,
    /// The payload of the subscription's invoice (pyrofork: text when it is
    /// UTF-8; see [`Self::payload_str`]).
    pub payload: Vec<u8>,
    /// The subscription was canceled.
    pub is_canceled: bool,
    /// The subscription was restored.
    pub is_restored: bool,
    /// The payment for the subscription failed.
    pub is_payment_failed: bool,
}

impl UserSubscriptionUpdated {
    /// pyrofork `UserSubscriptionUpdated._parse`.
    pub fn from_raw(
        update: &types::UpdateBotStarsSubscription,
        users: &HashMap<i64, enums::User>,
    ) -> UserSubscriptionUpdated {
        UserSubscriptionUpdated {
            user: users
                .get(&update.user_id)
                .and_then(User::from_raw)
                .unwrap_or_else(|| User {
                    id: update.user_id,
                    ..User::default()
                }),
            payload: update.payload.clone(),
            is_canceled: update.canceled,
            is_restored: update.restored,
            is_payment_failed: update.payment_failed,
        }
    }

    /// The payload as text, when it is UTF-8 (pyrofork decodes it when it
    /// can).
    pub fn payload_str(&self) -> Option<&str> {
        std::str::from_utf8(&self.payload).ok()
    }
}
