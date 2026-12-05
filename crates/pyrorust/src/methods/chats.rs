//! Chats (pyrofork `methods/chats`: get_chat, restrict_chat_member,
//! set_chat_permissions, titles, descriptions, photos, pins, joining and
//! leaving, archiving, slow mode, usernames, join requests).

use std::sync::LazyLock;

use pyrorust_tl::{enums, functions, types};
use regex::Regex;

use crate::methods::messages::{GetMessagesOptions, MessageIds};
use crate::types::{Chat, ChatPermissions, ChatPreview, ChatShareTheme, Message};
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
        // The stories of a channel are read before its pinned message, a
        // user's after (pyrofork `_parse_full`).
        let (mut parsed, personal, pinned, stories) = match &peer {
            enums::InputPeer::InputPeerChannel(_) => {
                let full = self
                    .invoke(&functions::channels::GetFullChannel {
                        channel: input_channel(&peer).ok_or_else(not_a_chat)?,
                    })
                    .await?;
                let pinned = pinned_of(&full);
                let enums::messages::ChatFull::ChatFull(r) = &full;
                let stories = match &r.full_chat {
                    enums::ChatFull::ChannelFull(f) => f.stories.clone(),
                    _ => None,
                };
                let mut parsed = Chat::from_chat_full(&full);
                if let Some(stories) = &stories {
                    parsed.stories = self.full_chat_stories(stories).await?;
                }
                (parsed, None, pinned, None)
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
                (
                    Chat::from_user_full(&full),
                    personal,
                    pinned,
                    f.stories.clone(),
                )
            }
            enums::InputPeer::InputPeerChat(c) => {
                let full = self
                    .invoke(&functions::messages::GetFullChat { chat_id: c.chat_id })
                    .await?;
                let pinned = pinned_of(&full);
                (Chat::from_chat_full(&full), None, pinned, None)
            }
            _ => return Err(not_a_chat()),
        };
        // pyrofork parses the share theme's gift (its stickers' set names
        // read) before it reads the personal channel and pinned message.
        if let Some(ChatShareTheme::UniqueGift(gift)) = parsed.share_theme.as_deref_mut() {
            self.name_gift(gift).await;
        }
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
        if let Some(stories) = &stories {
            parsed.stories = self.full_chat_stories(stories).await?;
        }
        Ok(parsed)
    }

    /// The stories of a full user or channel (pyrofork `_parse_full`: each
    /// read with `Story._parse` and its requests). Boxed: a story may read a
    /// chat with get_chat.
    async fn full_chat_stories(
        &self,
        stories: &enums::PeerStories,
    ) -> Result<Vec<crate::types::StoryItem>, ClientError> {
        let enums::PeerStories::PeerStories(p) = stories;
        let owner = crate::methods::stories::Owner::of_peer(&p.peer);
        Box::pin(self.parse_stories(&p.stories, owner)).await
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
            enums::Chat::Chat(c) => Ok(PeerRef::Id(c.id.wrapping_neg())),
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

/// The updates of a join (pyrofork `get_join_updates`): a guard bot's
/// approval is an error.
fn join_updates(
    result: enums::messages::ChatInviteJoinResult,
) -> Result<enums::Updates, ClientError> {
    match result {
        enums::messages::ChatInviteJoinResult::ChatInviteJoinResultOk(r) => Ok(r.updates),
        enums::messages::ChatInviteJoinResult::ChatInviteJoinResultWebView(r) => {
            let bot = r
                .users
                .iter()
                .filter_map(crate::types::User::from_raw)
                .find(|u| u.id == r.bot_id)
                .map(Box::new);
            Err(ClientError::GuardBotApprovalRequired {
                bot_id: r.bot_id,
                query_id: r.query_id,
                bot,
            })
        }
    }
}

fn updates_chats(updates: &enums::Updates) -> &[enums::Chat] {
    match updates {
        enums::Updates::Updates(u) => &u.chats,
        enums::Updates::UpdatesCombined(u) => &u.chats,
        _ => &[],
    }
}

fn belongs_to_a_user() -> ClientError {
    ClientError::InvalidArgument("the chat id belongs to a user")
}

fn not_a_channel() -> ClientError {
    ClientError::InvalidArgument("the chat id belongs to a user or chat")
}

impl Client {
    /// Changes the title of a group, supergroup or channel (pyrofork
    /// `set_chat_title`).
    pub async fn set_chat_title(
        &self,
        chat: impl Into<PeerRef>,
        title: &str,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        match &peer {
            enums::InputPeer::InputPeerChat(c) => {
                self.invoke(&functions::messages::EditChatTitle {
                    chat_id: c.chat_id,
                    title: title.to_string(),
                })
                .await?;
            }
            enums::InputPeer::InputPeerChannel(_) => {
                self.invoke(&functions::channels::EditTitle {
                    channel: input_channel(&peer).ok_or_else(belongs_to_a_user)?,
                    title: title.to_string(),
                })
                .await?;
            }
            _ => return Err(belongs_to_a_user()),
        }
        Ok(true)
    }

    /// Changes the description of a group, supergroup or channel (pyrofork
    /// `set_chat_description`).
    pub async fn set_chat_description(
        &self,
        chat: impl Into<PeerRef>,
        description: &str,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        if !matches!(
            peer,
            enums::InputPeer::InputPeerChannel(_) | enums::InputPeer::InputPeerChat(_)
        ) {
            return Err(belongs_to_a_user());
        }
        self.invoke(&functions::messages::EditChatAbout {
            peer,
            about: description.to_string(),
        })
        .await?;
        Ok(true)
    }

    /// Removes the photo of a group, supergroup or channel (pyrofork
    /// `delete_chat_photo`).
    pub async fn delete_chat_photo(&self, chat: impl Into<PeerRef>) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        match &peer {
            enums::InputPeer::InputPeerChat(c) => {
                self.invoke(&functions::messages::EditChatPhoto {
                    chat_id: c.chat_id,
                    photo: enums::InputChatPhoto::InputChatPhotoEmpty,
                })
                .await?;
            }
            enums::InputPeer::InputPeerChannel(_) => {
                self.invoke(&functions::channels::EditPhoto {
                    channel: input_channel(&peer).ok_or_else(belongs_to_a_user)?,
                    photo: enums::InputChatPhoto::InputChatPhotoEmpty,
                })
                .await?;
            }
            _ => return Err(belongs_to_a_user()),
        }
        Ok(true)
    }

    /// Leaves a group, supergroup or channel, deleting a group's history
    /// too with `delete` (pyrofork `leave_chat`); nothing for a user. The
    /// update state of the chat is dropped first, as pyrofork.
    pub async fn leave_chat(
        &self,
        chat: impl Into<PeerRef>,
        delete: bool,
    ) -> Result<(), ClientError> {
        let chat = chat.into();
        let peer = self.resolve_peer(chat.clone()).await?;
        if !self.inner.config.skip_updates {
            if let PeerRef::Id(id) = chat {
                self.with_storage(|s| s.remove_state(id))??;
            }
        }
        match &peer {
            enums::InputPeer::InputPeerChannel(_) => {
                self.invoke(&functions::channels::LeaveChannel {
                    channel: input_channel(&peer).ok_or_else(belongs_to_a_user)?,
                })
                .await?;
            }
            enums::InputPeer::InputPeerChat(c) => {
                self.invoke(&functions::messages::DeleteChatUser {
                    revoke_history: false,
                    chat_id: c.chat_id,
                    user_id: enums::InputUser::InputUserSelf,
                })
                .await?;
                if delete {
                    self.invoke(&functions::messages::DeleteHistory {
                        just_clear: false,
                        revoke: false,
                        peer: peer.clone(),
                        max_id: 0,
                        min_date: None,
                        max_date: None,
                    })
                    .await?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Joins a group, supergroup or channel by id, username or invite link
    /// (pyrofork `join_chat`); a guard bot's approval is
    /// [`ClientError::GuardBotApprovalRequired`].
    pub async fn join_chat(&self, chat: impl Into<PeerRef>) -> Result<Chat, ClientError> {
        let chat = chat.into();
        let hash = match &chat {
            PeerRef::Name(name) => invite_hash(name),
            _ => None,
        };
        let updates = match hash {
            Some(hash) => join_updates(
                self.invoke(&functions::messages::ImportChatInvite { hash })
                    .await?,
            )?,
            None => {
                let peer = self.resolve_peer(chat).await?;
                join_updates(
                    self.invoke(&functions::channels::JoinChannel {
                        channel: input_channel(&peer).ok_or_else(not_a_channel)?,
                    })
                    .await?,
                )?
            }
        };
        updates_chats(&updates)
            .first()
            .and_then(Chat::from_raw)
            .ok_or(ClientError::UnexpectedAnswer("a join without its chat"))
    }

    /// Pins a message (pyrofork `pin_chat_message`): silently with
    /// `disable_notification`, for both users of a private chat with
    /// `both_sides`. The service message, when there is one.
    pub async fn pin_chat_message(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        disable_notification: bool,
        both_sides: bool,
        business_connection_id: Option<&str>,
    ) -> Result<Option<Message>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let answer = self
            .invoke_through(
                business_connection_id,
                &functions::messages::UpdatePinnedMessage {
                    silent: disable_notification,
                    unpin: false,
                    pm_oneside: !both_sides,
                    peer,
                    id: message_id,
                },
                None,
            )
            .await?;
        self.message_from_updates(&answer, false).await
    }

    /// Unpins a message, the last pinned one for 0 (pyrofork
    /// `unpin_chat_message`).
    pub async fn unpin_chat_message(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        business_connection_id: Option<&str>,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        self.invoke_through(
            business_connection_id,
            &functions::messages::UpdatePinnedMessage {
                silent: false,
                unpin: true,
                pm_oneside: false,
                peer,
                id: message_id,
            },
            None,
        )
        .await?;
        Ok(true)
    }

    /// Unpins every message of a chat, or of a topic (pyrofork
    /// `unpin_all_chat_messages`): pyrofork returns the answer's
    /// `pts_count`, so does this.
    pub async fn unpin_all_chat_messages(
        &self,
        chat: impl Into<PeerRef>,
        message_thread_id: Option<i32>,
    ) -> Result<i32, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let enums::messages::AffectedHistory::AffectedHistory(r) = self
            .invoke(&functions::messages::UnpinAllMessages {
                peer,
                top_msg_id: message_thread_id,
                saved_peer_id: None,
            })
            .await?;
        Ok(r.pts_count)
    }

    /// Sets the seconds between two messages of a member, `None` or 0 for
    /// none (pyrofork `set_slow_mode`).
    pub async fn set_slow_mode(
        &self,
        chat: impl Into<PeerRef>,
        seconds: Option<i32>,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        self.invoke(&functions::channels::ToggleSlowMode {
            channel: input_channel(&peer).ok_or_else(not_a_channel)?,
            seconds: seconds.unwrap_or(0),
        })
        .await?;
        Ok(true)
    }

    /// Turns content protection of a chat on or off (pyrofork
    /// `set_chat_protected_content`).
    pub async fn set_chat_protected_content(
        &self,
        chat: impl Into<PeerRef>,
        enabled: bool,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        self.invoke(&functions::messages::ToggleNoForwards {
            peer,
            enabled,
            request_msg_id: None,
        })
        .await?;
        Ok(true)
    }

    /// Marks a chat unread (pyrofork `mark_chat_unread`; pyrorust sends the
    /// inputDialogPeer the schema wants, D74).
    pub async fn mark_chat_unread(&self, chat: impl Into<PeerRef>) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        self.invoke(&functions::messages::MarkDialogUnread {
            unread: true,
            parent_peer: None,
            peer: types::InputDialogPeer { peer }.into(),
        })
        .await
    }

    /// Sets or removes (`None`) the username of a supergroup or channel
    /// (pyrofork `set_chat_username`).
    pub async fn set_chat_username(
        &self,
        chat: impl Into<PeerRef>,
        username: Option<&str>,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        self.invoke(&functions::channels::UpdateUsername {
            channel: input_channel(&peer).ok_or_else(not_a_channel)?,
            username: username.unwrap_or("").to_string(),
        })
        .await
    }

    async fn move_to_folder<P: Into<PeerRef>>(
        &self,
        chats: impl IntoIterator<Item = P>,
        folder_id: i32,
    ) -> Result<bool, ClientError> {
        let mut folder_peers = Vec::new();
        for chat in chats {
            folder_peers.push(
                types::InputFolderPeer {
                    peer: self.resolve_peer(chat).await?,
                    folder_id,
                }
                .into(),
            );
        }
        self.invoke(&functions::folders::EditPeerFolders { folder_peers })
            .await?;
        Ok(true)
    }

    /// Moves chats to the archive (pyrofork `archive_chats`).
    pub async fn archive_chats<P: Into<PeerRef>>(
        &self,
        chats: impl IntoIterator<Item = P>,
    ) -> Result<bool, ClientError> {
        self.move_to_folder(chats, 1).await
    }

    /// Moves chats out of the archive (pyrofork `unarchive_chats`).
    pub async fn unarchive_chats<P: Into<PeerRef>>(
        &self,
        chats: impl IntoIterator<Item = P>,
    ) -> Result<bool, ClientError> {
        self.move_to_folder(chats, 0).await
    }

    /// Deletes a channel (pyrofork `delete_channel`).
    pub async fn delete_channel(&self, chat: impl Into<PeerRef>) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        self.invoke(&functions::channels::DeleteChannel {
            channel: input_channel(&peer).ok_or_else(not_a_channel)?,
        })
        .await?;
        Ok(true)
    }

    /// Deletes a supergroup (pyrofork `delete_supergroup`).
    pub async fn delete_supergroup(&self, chat: impl Into<PeerRef>) -> Result<bool, ClientError> {
        self.delete_channel(chat).await
    }

    /// Turns join requests of a supergroup or channel on or off (pyrofork
    /// `set_chat_join_by_request`): a guard bot (only when turning them on)
    /// and whether the invite links get the setting too.
    pub async fn set_chat_join_by_request(
        &self,
        chat: impl Into<PeerRef>,
        enabled: bool,
        guard_bot: Option<PeerRef>,
        apply_to_invite_links: bool,
    ) -> Result<bool, ClientError> {
        let guard_bot = match guard_bot.filter(|_| enabled) {
            Some(bot) => {
                let peer = self.resolve_peer(bot).await?;
                Some(
                    input_user(&peer)
                        .ok_or(ClientError::InvalidArgument("the guard bot is not a user"))?,
                )
            }
            None => None,
        };
        let peer = self.resolve_peer(chat).await?;
        self.invoke(&functions::channels::ToggleJoinRequest {
            apply_to_invites: apply_to_invite_links,
            channel: input_channel(&peer).ok_or_else(not_a_channel)?,
            enabled,
            guard_bot,
        })
        .await?;
        Ok(true)
    }
}

fn not_a_user() -> ClientError {
    ClientError::InvalidArgument("the user id must belong to a user")
}

impl Client {
    async fn input_users<P: Into<PeerRef>>(
        &self,
        users: impl IntoIterator<Item = P>,
    ) -> Result<Vec<enums::InputUser>, ClientError> {
        let mut out = Vec::new();
        for user in users {
            let peer = self.resolve_peer(user).await?;
            out.push(input_user(&peer).ok_or_else(not_a_user)?);
        }
        Ok(out)
    }

    /// Makes a basic group with these users (pyrofork `create_group`; it
    /// reads the chat where messages.invitedUsers doesn't have it and fails,
    /// pyrorust reads it from the answer's updates, D75).
    pub async fn create_group<P: Into<PeerRef>>(
        &self,
        title: &str,
        users: impl IntoIterator<Item = P>,
    ) -> Result<Chat, ClientError> {
        let users = self.input_users(users).await?;
        let enums::messages::InvitedUsers::InvitedUsers(r) = self
            .invoke(&functions::messages::CreateChat {
                users,
                title: title.to_string(),
                ttl_period: None,
            })
            .await?;
        updates_chats(&r.updates)
            .first()
            .and_then(Chat::from_raw)
            .ok_or(ClientError::UnexpectedAnswer(
                "a new group without its chat",
            ))
    }

    async fn create_channel_kind(
        &self,
        title: &str,
        description: &str,
        broadcast: bool,
    ) -> Result<Chat, ClientError> {
        let answer = self
            .invoke(&functions::channels::CreateChannel {
                broadcast,
                megagroup: !broadcast,
                for_import: false,
                forum: false,
                title: title.to_string(),
                about: description.to_string(),
                geo_point: None,
                address: None,
                ttl_period: None,
            })
            .await?;
        updates_chats(&answer)
            .first()
            .and_then(Chat::from_raw)
            .ok_or(ClientError::UnexpectedAnswer(
                "a new channel without its chat",
            ))
    }

    /// Makes a channel (pyrofork `create_channel`).
    pub async fn create_channel(
        &self,
        title: &str,
        description: &str,
    ) -> Result<Chat, ClientError> {
        self.create_channel_kind(title, description, true).await
    }

    /// Makes a supergroup (pyrofork `create_supergroup`).
    pub async fn create_supergroup(
        &self,
        title: &str,
        description: &str,
    ) -> Result<Chat, ClientError> {
        self.create_channel_kind(title, description, false).await
    }

    /// Adds users to a chat (pyrofork `add_chat_members`): one request a
    /// user for a basic group, which forwards them up to `forward_limit` old
    /// messages (pyrofork's default 100), one for all in a supergroup or
    /// channel.
    pub async fn add_chat_members<P: Into<PeerRef>>(
        &self,
        chat: impl Into<PeerRef>,
        users: impl IntoIterator<Item = P>,
        forward_limit: i32,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        if let enums::InputPeer::InputPeerChat(c) = &peer {
            for user in users {
                let user = self.resolve_peer(user).await?;
                self.invoke(&functions::messages::AddChatUser {
                    chat_id: c.chat_id,
                    user_id: input_user(&user).ok_or_else(not_a_user)?,
                    fwd_limit: forward_limit,
                })
                .await?;
            }
        } else {
            let users = self.input_users(users).await?;
            self.invoke(&functions::channels::InviteToChannel {
                channel: input_channel(&peer).ok_or_else(not_a_channel)?,
                users,
            })
            .await?;
        }
        Ok(true)
    }

    /// The chats the account can send messages as in a chat (pyrofork
    /// `get_send_as_chats`).
    pub async fn get_send_as_chats(
        &self,
        chat: impl Into<PeerRef>,
    ) -> Result<Vec<Chat>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let enums::channels::SendAsPeers::SendAsPeers(r) = self
            .invoke(&functions::channels::GetSendAs {
                for_paid_reactions: false,
                for_live_stories: false,
                peer,
            })
            .await?;
        let users = super::chat_members::users_by_id(r.users);
        let chats: std::collections::HashMap<i64, enums::Chat> = r
            .chats
            .into_iter()
            .filter_map(|c| crate::client::raw_chat_id(&c).map(|id| (id, c)))
            .collect();
        Ok(r.peers
            .iter()
            .map(|p| {
                let enums::SendAsPeer::SendAsPeer(p) = p;
                // pyrofork: KeyError for a peer that didn't come along.
                Chat::from_peer(&p.peer, &users, &chats).unwrap_or_else(|| Chat::minimal(&p.peer))
            })
            .collect())
    }

    /// Sets the chat the account sends messages as in a chat (pyrofork
    /// `set_send_as_chat`).
    pub async fn set_send_as_chat(
        &self,
        chat: impl Into<PeerRef>,
        send_as: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let send_as = self.resolve_peer(send_as).await?;
        self.invoke(&functions::messages::SaveDefaultSendAs { peer, send_as })
            .await
    }

    /// Deletes a member's messages in a supergroup (pyrofork
    /// `delete_user_history`): false when nothing was deleted.
    pub async fn delete_user_history(
        &self,
        chat: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let participant = self.resolve_peer(user).await?;
        let enums::messages::AffectedHistory::AffectedHistory(r) = self
            .invoke(&functions::channels::DeleteParticipantHistory {
                channel: input_channel(&peer).ok_or_else(not_a_channel)?,
                participant,
            })
            .await?;
        Ok(r.pts_count != 0)
    }

    /// How many members of a chat are online (pyrofork
    /// `get_chat_online_count`).
    pub async fn get_chat_online_count(
        &self,
        chat: impl Into<PeerRef>,
    ) -> Result<i32, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let enums::ChatOnlines::ChatOnlines(r) = self
            .invoke(&functions::messages::GetOnlines { peer })
            .await?;
        Ok(r.onlines)
    }

    /// Makes a user the owner of a group, supergroup or channel, proven
    /// with the account's two-step verification password (pyrofork
    /// `transfer_chat_ownership`).
    pub async fn transfer_chat_ownership(
        &self,
        chat: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
        password: &str,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let user = self.resolve_peer(user).await?;
        if !matches!(
            peer,
            enums::InputPeer::InputPeerChannel(_) | enums::InputPeer::InputPeerChat(_)
        ) {
            return Err(ClientError::InvalidArgument(
                "the chat id must belong to a basic group, channel or supergroup",
            ));
        }
        let enums::InputPeer::InputPeerUser(_) = user else {
            return Err(not_a_user());
        };
        let password = self.password_check(password).await?;
        self.invoke(&functions::messages::EditChatCreator {
            peer,
            user_id: input_user(&user).ok_or_else(not_a_user)?,
            password,
        })
        .await?;
        Ok(true)
    }

    /// Sets a member's tag in a chat (pyrofork `set_chat_member_tag`).
    pub async fn set_chat_member_tag(
        &self,
        chat: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
        tag: &str,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let participant = self.resolve_peer(user).await?;
        self.invoke(&functions::messages::EditChatParticipantRank {
            peer,
            participant,
            rank: tag.to_string(),
        })
        .await?;
        Ok(true)
    }

    /// Who would own a chat after the account leaves it (pyrofork
    /// `get_chat_owner_after_leaving`).
    pub async fn get_chat_owner_after_leaving(
        &self,
        chat: impl Into<PeerRef>,
    ) -> Result<Option<crate::types::User>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        if !matches!(
            peer,
            enums::InputPeer::InputPeerChannel(_) | enums::InputPeer::InputPeerChat(_)
        ) {
            return Err(ClientError::InvalidArgument(
                "the chat id must belong to a basic group, supergroup or channel",
            ));
        }
        let user = self
            .invoke(&functions::messages::GetFutureChatCreatorAfterLeave { peer })
            .await?;
        Ok(crate::types::User::from_raw(&user))
    }
}
