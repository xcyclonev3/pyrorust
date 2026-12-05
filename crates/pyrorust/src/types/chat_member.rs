//! Chat members and their changes (pyrofork `types.ChatMember`,
//! `ChatPermissions`, `ChatInviteLink`, `ChatJoiner`,
//! `ChatAdminWithInviteLinks`, `ChatMemberUpdated` and `ChatJoinRequest`).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{Chat, ChatPrivileges, ChatType, User};
use crate::utils::{get_channel_id, raw_peer_id};

/// pyrofork `utils.timestamp_to_datetime`: no time for 0.
fn time(ts: Option<i32>) -> Option<i32> {
    ts.filter(|t| *t != 0)
}

/// The user of an id: the one that came along, or one with only its id
/// (pyrofork `User._parse_id`).
fn user_of(users: &HashMap<i64, enums::User>, id: i64) -> User {
    users
        .get(&id)
        .and_then(User::from_raw)
        .unwrap_or_else(|| User {
            id,
            ..User::default()
        })
}

/// A chat by raw id (pyrofork `Chat._parse_chat(client, chats[id])`); a chat
/// with only its id when it didn't come along (pyrofork fails, D67).
fn chat_of(chats: &HashMap<i64, enums::Chat>, raw_id: i64, channel: bool) -> Chat {
    chats
        .get(&raw_id)
        .and_then(Chat::from_raw)
        .unwrap_or_else(|| {
            if channel {
                bare_chat(get_channel_id(raw_id), ChatType::Supergroup)
            } else {
                bare_chat(-raw_id, ChatType::Group)
            }
        })
}

/// A chat with only its id and kind.
fn bare_chat(id: i64, kind: ChatType) -> Chat {
    Chat::new(id, kind)
}

/// A member's status (pyrofork `enums.ChatMemberStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatMemberStatus {
    /// The creator.
    Owner,
    /// An administrator.
    Administrator,
    /// A member.
    Member,
    /// A member with restrictions.
    Restricted,
    /// Not a member any more.
    Left,
    /// Banned.
    Banned,
}

/// What members may do (pyrofork `ChatPermissions`, parsed from the rights
/// Telegram denies).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(missing_docs)]
pub struct ChatPermissions {
    /// `Some(true)` when everything is allowed, `Some(false)` when nothing is.
    pub all_perms: Option<bool>,
    pub can_send_messages: bool,
    pub can_send_media_messages: bool,
    pub can_add_web_page_previews: bool,
    pub can_send_polls: bool,
    pub can_change_info: bool,
    pub can_invite_users: bool,
    pub can_pin_messages: bool,
    pub can_manage_topics: bool,
    pub can_send_audios: bool,
    pub can_send_docs: bool,
    pub can_send_games: bool,
    pub can_send_gifs: bool,
    pub can_send_inline: bool,
    pub can_send_photos: bool,
    pub can_send_plain: bool,
    pub can_send_roundvideos: bool,
    pub can_send_stickers: bool,
    pub can_send_videos: bool,
    pub can_send_voices: bool,
    pub can_react_to_messages: bool,
    pub can_edit_tag: bool,
    pub can_edit_chat_list: bool,
}

impl ChatPermissions {
    /// pyrofork `ChatPermissions._parse`.
    pub fn from_raw(denied: &enums::ChatBannedRights) -> ChatPermissions {
        let enums::ChatBannedRights::ChatBannedRights(d) = denied;
        // The rights pyrofork's all_perms looks at (not manage_topics nor
        // manage_linked_peers).
        let counted = [
            d.send_messages,
            d.send_media,
            d.embed_links,
            d.send_polls,
            d.change_info,
            d.invite_users,
            d.pin_messages,
            d.send_audios,
            d.send_docs,
            d.send_games,
            d.send_gifs,
            d.send_inline,
            d.send_photos,
            d.send_plain,
            d.send_roundvideos,
            d.send_stickers,
            d.send_videos,
            d.send_voices,
            d.send_reactions,
            d.edit_rank,
        ];
        let all_perms = if counted.iter().all(|x| *x) {
            Some(false)
        } else if counted.iter().all(|x| !*x) {
            Some(true)
        } else {
            None
        };
        ChatPermissions {
            all_perms,
            can_send_messages: !d.send_messages,
            can_send_media_messages: !d.send_media,
            can_add_web_page_previews: !d.embed_links,
            can_send_polls: !d.send_polls,
            can_change_info: !d.change_info,
            can_invite_users: !d.invite_users,
            can_pin_messages: !d.pin_messages,
            can_manage_topics: !d.manage_topics,
            can_send_audios: !d.send_audios,
            can_send_docs: !d.send_docs,
            can_send_games: !d.send_games,
            can_send_gifs: !d.send_gifs,
            can_send_inline: !d.send_inline,
            can_send_photos: !d.send_photos,
            can_send_plain: !d.send_plain,
            can_send_roundvideos: !d.send_roundvideos,
            can_send_stickers: !d.send_stickers,
            can_send_videos: !d.send_videos,
            can_send_voices: !d.send_voices,
            can_react_to_messages: !d.send_reactions,
            can_edit_tag: !d.edit_rank,
            can_edit_chat_list: !d.manage_linked_peers,
        }
    }
}

/// A member of a chat (pyrofork `ChatMember`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChatMember {
    /// Its status.
    pub status: ChatMemberStatus,
    /// The member, for users.
    pub user: Option<User>,
    /// The member, for chats (banned or left channels and groups).
    pub chat: Option<Chat>,
    /// Its title in the chat.
    pub custom_title: Option<String>,
    /// Until when it is restricted or banned (unix time).
    pub until_date: Option<i32>,
    /// When it joined (unix time).
    pub joined_date: Option<i32>,
    /// Who invited it.
    pub invited_by: Option<User>,
    /// Who made it an administrator.
    pub promoted_by: Option<User>,
    /// Who restricted or banned it.
    pub restricted_by: Option<User>,
    /// For restricted members: still a member.
    pub is_member: Option<bool>,
    /// For administrators: the account may edit its rights.
    pub can_be_edited: Option<bool>,
    /// For restricted members: what it may do.
    pub permissions: Option<ChatPermissions>,
    /// For administrators and owners: what it may do.
    pub privileges: Option<ChatPrivileges>,
    /// Until when its subscription is paid (unix time).
    pub subscription_until_date: Option<i32>,
}

impl ChatMember {
    fn new(status: ChatMemberStatus, user: Option<User>) -> ChatMember {
        ChatMember {
            status,
            user,
            chat: None,
            custom_title: None,
            until_date: None,
            joined_date: None,
            invited_by: None,
            promoted_by: None,
            restricted_by: None,
            is_member: None,
            can_be_edited: None,
            permissions: None,
            privileges: None,
            subscription_until_date: None,
        }
    }

    /// pyrofork `ChatMember._parse` of a basic group participant.
    pub fn from_chat_participant(
        member: &enums::ChatParticipant,
        users: &HashMap<i64, enums::User>,
    ) -> ChatMember {
        use enums::ChatParticipant as P;
        let (status, user_id, inviter, date, rank) = match member {
            P::ChatParticipant(m) => (
                ChatMemberStatus::Member,
                m.user_id,
                Some(m.inviter_id),
                Some(m.date),
                &m.rank,
            ),
            P::ChatParticipantAdmin(m) => (
                ChatMemberStatus::Administrator,
                m.user_id,
                Some(m.inviter_id),
                Some(m.date),
                &m.rank,
            ),
            P::ChatParticipantCreator(m) => {
                (ChatMemberStatus::Owner, m.user_id, None, None, &m.rank)
            }
        };
        ChatMember {
            joined_date: time(date),
            invited_by: inviter.map(|id| user_of(users, id)),
            custom_title: rank.clone(),
            ..ChatMember::new(status, Some(user_of(users, user_id)))
        }
    }

    /// The user or the chat of a banned or left participant's peer.
    fn peer_member(
        peer: &enums::Peer,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> (Option<User>, Option<Chat>) {
        let id = raw_peer_id(peer);
        match peer {
            enums::Peer::PeerUser(_) => (Some(user_of(users, id)), None),
            enums::Peer::PeerChat(_) => (None, Some(chat_of(chats, id, false))),
            enums::Peer::PeerChannel(_) => (None, Some(chat_of(chats, id, true))),
        }
    }

    /// pyrofork `ChatMember._parse` of a supergroup or channel participant.
    pub fn from_channel_participant(
        member: &enums::ChannelParticipant,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> ChatMember {
        use enums::ChannelParticipant as P;
        use ChatMemberStatus as S;
        match member {
            P::ChannelParticipant(m) => ChatMember {
                joined_date: time(Some(m.date)),
                subscription_until_date: time(m.subscription_until_date),
                custom_title: m.rank.clone(),
                ..ChatMember::new(S::Member, Some(user_of(users, m.user_id)))
            },
            P::ChannelParticipantSelf(m) => ChatMember {
                joined_date: time(Some(m.date)),
                invited_by: Some(user_of(users, m.inviter_id)),
                subscription_until_date: time(m.subscription_until_date),
                custom_title: m.rank.clone(),
                ..ChatMember::new(S::Member, Some(user_of(users, m.user_id)))
            },
            P::ChannelParticipantAdmin(m) => ChatMember {
                joined_date: time(Some(m.date)),
                promoted_by: Some(user_of(users, m.promoted_by)),
                invited_by: m
                    .inviter_id
                    .filter(|id| *id != 0)
                    .map(|id| user_of(users, id)),
                custom_title: m.rank.clone(),
                can_be_edited: Some(m.can_edit),
                privileges: Some(ChatPrivileges::from_raw(&m.admin_rights)),
                ..ChatMember::new(S::Administrator, Some(user_of(users, m.user_id)))
            },
            P::ChannelParticipantCreator(m) => ChatMember {
                custom_title: m.rank.clone(),
                privileges: Some(ChatPrivileges::from_raw(&m.admin_rights)),
                ..ChatMember::new(S::Owner, Some(user_of(users, m.user_id)))
            },
            P::ChannelParticipantBanned(m) => {
                let (user, chat) = Self::peer_member(&m.peer, users, chats);
                let enums::ChatBannedRights::ChatBannedRights(rights) = &m.banned_rights;
                ChatMember {
                    chat,
                    until_date: time(Some(rights.until_date)),
                    joined_date: time(Some(m.date)),
                    is_member: Some(!m.left),
                    restricted_by: Some(user_of(users, m.kicked_by)),
                    permissions: Some(ChatPermissions::from_raw(&m.banned_rights)),
                    custom_title: m.rank.clone(),
                    ..ChatMember::new(
                        if rights.view_messages {
                            S::Banned
                        } else {
                            S::Restricted
                        },
                        user,
                    )
                }
            }
            P::ChannelParticipantLeft(m) => {
                let (user, chat) = Self::peer_member(&m.peer, users, chats);
                ChatMember {
                    chat,
                    ..ChatMember::new(S::Left, user)
                }
            }
        }
    }
}

/// An invite link of a chat (pyrofork `ChatInviteLink`).
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct ChatInviteLink {
    pub invite_link: String,
    /// When it was made (unix time).
    pub date: Option<i32>,
    pub is_primary: bool,
    pub is_revoked: bool,
    pub creator: Option<User>,
    pub name: Option<String>,
    pub creates_join_request: bool,
    pub start_date: Option<i32>,
    pub expire_date: Option<i32>,
    pub member_limit: Option<i32>,
    pub member_count: Option<i32>,
    pub pending_join_request_count: Option<i32>,
    pub subscription_expired: Option<i32>,
    pub subscription_period: Option<i32>,
    pub subscription_price: Option<i64>,
}

impl ChatInviteLink {
    /// pyrofork `ChatInviteLink._parse`: `None` for anything but a link.
    pub fn from_raw(
        invite: &enums::ExportedChatInvite,
        users: &HashMap<i64, enums::User>,
    ) -> Option<ChatInviteLink> {
        let enums::ExportedChatInvite::ChatInviteExported(i) = invite else {
            return None;
        };
        let pricing = i.subscription_pricing.as_ref().map(|p| {
            let enums::StarsSubscriptionPricing::StarsSubscriptionPricing(p) = p;
            (p.period, p.amount)
        });
        Some(ChatInviteLink {
            invite_link: i.link.clone(),
            date: time(Some(i.date)),
            is_primary: i.permanent,
            is_revoked: i.revoked,
            creator: Some(user_of(users, i.admin_id)),
            name: i.title.clone(),
            creates_join_request: i.request_needed,
            start_date: time(i.start_date),
            expire_date: time(i.expire_date),
            member_limit: i.usage_limit,
            member_count: i.usage,
            pending_join_request_count: i.requested,
            subscription_expired: i.subscription_expired,
            subscription_period: pricing.map(|p| p.0),
            subscription_price: pricing.map(|p| p.1),
        })
    }
}

/// A user who joined by an invite link, or asks to (pyrofork `ChatJoiner`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChatJoiner {
    /// The user.
    pub user: User,
    /// When the user joined or asked (unix time).
    pub date: Option<i32>,
    /// The bio the user asked with.
    pub bio: Option<String>,
    /// Whether the user still waits to be approved.
    pub pending: bool,
    /// The administrator who approved the user.
    pub approved_by: Option<User>,
}

impl ChatJoiner {
    /// pyrofork `ChatJoiner._parse`.
    pub fn from_raw(
        joiner: &enums::ChatInviteImporter,
        users: &HashMap<i64, enums::User>,
    ) -> ChatJoiner {
        let enums::ChatInviteImporter::ChatInviteImporter(j) = joiner;
        ChatJoiner {
            user: user_of(users, j.user_id),
            date: time(Some(j.date)),
            bio: j.about.clone(),
            pending: j.requested,
            approved_by: j
                .approved_by
                .filter(|id| *id != 0)
                .map(|id| user_of(users, id)),
        }
    }
}

/// A user who joined by an invite link (pyrofork `InviteLinkImporter`;
/// no method of pyrofork returns it, see [`ChatJoiner`]).
#[derive(Debug, Clone, PartialEq)]
pub struct InviteLinkImporter {
    /// When the user joined (unix time).
    pub date: i32,
    /// The user (with only its id when it didn't come along, where
    /// pyrofork fails).
    pub user: User,
}

impl InviteLinkImporter {
    /// pyrofork `InviteLinkImporter._parse`: the users of
    /// messages.chatInviteImporters.
    pub fn from_importers(importers: &enums::messages::ChatInviteImporters) -> Vec<Self> {
        let enums::messages::ChatInviteImporters::ChatInviteImporters(r) = importers;
        let users: HashMap<i64, enums::User> = r
            .users
            .iter()
            .filter_map(|u| match u {
                enums::User::User(x) => Some((x.id, u.clone())),
                enums::User::UserEmpty(_) => None,
            })
            .collect();
        r.importers
            .iter()
            .map(
                |enums::ChatInviteImporter::ChatInviteImporter(j)| InviteLinkImporter {
                    date: j.date,
                    user: user_of(&users, j.user_id),
                },
            )
            .collect()
    }
}

/// An administrator and how many invite links it made (pyrofork
/// `ChatAdminWithInviteLinks`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChatAdminWithInviteLinks {
    /// The administrator.
    pub admin: User,
    /// How many of its links work.
    pub chat_invite_links_count: i32,
    /// How many of its links were revoked.
    pub revoked_chat_invite_links_count: i32,
}

impl ChatAdminWithInviteLinks {
    /// pyrofork `ChatAdminWithInviteLinks._parse`.
    pub fn from_raw(
        admin: &enums::ChatAdminWithInvites,
        users: &HashMap<i64, enums::User>,
    ) -> ChatAdminWithInviteLinks {
        let enums::ChatAdminWithInvites::ChatAdminWithInvites(a) = admin;
        ChatAdminWithInviteLinks {
            admin: user_of(users, a.admin_id),
            chat_invite_links_count: a.invites_count,
            revoked_chat_invite_links_count: a.revoked_invites_count,
        }
    }
}

/// A change of a chat member (pyrofork `ChatMemberUpdated`), or of the
/// private chat with a bot that the user stopped or restarted.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatMemberUpdated {
    /// The chat.
    pub chat: Chat,
    /// Who made the change.
    pub from_user: User,
    /// When (unix time).
    pub date: Option<i32>,
    /// The member before.
    pub old_chat_member: Option<ChatMember>,
    /// The member after.
    pub new_chat_member: Option<ChatMember>,
    /// The link the user joined by.
    pub invite_link: Option<ChatInviteLink>,
    /// Joined by a join request the account approved.
    pub via_join_request: Option<bool>,
    /// Joined by a chat folder invite link.
    pub via_chat_folder_invite_link: bool,
}

impl ChatMemberUpdated {
    /// pyrofork `ChatMemberUpdated._parse` of `updateBotStopped`: the
    /// private chat goes from member to banned (stopped) or back.
    pub fn from_bot_stopped(
        u: &types::UpdateBotStopped,
        users: &HashMap<i64, enums::User>,
    ) -> ChatMemberUpdated {
        let from_user = user_of(users, u.user_id);
        let member = ChatMember::new(ChatMemberStatus::Member, Some(from_user.clone()));
        let banned = ChatMember::new(ChatMemberStatus::Banned, Some(from_user.clone()));
        let (old, new) = if u.stopped {
            (member, banned)
        } else {
            (banned, member)
        };
        let chat = users
            .get(&u.user_id)
            .and_then(Chat::from_raw_user)
            .unwrap_or_else(|| bare_chat(u.user_id, ChatType::Private));
        ChatMemberUpdated {
            chat,
            from_user,
            date: time(Some(u.date)),
            old_chat_member: Some(old),
            new_chat_member: Some(new),
            invite_link: None,
            via_join_request: None,
            via_chat_folder_invite_link: false,
        }
    }

    /// pyrofork `ChatMemberUpdated._parse` of `updateChatParticipant`.
    pub fn from_chat_participant(
        u: &types::UpdateChatParticipant,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> ChatMemberUpdated {
        let member = |p: &Option<enums::ChatParticipant>| {
            p.as_ref()
                .map(|p| ChatMember::from_chat_participant(p, users))
        };
        Self::with_invite(
            chat_of(chats, u.chat_id, false),
            user_of(users, u.actor_id),
            u.date,
            member(&u.prev_participant),
            member(&u.new_participant),
            u.invite.as_ref(),
            false,
            users,
        )
    }

    /// pyrofork `ChatMemberUpdated._parse` of `updateChannelParticipant`.
    pub fn from_channel_participant(
        u: &types::UpdateChannelParticipant,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> ChatMemberUpdated {
        let member = |p: &Option<enums::ChannelParticipant>| {
            p.as_ref()
                .map(|p| ChatMember::from_channel_participant(p, users, chats))
        };
        Self::with_invite(
            chat_of(chats, u.channel_id, true),
            user_of(users, u.actor_id),
            u.date,
            member(&u.prev_participant),
            member(&u.new_participant),
            u.invite.as_ref(),
            u.via_chatlist,
            users,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn with_invite(
        chat: Chat,
        from_user: User,
        date: i32,
        old_chat_member: Option<ChatMember>,
        new_chat_member: Option<ChatMember>,
        invite: Option<&enums::ExportedChatInvite>,
        via_chat_folder_invite_link: bool,
        users: &HashMap<i64, enums::User>,
    ) -> ChatMemberUpdated {
        let via_join_request = invite
            .filter(|i| matches!(i, enums::ExportedChatInvite::ChatInvitePublicJoinRequests))
            .map(|_| true);
        ChatMemberUpdated {
            chat,
            from_user,
            date: time(Some(date)),
            old_chat_member,
            new_chat_member,
            invite_link: invite.and_then(|i| ChatInviteLink::from_raw(i, users)),
            via_join_request,
            via_chat_folder_invite_link,
        }
    }
}

/// A request to join a chat (pyrofork `ChatJoinRequest`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChatJoinRequest {
    /// The chat.
    pub chat: Chat,
    /// Who asks.
    pub from_user: User,
    /// When (unix time).
    pub date: Option<i32>,
    /// The user's bio.
    pub bio: String,
    /// The link the user asks by.
    pub invite_link: Option<ChatInviteLink>,
    /// The query id of a join request to a bot's chat.
    pub query_id: Option<i64>,
}

impl ChatJoinRequest {
    /// pyrofork `ChatJoinRequest._parse`.
    pub fn from_raw(
        u: &types::UpdateBotChatInviteRequester,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> ChatJoinRequest {
        let channel = matches!(u.peer, enums::Peer::PeerChannel(_));
        ChatJoinRequest {
            chat: chat_of(chats, raw_peer_id(&u.peer), channel),
            from_user: user_of(users, u.user_id),
            date: time(Some(u.date)),
            bio: u.about.clone(),
            invite_link: ChatInviteLink::from_raw(&u.invite, users),
            query_id: u.query_id,
        }
    }
}

/// Which members get_chat_members lists (pyrofork `enums.ChatMembersFilter`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChatMembersFilter {
    /// Members whose name matches the query (all for an empty query).
    #[default]
    Search,
    /// Banned members (matching the query).
    Banned,
    /// Restricted members (matching the query).
    Restricted,
    /// Bots.
    Bots,
    /// Recent members.
    Recent,
    /// Administrators.
    Administrators,
}

impl ChatMembersFilter {
    /// The raw filter (pyrofork's `filter.value(q=query)` for the queryable ones).
    pub fn to_raw(self, query: &str) -> enums::ChannelParticipantsFilter {
        use enums::ChannelParticipantsFilter as F;
        let q = query.to_string();
        match self {
            ChatMembersFilter::Search => types::ChannelParticipantsSearch { q }.into(),
            ChatMembersFilter::Banned => types::ChannelParticipantsKicked { q }.into(),
            ChatMembersFilter::Restricted => types::ChannelParticipantsBanned { q }.into(),
            ChatMembersFilter::Bots => F::ChannelParticipantsBots,
            ChatMembersFilter::Recent => F::ChannelParticipantsRecent,
            ChatMembersFilter::Administrators => F::ChannelParticipantsAdmins,
        }
    }
}
