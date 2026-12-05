//! Communities (pyrofork `types/user_and_chats/community_chat_request.py`
//! and `community_member_chats.py`).

use std::collections::HashMap;

use pyrorust_tl::enums;

use crate::client::{raw_chat_id, user_id};
use crate::types::{Chat, User};

/// A chat's request to join a community (pyrofork
/// `CommunityChatRequest`).
#[derive(Debug, Clone, PartialEq)]
pub struct CommunityChatRequest {
    /// The chat.
    pub chat: Chat,
    /// Who asked.
    pub requested_by: Option<User>,
    /// When (unix time).
    pub date: i32,
    /// Whether the chat would be hidden in the community.
    pub is_hidden: bool,
}

impl CommunityChatRequest {
    /// pyrofork `CommunityChatRequest._parse`: `None` when the answer
    /// lacks the chat.
    pub fn from_raw(
        request: &enums::CommunityPeerRequest,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Option<CommunityChatRequest> {
        let enums::CommunityPeerRequest::CommunityPeerRequest(r) = request;
        Some(CommunityChatRequest {
            chat: Chat::from_peer(&r.peer, users, chats)?,
            requested_by: users.get(&r.requested_by).and_then(User::from_raw),
            date: r.date,
            is_hidden: !r.visible,
        })
    }
}

/// The chats of a community a user owns and has joined (pyrofork
/// `CommunityMemberChats`).
#[derive(Debug, Clone, PartialEq)]
pub struct CommunityMemberChats {
    /// The chats the user made.
    pub owned_chats: Vec<Chat>,
    /// The chats the user joined.
    pub joined_chats: Vec<Chat>,
}

impl CommunityMemberChats {
    /// pyrofork `CommunityMemberChats._parse`: the chats the answer has,
    /// in its order.
    pub fn from_raw(r: &enums::communities::ParticipantJoinedChats) -> CommunityMemberChats {
        let enums::communities::ParticipantJoinedChats::ParticipantJoinedChats(r) = r;
        let chats: HashMap<i64, &enums::Chat> = r
            .chats
            .iter()
            .filter_map(|c| Some((raw_chat_id(c)?, c)))
            .collect();
        let parse = |ids: &[i64]| -> Vec<Chat> {
            ids.iter()
                .filter_map(|id| chats.get(id).and_then(|c| Chat::from_raw(c)))
                .collect()
        };
        CommunityMemberChats {
            owned_chats: parse(&r.creator_chat_ids),
            joined_chats: parse(&r.joined_chat_ids),
        }
    }
}

/// The users and chats of an answer, by id.
pub(crate) fn peers(
    users: &[enums::User],
    chats: &[enums::Chat],
) -> (HashMap<i64, enums::User>, HashMap<i64, enums::Chat>) {
    (
        users.iter().map(|u| (user_id(u), u.clone())).collect(),
        chats
            .iter()
            .filter_map(|c| Some((raw_chat_id(c)?, c.clone())))
            .collect(),
    )
}
