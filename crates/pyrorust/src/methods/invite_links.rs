//! Invite links and join requests (pyrofork `methods/invite_links`).

use pyrorust_tl::{enums, functions, types};

use super::chat_members::users_by_id;
use crate::types::{ChatAdminWithInviteLinks, ChatInviteLink, ChatJoinRequest, ChatJoiner};
use crate::utils::input_user;
use crate::{Client, ClientError, PeerRef};

/// Options of [`Client::create_chat_invite_link`] (pyrofork's defaults).
#[derive(Debug, Clone, Default)]
pub struct CreateChatInviteLinkOptions {
    /// The link's name.
    pub name: Option<String>,
    /// When the link stops working (unix time).
    pub expire_date: Option<i32>,
    /// How many users can join by the link.
    pub member_limit: Option<i32>,
    /// Whether the users who use the link ask to join.
    pub creates_join_request: bool,
    /// A Star subscription's period (seconds), with `subscription_price`.
    pub subscription_period: Option<i32>,
    /// A Star subscription's price, with `subscription_period`.
    pub subscription_price: Option<i64>,
}

/// Options of [`Client::edit_chat_invite_link`]: `None` keeps the value.
#[derive(Debug, Clone, Default)]
pub struct EditChatInviteLinkOptions {
    /// The link's name.
    pub name: Option<String>,
    /// When the link stops working (unix time).
    pub expire_date: Option<i32>,
    /// How many users can join by the link.
    pub member_limit: Option<i32>,
    /// Whether the users who use the link ask to join.
    pub creates_join_request: Option<bool>,
}

fn not_a_user() -> ClientError {
    ClientError::InvalidArgument("the peer is not a user")
}

/// pyrofork's limit of a listing generator: `limit` (0: all) and the size of
/// one request.
fn page(limit: i32) -> (usize, i32) {
    let total = match limit.unsigned_abs() {
        0 => i32::MAX as usize,
        n => n as usize,
    };
    (total, total.min(100) as i32)
}

/// The link of an `messages.exportedChatInvite`, or the new one of an
/// `exportedChatInviteReplaced`.
fn exported(answer: enums::messages::ExportedChatInvite, new: bool) -> Option<ChatInviteLink> {
    let (invite, users) = match answer {
        enums::messages::ExportedChatInvite::ExportedChatInvite(r) => (r.invite, r.users),
        enums::messages::ExportedChatInvite::ExportedChatInviteReplaced(r) => {
            (if new { r.new_invite } else { r.invite }, r.users)
        }
    };
    ChatInviteLink::from_raw(&invite, &users_by_id(users))
}

fn no_link() -> ClientError {
    ClientError::InvalidArgument("Telegram answered without an invite link")
}

impl Client {
    /// Makes an invite link of a chat (pyrofork `create_chat_invite_link`);
    /// pyrofork parses it without its creator.
    pub async fn create_chat_invite_link(
        &self,
        chat: impl Into<PeerRef>,
        options: CreateChatInviteLinkOptions,
    ) -> Result<ChatInviteLink, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let subscription_pricing = match (options.subscription_period, options.subscription_price) {
            (Some(period), Some(amount)) if period != 0 => {
                Some(types::StarsSubscriptionPricing { period, amount }.into())
            }
            _ => None,
        };
        let invite = self
            .invoke(&functions::messages::ExportChatInvite {
                legacy_revoke_permanent: false,
                request_needed: options.creates_join_request,
                peer,
                expire_date: options.expire_date,
                usage_limit: options.member_limit,
                title: options.name,
                subscription_pricing,
            })
            .await?;
        let link = ChatInviteLink::from_raw(&invite, &Default::default()).ok_or_else(no_link)?;
        Ok(ChatInviteLink {
            creator: None,
            ..link
        })
    }

    /// Changes an invite link of a chat (pyrofork `edit_chat_invite_link`).
    pub async fn edit_chat_invite_link(
        &self,
        chat: impl Into<PeerRef>,
        invite_link: &str,
        options: EditChatInviteLinkOptions,
    ) -> Result<ChatInviteLink, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let answer = self
            .invoke(&functions::messages::EditExportedChatInvite {
                revoked: false,
                peer,
                link: invite_link.to_string(),
                expire_date: options.expire_date,
                usage_limit: options.member_limit,
                request_needed: options.creates_join_request,
                title: options.name,
            })
            .await?;
        exported(answer, false).ok_or_else(no_link)
    }

    /// Revokes an invite link of a chat (pyrofork `revoke_chat_invite_link`):
    /// the new primary link when it was the primary one, else the revoked one.
    pub async fn revoke_chat_invite_link(
        &self,
        chat: impl Into<PeerRef>,
        invite_link: &str,
    ) -> Result<ChatInviteLink, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let answer = self
            .invoke(&functions::messages::EditExportedChatInvite {
                revoked: true,
                peer,
                link: invite_link.to_string(),
                expire_date: None,
                usage_limit: None,
                request_needed: None,
                title: None,
            })
            .await?;
        exported(answer, true).ok_or_else(no_link)
    }

    /// A new primary invite link of a chat, the old one revoked (pyrofork
    /// `export_chat_invite_link`).
    pub async fn export_chat_invite_link(
        &self,
        chat: impl Into<PeerRef>,
    ) -> Result<String, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        match self
            .invoke(&functions::messages::ExportChatInvite {
                legacy_revoke_permanent: true,
                request_needed: false,
                peer,
                expire_date: None,
                usage_limit: None,
                title: None,
                subscription_pricing: None,
            })
            .await?
        {
            enums::ExportedChatInvite::ChatInviteExported(i) => Ok(i.link),
            enums::ExportedChatInvite::ChatInvitePublicJoinRequests => Err(no_link()),
        }
    }

    /// An invite link of a chat (pyrofork `get_chat_invite_link`).
    pub async fn get_chat_invite_link(
        &self,
        chat: impl Into<PeerRef>,
        invite_link: &str,
    ) -> Result<ChatInviteLink, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let answer = self
            .invoke(&functions::messages::GetExportedChatInvite {
                peer,
                link: invite_link.to_string(),
            })
            .await?;
        exported(answer, false).ok_or_else(no_link)
    }

    /// Deletes a revoked invite link (pyrofork `delete_chat_invite_link`).
    pub async fn delete_chat_invite_link(
        &self,
        chat: impl Into<PeerRef>,
        invite_link: &str,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        self.invoke(&functions::messages::DeleteExportedChatInvite {
            peer,
            link: invite_link.to_string(),
        })
        .await
    }

    /// Deletes the revoked invite links of an administrator (pyrofork
    /// `delete_chat_admin_invite_links`).
    pub async fn delete_chat_admin_invite_links(
        &self,
        chat: impl Into<PeerRef>,
        admin: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let admin = self.resolve_peer(admin).await?;
        self.invoke(&functions::messages::DeleteRevokedExportedChatInvites {
            peer,
            admin_id: input_user(&admin).ok_or_else(not_a_user)?,
        })
        .await
    }

    /// The invite links an administrator made, the revoked ones with
    /// `revoked`, at most `limit` (0: all), 100 a request (pyrofork's
    /// generator `get_chat_admin_invite_links`, collected, D70).
    pub async fn get_chat_admin_invite_links(
        &self,
        chat: impl Into<PeerRef>,
        admin: impl Into<PeerRef>,
        revoked: bool,
        limit: i32,
    ) -> Result<Vec<ChatInviteLink>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let admin = self.resolve_peer(admin).await?;
        let admin_id = input_user(&admin).ok_or_else(not_a_user)?;
        let (total, limit) = page(limit);
        let (mut offset_date, mut offset_link) = (None, None);
        let (mut out, mut current) = (Vec::new(), 0);
        loop {
            let enums::messages::ExportedChatInvites::ExportedChatInvites(r) = self
                .invoke(&functions::messages::GetExportedChatInvites {
                    revoked,
                    peer: peer.clone(),
                    admin_id: admin_id.clone(),
                    offset_date,
                    offset_link: offset_link.clone(),
                    limit,
                })
                .await?;
            // The next page starts after the last link (pyrofork fails on
            // an answer that ends with something else, D71).
            match r.invites.last() {
                Some(enums::ExportedChatInvite::ChatInviteExported(last)) => {
                    offset_date = Some(last.date);
                    offset_link = Some(last.link.clone());
                }
                _ => return Ok(out),
            }
            let users = users_by_id(r.users);
            for invite in &r.invites {
                out.extend(ChatInviteLink::from_raw(invite, &users));
                current += 1;
                if current >= total {
                    return Ok(out);
                }
            }
        }
    }

    /// How many invite links an administrator made, the revoked ones with
    /// `revoked` (pyrofork `get_chat_admin_invite_links_count`).
    pub async fn get_chat_admin_invite_links_count(
        &self,
        chat: impl Into<PeerRef>,
        admin: impl Into<PeerRef>,
        revoked: bool,
    ) -> Result<i32, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let admin = self.resolve_peer(admin).await?;
        let enums::messages::ExportedChatInvites::ExportedChatInvites(r) = self
            .invoke(&functions::messages::GetExportedChatInvites {
                revoked,
                peer,
                admin_id: input_user(&admin).ok_or_else(not_a_user)?,
                offset_date: None,
                offset_link: None,
                limit: 1,
            })
            .await?;
        Ok(r.count)
    }

    /// The administrators of a chat that made invite links (pyrofork
    /// `get_chat_admins_with_invite_links`).
    pub async fn get_chat_admins_with_invite_links(
        &self,
        chat: impl Into<PeerRef>,
    ) -> Result<Vec<ChatAdminWithInviteLinks>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let enums::messages::ChatAdminsWithInvites::ChatAdminsWithInvites(r) = self
            .invoke(&functions::messages::GetAdminsWithInvites { peer })
            .await?;
        let users = users_by_id(r.users);
        Ok(r.admins
            .iter()
            .map(|a| ChatAdminWithInviteLinks::from_raw(a, &users))
            .collect())
    }

    /// The users who joined by an invite link, or (`requested`) ask to join
    /// by any link with a name matching `query`: pyrofork's
    /// get_chat_invite_link_joiners and get_chat_join_requests.
    async fn importers(
        &self,
        chat: impl Into<PeerRef>,
        link: Option<&str>,
        query: Option<&str>,
        limit: i32,
    ) -> Result<Vec<ChatJoiner>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let (total, limit) = page(limit);
        let mut offset_date = 0;
        let mut offset_user = enums::InputUser::InputUserEmpty;
        let mut out = Vec::new();
        loop {
            let enums::messages::ChatInviteImporters::ChatInviteImporters(r) = self
                .invoke(&functions::messages::GetChatInviteImporters {
                    requested: query.is_some(),
                    subscription_expired: false,
                    peer: peer.clone(),
                    link: link.map(str::to_string),
                    q: query.map(str::to_string),
                    offset_date,
                    offset_user: offset_user.clone(),
                    limit,
                })
                .await?;
            let Some(enums::ChatInviteImporter::ChatInviteImporter(last)) = r.importers.last()
            else {
                return Ok(out);
            };
            offset_date = last.date;
            let last = self.resolve_peer(last.user_id).await?;
            offset_user = input_user(&last).ok_or_else(not_a_user)?;
            let users = users_by_id(r.users);
            for joiner in &r.importers {
                out.push(ChatJoiner::from_raw(joiner, &users));
                if out.len() >= total {
                    return Ok(out);
                }
            }
        }
    }

    /// The users who joined by an invite link, at most `limit` (0: all), 100
    /// a request (pyrofork's generator `get_chat_invite_link_joiners`,
    /// collected, D70).
    pub async fn get_chat_invite_link_joiners(
        &self,
        chat: impl Into<PeerRef>,
        invite_link: &str,
        limit: i32,
    ) -> Result<Vec<ChatJoiner>, ClientError> {
        self.importers(chat, Some(invite_link), None, limit).await
    }

    /// How many users joined by an invite link (pyrofork
    /// `get_chat_invite_link_joiners_count`).
    pub async fn get_chat_invite_link_joiners_count(
        &self,
        chat: impl Into<PeerRef>,
        invite_link: &str,
    ) -> Result<i32, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let enums::messages::ChatInviteImporters::ChatInviteImporters(r) = self
            .invoke(&functions::messages::GetChatInviteImporters {
                requested: false,
                subscription_expired: false,
                peer,
                link: Some(invite_link.to_string()),
                q: None,
                offset_date: 0,
                offset_user: enums::InputUser::InputUserEmpty,
                limit: 1,
            })
            .await?;
        Ok(r.count)
    }

    /// The users who ask to join a chat, those whose name matches `query`,
    /// at most `limit` (0: all), 100 a request (pyrofork's generator
    /// `get_chat_join_requests`, collected, D70).
    pub async fn get_chat_join_requests(
        &self,
        chat: impl Into<PeerRef>,
        limit: i32,
        query: &str,
    ) -> Result<Vec<ChatJoiner>, ClientError> {
        self.importers(chat, None, Some(query), limit).await
    }

    async fn hide_join_request(
        &self,
        chat: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
        approved: bool,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let user = self.resolve_peer(user).await?;
        self.invoke(&functions::messages::HideChatJoinRequest {
            approved,
            peer,
            user_id: input_user(&user).ok_or_else(not_a_user)?,
        })
        .await?;
        Ok(true)
    }

    async fn hide_all_join_requests(
        &self,
        chat: impl Into<PeerRef>,
        invite_link: Option<&str>,
        approved: bool,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        self.invoke(&functions::messages::HideAllChatJoinRequests {
            approved,
            peer,
            link: invite_link.map(str::to_string),
        })
        .await?;
        Ok(true)
    }

    /// Lets a user who asks join a chat (pyrofork
    /// `approve_chat_join_request`).
    pub async fn approve_chat_join_request(
        &self,
        chat: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        self.hide_join_request(chat, user, true).await
    }

    /// Turns down a user who asks to join a chat (pyrofork
    /// `decline_chat_join_request`).
    pub async fn decline_chat_join_request(
        &self,
        chat: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        self.hide_join_request(chat, user, false).await
    }

    /// Lets every user who asks join a chat, those of one invite link with
    /// `invite_link` (pyrofork `approve_all_chat_join_requests`).
    pub async fn approve_all_chat_join_requests(
        &self,
        chat: impl Into<PeerRef>,
        invite_link: Option<&str>,
    ) -> Result<bool, ClientError> {
        self.hide_all_join_requests(chat, invite_link, true).await
    }

    /// Turns down every user who asks to join a chat, those of one invite
    /// link with `invite_link` (pyrofork `decline_all_chat_join_requests`).
    pub async fn decline_all_chat_join_requests(
        &self,
        chat: impl Into<PeerRef>,
        invite_link: Option<&str>,
    ) -> Result<bool, ClientError> {
        self.hide_all_join_requests(chat, invite_link, false).await
    }
}

impl ChatJoinRequest {
    /// Lets the user join the chat (pyrofork's bound `ChatJoinRequest.approve`).
    pub async fn approve(&self, client: &Client) -> Result<bool, ClientError> {
        client
            .approve_chat_join_request(self.chat.id, self.from_user.id)
            .await
    }

    /// Turns the user down (pyrofork's bound `ChatJoinRequest.decline`).
    pub async fn decline(&self, client: &Client) -> Result<bool, ClientError> {
        client
            .decline_chat_join_request(self.chat.id, self.from_user.id)
            .await
    }
}
