//! Chat members (pyrofork `ban_chat_member`, `unban_chat_member`,
//! `promote_chat_member`, `set_administrator_title`, `get_chat_member`,
//! `get_chat_members` and `get_chat_members_count`).

use std::collections::HashMap;

use pyrorust_errors::RpcError;
use pyrorust_session::InvocationError;
use pyrorust_tl::{enums, functions, types};

use crate::types::{ChatMember, ChatMembersFilter, ChatPrivileges, Message};
use crate::utils::{input_channel, input_user};
use crate::{Client, ClientError, PeerRef};

/// Options of [`Client::get_chat_members`] (pyrofork's defaults).
#[derive(Debug, Clone, Default)]
pub struct GetChatMembersOptions {
    /// The name to look for (supergroups and channels; queryable filters).
    pub query: String,
    /// At most this many members (0: all).
    pub limit: i32,
    /// Which members.
    pub filter: ChatMembersFilter,
}

pub(crate) fn users_by_id(users: Vec<enums::User>) -> HashMap<i64, enums::User> {
    users
        .into_iter()
        .map(|u| match &u {
            enums::User::User(x) => (x.id, u.clone()),
            enums::User::UserEmpty(x) => (x.id, u.clone()),
        })
        .collect()
}

pub(crate) fn chats_by_id(chats: Vec<enums::Chat>) -> HashMap<i64, enums::Chat> {
    chats
        .into_iter()
        .map(|c| {
            let id = match &c {
                enums::Chat::ChatEmpty(x) => x.id,
                enums::Chat::Chat(x) => x.id,
                enums::Chat::ChatForbidden(x) => x.id,
                enums::Chat::Channel(x) => x.id,
                enums::Chat::ChannelForbidden(x) => x.id,
                enums::Chat::Community(x) => x.id,
                enums::Chat::CommunityForbidden(x) => x.id,
            };
            (id, c)
        })
        .collect()
}

fn not_a_channel() -> ClientError {
    ClientError::InvalidArgument("the chat is not a supergroup or channel")
}

fn not_a_user() -> ClientError {
    ClientError::InvalidArgument("the member is not a user")
}

fn belongs_to_a_user() -> ClientError {
    ClientError::InvalidArgument("the chat id belongs to a user")
}

/// The members of a basic group (pyrofork reads them from its full chat).
fn group_members(full: enums::messages::ChatFull) -> Vec<ChatMember> {
    let enums::messages::ChatFull::ChatFull(r) = full;
    let participants = match r.full_chat {
        enums::ChatFull::ChatFull(f) => match f.participants {
            enums::ChatParticipants::ChatParticipants(p) => p.participants,
            enums::ChatParticipants::ChatParticipantsForbidden(_) => Vec::new(),
        },
        _ => Vec::new(),
    };
    let users = users_by_id(r.users);
    participants
        .iter()
        .map(|p| ChatMember::from_chat_participant(p, &users))
        .collect()
}

impl Client {
    /// Bans a user from a group, a supergroup or a channel (pyrofork
    /// `ban_chat_member`): until `until_date` (unix time, 0: forever) in
    /// supergroups and channels; removed (and its messages deleted with
    /// `revoke_messages`) from basic groups. The service message, when there
    /// is one; `None` is pyrofork's `True`.
    pub async fn ban_chat_member(
        &self,
        chat: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
        until_date: i32,
        revoke_messages: bool,
    ) -> Result<Option<Message>, ClientError> {
        let chat = self.resolve_peer(chat).await?;
        let user = self.resolve_peer(user).await?;
        let answer = match &chat {
            enums::InputPeer::InputPeerChannel(_) => {
                self.invoke(&functions::channels::EditBanned {
                    channel: input_channel(&chat).ok_or_else(not_a_channel)?,
                    participant: user,
                    banned_rights: types::ChatBannedRights {
                        view_messages: true,
                        send_messages: true,
                        send_media: true,
                        send_stickers: true,
                        send_gifs: true,
                        send_games: true,
                        send_inline: true,
                        embed_links: true,
                        send_polls: false,
                        change_info: false,
                        invite_users: false,
                        pin_messages: false,
                        manage_topics: true,
                        send_photos: false,
                        send_videos: false,
                        send_roundvideos: false,
                        send_audios: false,
                        send_voices: false,
                        send_docs: false,
                        send_plain: false,
                        edit_rank: false,
                        send_reactions: false,
                        manage_linked_peers: false,
                        until_date,
                    }
                    .into(),
                })
                .await?
            }
            enums::InputPeer::InputPeerChat(c) => {
                self.invoke(&functions::messages::DeleteChatUser {
                    revoke_history: revoke_messages,
                    chat_id: c.chat_id,
                    user_id: input_user(&user).ok_or_else(not_a_user)?,
                })
                .await?
            }
            _ => return Err(belongs_to_a_user()),
        };
        self.message_from_updates(&answer, false).await
    }

    /// Lifts a user's ban in a supergroup or channel (pyrofork
    /// `unban_chat_member`).
    pub async fn unban_chat_member(
        &self,
        chat: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        let chat = self.resolve_peer(chat).await?;
        let user = self.resolve_peer(user).await?;
        self.invoke(&functions::channels::EditBanned {
            channel: input_channel(&chat).ok_or_else(not_a_channel)?,
            participant: user,
            banned_rights: types::ChatBannedRights {
                view_messages: false,
                send_messages: false,
                send_media: false,
                send_stickers: false,
                send_gifs: false,
                send_games: false,
                send_inline: false,
                embed_links: false,
                send_polls: false,
                change_info: false,
                invite_users: false,
                pin_messages: false,
                manage_topics: false,
                send_photos: false,
                send_videos: false,
                send_roundvideos: false,
                send_audios: false,
                send_voices: false,
                send_docs: false,
                send_plain: false,
                edit_rank: false,
                send_reactions: false,
                manage_linked_peers: false,
                until_date: 0,
            }
            .into(),
        })
        .await?;
        Ok(true)
    }

    /// Makes a user an administrator of a supergroup or channel, with these
    /// privileges (pyrofork's default: can manage the chat) and title (none:
    /// the current one stays) (pyrofork `promote_chat_member`).
    pub async fn promote_chat_member(
        &self,
        chat: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
        privileges: Option<ChatPrivileges>,
        title: Option<&str>,
    ) -> Result<bool, ClientError> {
        let chat = self.resolve_peer(chat).await?;
        let user = self.resolve_peer(user).await?;
        self.invoke(&functions::channels::EditAdmin {
            channel: input_channel(&chat).ok_or_else(not_a_channel)?,
            user_id: input_user(&user).ok_or_else(not_a_user)?,
            admin_rights: privileges.unwrap_or_default().to_raw(),
            rank: title.filter(|t| !t.is_empty()).map(str::to_string),
        })
        .await?;
        Ok(true)
    }

    /// Sets the title of an administrator or the owner of a supergroup
    /// (pyrofork `set_administrator_title`): the owner's rights are sent
    /// empty, an administrator keeps its own.
    pub async fn set_administrator_title(
        &self,
        chat: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
        title: &str,
    ) -> Result<bool, ClientError> {
        let chat = self.resolve_peer(chat).await?;
        let user = self.resolve_peer(user).await?;
        let channel = input_channel(&chat).ok_or_else(not_a_channel)?;
        let enums::channels::ChannelParticipant::ChannelParticipant(r) = self
            .invoke(&functions::channels::GetParticipant {
                channel: channel.clone(),
                participant: user.clone(),
            })
            .await?;
        let admin_rights =
            match r.participant {
                enums::ChannelParticipant::ChannelParticipantCreator(_) => types::ChatAdminRights {
                    change_info: false,
                    post_messages: false,
                    edit_messages: false,
                    delete_messages: false,
                    ban_users: false,
                    invite_users: false,
                    pin_messages: false,
                    add_admins: false,
                    anonymous: false,
                    manage_call: false,
                    other: false,
                    manage_topics: false,
                    post_stories: false,
                    edit_stories: false,
                    delete_stories: false,
                    manage_direct_messages: false,
                    manage_ranks: false,
                    manage_linked_peers: false,
                    manage_welcome_messages: false,
                }
                .into(),
                enums::ChannelParticipant::ChannelParticipantAdmin(a) => a.admin_rights,
                _ => return Err(ClientError::InvalidArgument(
                    "custom titles can only be applied to owners or administrators of supergroups",
                )),
            };
        self.invoke(&functions::channels::EditAdmin {
            channel,
            user_id: input_user(&user).ok_or_else(not_a_user)?,
            admin_rights,
            rank: Some(title.to_string()),
        })
        .await?;
        Ok(true)
    }

    /// A member of a chat (pyrofork `get_chat_member`); a user who isn't one
    /// of a basic group's members is USER_NOT_PARTICIPANT, as pyrofork.
    pub async fn get_chat_member(
        &self,
        chat: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
    ) -> Result<ChatMember, ClientError> {
        let chat = self.resolve_peer(chat).await?;
        let user = self.resolve_peer(user).await?;
        match &chat {
            enums::InputPeer::InputPeerChat(c) => {
                let full = self
                    .invoke(&functions::messages::GetFullChat { chat_id: c.chat_id })
                    .await?;
                let wanted = match &user {
                    enums::InputPeer::InputPeerUser(u) => Some(u.user_id),
                    _ => None,
                };
                let is_self = matches!(user, enums::InputPeer::InputPeerSelf);
                group_members(full)
                    .into_iter()
                    .find(|m| {
                        m.user.as_ref().is_some_and(|u| {
                            if is_self {
                                u.is_self
                            } else {
                                Some(u.id) == wanted
                            }
                        })
                    })
                    .ok_or_else(|| {
                        ClientError::Invocation(InvocationError::Rpc(RpcError::new(
                            400,
                            "USER_NOT_PARTICIPANT",
                        )))
                    })
            }
            enums::InputPeer::InputPeerChannel(_) => {
                let enums::channels::ChannelParticipant::ChannelParticipant(r) = self
                    .invoke(&functions::channels::GetParticipant {
                        channel: input_channel(&chat).ok_or_else(not_a_channel)?,
                        participant: user,
                    })
                    .await?;
                Ok(ChatMember::from_channel_participant(
                    &r.participant,
                    &users_by_id(r.users),
                    &chats_by_id(r.chats),
                ))
            }
            _ => Err(belongs_to_a_user()),
        }
    }

    /// The members of a chat (pyrofork's generator `get_chat_members`,
    /// collected, D70): all of a basic group's; for supergroups and channels,
    /// those of the filter and query, at most `limit` (0: all), 200 a request.
    pub async fn get_chat_members(
        &self,
        chat: impl Into<PeerRef>,
        options: GetChatMembersOptions,
    ) -> Result<Vec<ChatMember>, ClientError> {
        let chat = self.resolve_peer(chat).await?;
        if let enums::InputPeer::InputPeerChat(c) = &chat {
            let full = self
                .invoke(&functions::messages::GetFullChat { chat_id: c.chat_id })
                .await?;
            return Ok(group_members(full));
        }
        let channel = input_channel(&chat).ok_or_else(belongs_to_a_user)?;
        let total = match options.limit.unsigned_abs() {
            0 => i32::MAX as usize,
            n => n as usize,
        };
        let limit = total.min(200) as i32;
        let mut out = Vec::new();
        loop {
            let answer = self
                .invoke_with_sleep_threshold(
                    &functions::channels::GetParticipants {
                        channel: channel.clone(),
                        filter: options.filter.to_raw(&options.query),
                        offset: out.len() as i32,
                        limit,
                        hash: 0,
                    },
                    60,
                )
                .await?;
            let r = match answer {
                enums::channels::ChannelParticipants::ChannelParticipants(r) => r,
                enums::channels::ChannelParticipants::ChannelParticipantsNotModified => {
                    return Ok(out)
                }
            };
            if r.participants.is_empty() {
                return Ok(out);
            }
            let (users, chats) = (users_by_id(r.users), chats_by_id(r.chats));
            for p in &r.participants {
                out.push(ChatMember::from_channel_participant(p, &users, &chats));
                if out.len() >= total {
                    return Ok(out);
                }
            }
        }
    }

    /// How many members a chat has, or with `join_request` how many ask to
    /// join (pyrofork `get_chat_members_count`); `None` where Telegram doesn't
    /// say (pyrofork gives `None` or fails, D70).
    pub async fn get_chat_members_count(
        &self,
        chat: impl Into<PeerRef>,
        join_request: bool,
    ) -> Result<Option<i32>, ClientError> {
        let chat = self.resolve_peer(chat).await?;
        match &chat {
            enums::InputPeer::InputPeerChat(c) => {
                let chats = match self
                    .invoke(&functions::messages::GetChats {
                        id: vec![c.chat_id],
                    })
                    .await?
                {
                    enums::messages::Chats::Chats(r) => r.chats,
                    enums::messages::Chats::ChatsSlice(r) => r.chats,
                };
                Ok(match chats.first() {
                    // A basic group says nothing of join requests.
                    Some(enums::Chat::Chat(g)) if !join_request => Some(g.participants_count),
                    _ => None,
                })
            }
            enums::InputPeer::InputPeerChannel(_) => {
                let enums::messages::ChatFull::ChatFull(r) = self
                    .invoke(&functions::channels::GetFullChannel {
                        channel: input_channel(&chat).ok_or_else(not_a_channel)?,
                    })
                    .await?;
                Ok(match r.full_chat {
                    enums::ChatFull::ChannelFull(f) if join_request => f.requests_pending,
                    enums::ChatFull::ChannelFull(f) => f.participants_count,
                    enums::ChatFull::ChatFull(f) if join_request => f.requests_pending,
                    _ => None,
                })
            }
            _ => Err(belongs_to_a_user()),
        }
    }
}
