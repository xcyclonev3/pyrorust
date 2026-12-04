//! Chats (pyrofork `get_chat`, `restrict_chat_member`, `set_chat_permissions`).

use std::sync::LazyLock;

use pyrorust_tl::{enums, functions, types};
use regex::Regex;

use crate::methods::messages::{GetMessagesOptions, MessageIds};
use crate::types::{Chat, ChatPermissions, ChatPreview};
use crate::utils::{get_channel_id, input_channel, input_user};
use crate::{Client, ClientError, PeerRef};

/// pyrofork `Client.INVITE_LINK_RE`.
static INVITE_LINK_RE: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used)] // a constant pattern
    Regex::new(
        r"^(?:https?://)?(?:www\.)?(?:t(?:elegram)?\.(?:org|me|dog)/(?:joinchat/|\+))([\w-]+)$",
    )
    .unwrap()
});

/// Permissions to set (pyrofork's `ChatPermissions` as restrict_chat_member
/// and set_chat_permissions read it): `None` keeps the chat's current
/// default, `all_perms` grants (`true`) or denies (`false`) everything at
/// once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct InputChatPermissions {
    pub all_perms: Option<bool>,
    /// Texts, contacts, locations and venues.
    pub can_send_messages: Option<bool>,
    /// Every kind of media.
    pub can_send_media_messages: Option<bool>,
    pub can_send_polls: Option<bool>,
    pub can_add_web_page_previews: Option<bool>,
    pub can_change_info: Option<bool>,
    pub can_invite_users: Option<bool>,
    pub can_pin_messages: Option<bool>,
    pub can_manage_topics: Option<bool>,
    pub can_send_audios: Option<bool>,
    pub can_send_docs: Option<bool>,
    pub can_send_games: Option<bool>,
    pub can_send_gifs: Option<bool>,
    pub can_send_inline: Option<bool>,
    pub can_send_photos: Option<bool>,
    pub can_send_plain: Option<bool>,
    pub can_send_roundvideos: Option<bool>,
    pub can_send_stickers: Option<bool>,
    pub can_send_videos: Option<bool>,
    pub can_send_voices: Option<bool>,
    pub can_react_to_messages: Option<bool>,
    pub can_edit_tag: Option<bool>,
    pub can_edit_chat_list: Option<bool>,
}

fn no_rights(until_date: i32) -> types::ChatBannedRights {
    types::ChatBannedRights {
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
        until_date,
    }
}

impl Client {
    /// A chat with what Telegram's full chat adds (pyrofork `get_chat`): a
    /// user, group, supergroup, channel or community by id or username, or
    /// a chat the account is in by an invite link. A link to a chat the
    /// account isn't in is an error: see [`Client::get_chat_preview`] (D73).
    pub async fn get_chat(&self, chat: impl Into<PeerRef>) -> Result<Chat, ClientError> {
        let mut chat = chat.into();
        if let PeerRef::Name(name) = &chat {
            if let Some(hash) = invite_hash(name) {
                chat = match self
                    .invoke(&functions::messages::CheckChatInvite { hash })
                    .await?
                {
                    enums::ChatInvite::ChatInvite(_) => {
                        return Err(ClientError::InvalidArgument(
                            "the account isn't in the chat of this link: use get_chat_preview",
                        ))
                    }
                    enums::ChatInvite::ChatInviteAlready(r) => self.invite_chat(&r.chat)?,
                    enums::ChatInvite::ChatInvitePeek(r) => self.invite_chat(&r.chat)?,
                };
            }
        }
        let peer = self.resolve_peer(chat).await?;
        let (mut parsed, personal, pinned) = match &peer {
            enums::InputPeer::InputPeerChannel(_) => {
                let full = self
                    .invoke(&functions::channels::GetFullChannel {
                        channel: input_channel(&peer).ok_or_else(not_a_chat)?,
                    })
                    .await?;
                let pinned = pinned_of(&full);
                (Chat::from_chat_full(&full), None, pinned)
            }
            enums::InputPeer::InputPeerUser(_) | enums::InputPeer::InputPeerSelf => {
                let full = self
                    .invoke(&functions::users::GetFullUser {
                        id: input_user(&peer).ok_or_else(not_a_chat)?,
                    })
                    .await?;
                let enums::users::UserFull::UserFull(r) = &full;
                let enums::UserFull::UserFull(f) = &r.full_user;
                let (personal, pinned) = (f.personal_channel_id, f.pinned_msg_id);
                (Chat::from_user_full(&full), personal, pinned)
            }
            enums::InputPeer::InputPeerChat(c) => {
                let full = self
                    .invoke(&functions::messages::GetFullChat { chat_id: c.chat_id })
                    .await?;
                let pinned = pinned_of(&full);
                (Chat::from_chat_full(&full), None, pinned)
            }
            _ => return Err(not_a_chat()),
        };
        if let Some(id) = personal {
            let channel = self.resolve_peer(get_channel_id(id)).await?;
            let chats = match self
                .invoke(&functions::channels::GetChannels {
                    id: vec![input_channel(&channel).ok_or_else(not_a_chat)?],
                })
                .await?
            {
                enums::messages::Chats::Chats(r) => r.chats,
                enums::messages::Chats::ChatsSlice(r) => r.chats,
            };
            parsed.personal_chat = chats.first().and_then(Chat::from_raw).map(Box::new);
        }
        if let Some(id) = pinned.filter(|id| *id != 0) {
            parsed.pinned_message = self
                .get_messages(
                    parsed.id,
                    MessageIds::Ids(vec![id]),
                    GetMessagesOptions::default(),
                )
                .await?
                .into_iter()
                .next()
                .map(Box::new);
        }
        Ok(parsed)
    }

    /// The preview of a chat the account can join by an invite link but
    /// isn't in (pyrofork's `get_chat` with such a link returns it); an
    /// error for a chat the account is in (D73).
    pub async fn get_chat_preview(&self, invite_link: &str) -> Result<ChatPreview, ClientError> {
        let hash =
            invite_hash(invite_link).ok_or(ClientError::InvalidArgument("not an invite link"))?;
        match self
            .invoke(&functions::messages::CheckChatInvite { hash })
            .await?
        {
            enums::ChatInvite::ChatInvite(i) => Ok(ChatPreview::from_raw(&i)),
            _ => Err(ClientError::InvalidArgument(
                "the account is in the chat of this link: use get_chat",
            )),
        }
    }

    /// The chat id of an invite's chat, its peer cached (pyrofork's
    /// get_chat with a link).
    fn invite_chat(&self, chat: &enums::Chat) -> Result<PeerRef, ClientError> {
        self.fetch_peers(&[], std::slice::from_ref(chat))?;
        match chat {
            enums::Chat::Chat(c) => Ok(PeerRef::Id(-c.id)),
            enums::Chat::Channel(c) => Ok(PeerRef::Id(get_channel_id(c.id))),
            _ => Err(not_a_chat()),
        }
    }

    /// Restricts a member of a supergroup until `until_date` (unix time, 0:
    /// forever) (pyrofork `restrict_chat_member`): rights left `None` keep
    /// the chat's default permissions, read with get_chat.
    pub async fn restrict_chat_member(
        &self,
        chat: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
        permissions: InputChatPermissions,
        until_date: i32,
    ) -> Result<Chat, ClientError> {
        let chat = chat.into();
        let mut rights = self.banned_rights(chat.clone(), &permissions).await?;
        // restrict_chat_member doesn't send manage_linked_peers.
        rights.manage_linked_peers = false;
        rights.until_date = until_date;
        let channel = self.resolve_peer(chat).await?;
        let user = self.resolve_peer(user).await?;
        let answer = self
            .invoke(&functions::channels::EditBanned {
                channel: input_channel(&channel).ok_or_else(not_a_chat)?,
                participant: user,
                banned_rights: rights.into(),
            })
            .await?;
        first_chat(answer)
    }

    /// Sets the default permissions of a group or supergroup (pyrofork
    /// `set_chat_permissions`): rights left `None` keep the current ones,
    /// read with get_chat.
    pub async fn set_chat_permissions(
        &self,
        chat: impl Into<PeerRef>,
        permissions: InputChatPermissions,
    ) -> Result<Chat, ClientError> {
        let chat = chat.into();
        let rights = self.banned_rights(chat.clone(), &permissions).await?;
        let peer = self.resolve_peer(chat).await?;
        let answer = self
            .invoke(&functions::messages::EditChatDefaultBannedRights {
                peer,
                banned_rights: rights.into(),
            })
            .await?;
        first_chat(answer)
    }

    /// The rights pyrofork's restrict_chat_member / set_chat_permissions
    /// send for `p`: all of them with `all_perms`, else each of `p` or of
    /// the chat's current permissions.
    async fn banned_rights(
        &self,
        chat: PeerRef,
        p: &InputChatPermissions,
    ) -> Result<types::ChatBannedRights, ClientError> {
        let mut r = no_rights(0);
        if let Some(all) = p.all_perms {
            let denied = !all;
            r.send_messages = denied;
            r.send_media = denied;
            r.send_polls = denied;
            r.embed_links = denied;
            r.change_info = denied;
            r.invite_users = denied;
            r.pin_messages = denied;
            r.manage_topics = denied;
            r.send_inline = denied;
            r.send_reactions = denied;
            r.edit_rank = denied;
            r.manage_linked_peers = p.can_edit_chat_list.is_some_and(|x| !x);
            return Ok(r);
        }
        let old = self
            .get_chat(chat)
            .await?
            .permissions
            .unwrap_or_else(|| ChatPermissions::from_raw(&no_rights(0).into()));
        let denied = |new: Option<bool>, old: bool| !new.unwrap_or(old);
        r.embed_links = denied(p.can_add_web_page_previews, old.can_add_web_page_previews);
        r.send_polls = denied(p.can_send_polls, old.can_send_polls);
        r.change_info = denied(p.can_change_info, old.can_change_info);
        r.invite_users = denied(p.can_invite_users, old.can_invite_users);
        r.pin_messages = denied(p.can_pin_messages, old.can_pin_messages);
        r.manage_topics = denied(p.can_manage_topics, old.can_manage_topics);
        r.send_audios = denied(p.can_send_audios, old.can_send_audios);
        r.send_docs = denied(p.can_send_docs, old.can_send_docs);
        r.send_games = denied(p.can_send_games, old.can_send_games);
        r.send_gifs = denied(p.can_send_gifs, old.can_send_gifs);
        r.send_inline = denied(p.can_send_inline, old.can_send_inline);
        r.send_photos = denied(p.can_send_photos, old.can_send_photos);
        r.send_plain = denied(p.can_send_plain, old.can_send_plain);
        r.send_roundvideos = denied(p.can_send_roundvideos, old.can_send_roundvideos);
        r.send_stickers = denied(p.can_send_stickers, old.can_send_stickers);
        r.send_videos = denied(p.can_send_videos, old.can_send_videos);
        r.send_voices = denied(p.can_send_voices, old.can_send_voices);
        r.send_reactions = denied(p.can_react_to_messages, old.can_react_to_messages);
        r.edit_rank = denied(p.can_edit_tag, old.can_edit_tag);
        r.manage_linked_peers = denied(p.can_edit_chat_list, old.can_edit_chat_list);
        let mut media = p.can_send_media_messages;
        if let Some(messages) = p.can_send_messages {
            r.send_plain = !messages;
            media = Some(media.unwrap_or(old.can_send_media_messages));
        }
        if let Some(media) = media {
            let denied = !media;
            r.embed_links = denied;
            r.send_audios = denied;
            r.send_docs = denied;
            r.send_games = denied;
            r.send_gifs = denied;
            r.send_inline = denied;
            r.send_photos = denied;
            r.send_polls = denied;
            r.send_roundvideos = denied;
            r.send_stickers = denied;
            r.send_videos = denied;
            r.send_voices = denied;
        }
        Ok(r)
    }
}

/// The hash of an invite link (pyrofork `INVITE_LINK_RE`).
fn invite_hash(link: &str) -> Option<String> {
    INVITE_LINK_RE
        .captures(link)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
}

fn pinned_of(full: &enums::messages::ChatFull) -> Option<i32> {
    let enums::messages::ChatFull::ChatFull(r) = full;
    match &r.full_chat {
        enums::ChatFull::ChatFull(f) => f.pinned_msg_id,
        enums::ChatFull::ChannelFull(f) => f.pinned_msg_id,
        enums::ChatFull::CommunityFull(_) => None,
    }
}

/// pyrofork `Chat._parse_chat(client, r.chats[0])`.
fn first_chat(answer: enums::Updates) -> Result<Chat, ClientError> {
    let chats = match answer {
        enums::Updates::Updates(u) => u.chats,
        enums::Updates::UpdatesCombined(u) => u.chats,
        _ => Vec::new(),
    };
    chats
        .first()
        .and_then(Chat::from_raw)
        .ok_or(ClientError::InvalidArgument(
            "Telegram answered without the chat",
        ))
}

fn not_a_chat() -> ClientError {
    ClientError::InvalidArgument("the peer is not a user, group or channel")
}
