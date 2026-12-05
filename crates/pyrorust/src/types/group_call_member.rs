//! A member of a group call (pyrofork
//! `types/user_and_chats/group_call_member.py`).

use std::collections::HashMap;

use pyrorust_tl::enums;

use crate::types::Chat;
use crate::utils::raw_peer_id;

/// A member of a group call (pyrofork `GroupCallMember`).
#[derive(Debug, Clone, PartialEq)]
pub struct GroupCallMember {
    /// The user or chat, with its "about" text as `bio`.
    pub chat: Chat,
    /// When it joined (unix time).
    pub date: i32,
    /// When it was last active.
    pub active_date: Option<i32>,
    /// Its volume (1 to 20000; 10000 is 100%).
    pub volume: Option<i32>,
    /// It can unmute itself.
    pub can_self_unmute: bool,
    /// It is muted.
    pub is_muted: bool,
    /// It left.
    pub is_left: bool,
    /// It just joined.
    pub is_just_joined: bool,
    /// The user muted it for themselves.
    pub is_muted_by_you: bool,
    /// An admin set its volume.
    pub is_volume_by_admin: bool,
    /// It is the user.
    pub is_self: bool,
    /// It joined with video.
    pub is_video_joined: bool,
    /// It raised its hand.
    pub is_hand_raised: bool,
    /// Its video is on.
    pub is_video_enabled: bool,
    /// It shares its screen.
    pub is_screen_sharing_enabled: bool,
}

impl GroupCallMember {
    /// pyrofork `GroupCallMember._parse`; `None` when the answer lacks
    /// the member's user or chat (pyrofork: a KeyError).
    pub fn from_raw(
        member: &enums::GroupCallParticipant,
        users: &HashMap<i64, &enums::User>,
        chats: &HashMap<i64, &enums::Chat>,
    ) -> Option<GroupCallMember> {
        let enums::GroupCallParticipant::GroupCallParticipant(m) = member;
        let id = raw_peer_id(&m.peer);
        let mut chat = match &m.peer {
            enums::Peer::PeerUser(_) => Chat::from_raw_user(users.get(&id)?)?,
            _ => Chat::from_raw(chats.get(&id)?)?,
        };
        chat.bio = m.about.clone();
        Some(GroupCallMember {
            chat,
            date: m.date,
            active_date: m.active_date,
            volume: m.volume,
            can_self_unmute: m.can_self_unmute,
            is_muted: m.muted,
            is_left: m.left,
            is_just_joined: m.just_joined,
            is_muted_by_you: m.muted_by_you,
            is_volume_by_admin: m.volume_by_admin,
            is_self: m.is_self,
            is_video_joined: m.video_joined,
            is_hand_raised: m.raise_hand_rating.is_some_and(|r| r != 0),
            is_video_enabled: m.video.is_some(),
            is_screen_sharing_enabled: m.presentation.is_some(),
        })
    }
}
