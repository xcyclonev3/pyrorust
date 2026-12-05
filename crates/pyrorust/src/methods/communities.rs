//! Communities (pyrofork `methods/communities`).

use pyrorust_tl::{enums, functions};

use crate::types::community::peers;
use crate::types::{Chat, CommunityChatRequest, CommunityMemberChats};
use crate::utils::input_channel;
use crate::{Client, ClientError, PeerRef};

impl Client {
    /// The InputChannel of a community; something else is
    /// `InvalidArgument` (pyrofork sends its InputPeer).
    async fn community_channel(
        &self,
        community_id: impl Into<PeerRef>,
    ) -> Result<enums::InputChannel, ClientError> {
        let peer = self.resolve_peer(community_id).await?;
        input_channel(&peer).ok_or(ClientError::InvalidArgument(
            "The community_id must belong to a community.",
        ))
    }

    /// Makes a community with a chat in it (pyrofork `create_community`):
    /// the community of the answer, `None` without one.
    pub async fn create_community(
        &self,
        title: &str,
        chat: impl Into<PeerRef>,
        description: Option<&str>,
        is_chat_hidden: bool,
    ) -> Result<Option<Chat>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let updates = self
            .invoke(&functions::communities::Create {
                hidden: is_chat_hidden,
                title: title.to_owned(),
                about: description.map(str::to_owned),
                peer,
            })
            .await?;
        let chats = match &updates {
            enums::Updates::Updates(u) => &u.chats[..],
            enums::Updates::UpdatesCombined(u) => &u.chats[..],
            _ => &[],
        };
        Ok(chats
            .iter()
            .find(|c| matches!(c, enums::Chat::Community(_)))
            .and_then(Chat::from_raw))
    }

    /// Adds a chat to a community, hidden or shown (pyrofork
    /// `add_chat_to_community`).
    pub async fn add_chat_to_community(
        &self,
        community_id: impl Into<PeerRef>,
        chat: impl Into<PeerRef>,
        is_hidden: bool,
    ) -> Result<bool, ClientError> {
        let community = self.community_channel(community_id).await?;
        let peer = self.resolve_peer(chat).await?;
        self.invoke(&functions::communities::TogglePeerLink {
            visible: !is_hidden,
            hidden: is_hidden,
            deleted: false,
            community,
            peer,
        })
        .await
    }

    /// Removes a chat from a community (pyrofork
    /// `remove_chat_from_community`).
    pub async fn remove_chat_from_community(
        &self,
        community_id: impl Into<PeerRef>,
        chat: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        let community = self.community_channel(community_id).await?;
        let peer = self.resolve_peer(chat).await?;
        self.invoke(&functions::communities::TogglePeerLink {
            visible: false,
            hidden: false,
            deleted: true,
            community,
            peer,
        })
        .await
    }

    /// The communities the user joined (pyrofork `get_joined_communities`).
    pub async fn get_joined_communities(&self) -> Result<Vec<Chat>, ClientError> {
        let chats = self
            .invoke(&functions::communities::GetJoinedCommunities {})
            .await?;
        let chats = match &chats {
            enums::messages::Chats::Chats(c) => &c.chats,
            enums::messages::Chats::ChatsSlice(c) => &c.chats,
        };
        Ok(chats
            .iter()
            .filter(|c| matches!(c, enums::Chat::Community(_)))
            .filter_map(Chat::from_raw)
            .collect())
    }

    /// Collapses or expands a community in the chat list (pyrofork
    /// `set_community_collapsed`).
    pub async fn set_community_collapsed(
        &self,
        community_id: impl Into<PeerRef>,
        collapsed: bool,
    ) -> Result<bool, ClientError> {
        let community = self.community_channel(community_id).await?;
        self.invoke(&functions::communities::ToggleCommunityCollapsedInDialogs {
            collapsed,
            community,
        })
        .await?;
        Ok(true)
    }

    /// The requests of chats to join a community, `limit` of them (0:
    /// all; pyrofork `get_community_chat_requests`), in pages of up to 100.
    pub async fn get_community_chat_requests(
        &self,
        community_id: impl Into<PeerRef>,
        limit: usize,
    ) -> Result<Vec<CommunityChatRequest>, ClientError> {
        let community_id = community_id.into();
        let total = if limit == 0 { (1 << 31) - 1 } else { limit };
        let page = i32::try_from(total.min(100)).unwrap_or(100);
        let mut out = Vec::new();
        let mut offset = String::new();
        loop {
            let community = self.community_channel(community_id.clone()).await?;
            let enums::communities::PeerLinkRequests::PeerLinkRequests(r) = self
                .invoke_with_sleep_threshold(
                    &functions::communities::GetPeerLinkRequests {
                        community,
                        offset: offset.clone(),
                        limit: page,
                    },
                    60,
                )
                .await?;
            if r.requests.is_empty() {
                return Ok(out);
            }
            let (users, chats) = peers(&r.users, &r.chats);
            for request in &r.requests {
                let Some(request) = CommunityChatRequest::from_raw(request, &users, &chats) else {
                    continue;
                };
                out.push(request);
                if out.len() >= total {
                    return Ok(out);
                }
            }
            match r.next_offset {
                Some(next) if !next.is_empty() => offset = next,
                _ => return Ok(out),
            }
        }
    }

    /// Lets a chat join a community (pyrofork
    /// `approve_community_chat_request`).
    pub async fn approve_community_chat_request(
        &self,
        community_id: impl Into<PeerRef>,
        chat: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        self.answer_community_request(community_id, chat, false)
            .await
    }

    /// Refuses a chat's request to join a community (pyrofork
    /// `decline_community_chat_request`).
    pub async fn decline_community_chat_request(
        &self,
        community_id: impl Into<PeerRef>,
        chat: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        self.answer_community_request(community_id, chat, true)
            .await
    }

    async fn answer_community_request(
        &self,
        community_id: impl Into<PeerRef>,
        chat: impl Into<PeerRef>,
        reject: bool,
    ) -> Result<bool, ClientError> {
        let community = self.community_channel(community_id).await?;
        let peer = self.resolve_peer(chat).await?;
        self.invoke(&functions::communities::TogglePeerLinkRequestApproval {
            reject,
            community,
            peer,
        })
        .await
    }

    /// Lets every chat that asked join a community (pyrofork
    /// `approve_all_community_chat_requests`).
    pub async fn approve_all_community_chat_requests(
        &self,
        community_id: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        self.answer_all_community_requests(community_id, false)
            .await
    }

    /// Refuses every chat that asked to join a community (pyrofork
    /// `decline_all_community_chat_requests`).
    pub async fn decline_all_community_chat_requests(
        &self,
        community_id: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        self.answer_all_community_requests(community_id, true).await
    }

    async fn answer_all_community_requests(
        &self,
        community_id: impl Into<PeerRef>,
        reject: bool,
    ) -> Result<bool, ClientError> {
        let community = self.community_channel(community_id).await?;
        self.invoke(&functions::communities::ToggleAllPeerLinkRequestApproval { reject, community })
            .await
    }

    /// Bans a user from a community (pyrofork `ban_community_member`).
    pub async fn ban_community_member(
        &self,
        community_id: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        self.toggle_community_ban(community_id, user, false).await
    }

    /// Lifts a user's ban from a community (pyrofork
    /// `unban_community_member`).
    pub async fn unban_community_member(
        &self,
        community_id: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        self.toggle_community_ban(community_id, user, true).await
    }

    async fn toggle_community_ban(
        &self,
        community_id: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
        unban: bool,
    ) -> Result<bool, ClientError> {
        let community = self.community_channel(community_id).await?;
        let participant = self.resolve_peer(user).await?;
        self.invoke(&functions::communities::ToggleParticipantBanned {
            unban,
            community,
            participant,
        })
        .await
    }

    /// The chats of a community a user made and joined (pyrofork
    /// `get_community_member_chats`).
    pub async fn get_community_member_chats(
        &self,
        community_id: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
    ) -> Result<CommunityMemberChats, ClientError> {
        let community = self.community_channel(community_id).await?;
        let participant = self.resolve_peer(user).await?;
        let answer = self
            .invoke(&functions::communities::GetParticipantJoinedChats {
                community,
                participant,
            })
            .await?;
        Ok(CommunityMemberChats::from_raw(&answer))
    }
}
