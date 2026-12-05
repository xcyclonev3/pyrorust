//! The event log of a chat (pyrofork `types/user_and_chats/chat_event.py`,
//! `chat_event_filter.py` and `enums/chat_event_action.py`).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{
    Chat, ChatInviteLink, ChatMember, ChatPermissions, ForumTopic, Message, Photo, User,
};

/// What a chat event is about (pyrofork `enums.ChatEventAction`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatEventAction {
    /// The description changed.
    DescriptionChanged,
    /// The auto-delete timer changed.
    HistoryTtlChanged,
    /// The linked chat changed.
    LinkedChatChanged,
    /// The photo changed.
    PhotoChanged,
    /// The title changed.
    TitleChanged,
    /// The username changed.
    UsernameChanged,
    /// The default permissions changed.
    ChatPermissionsChanged,
    /// A message was deleted.
    MessageDeleted,
    /// A message was edited.
    MessageEdited,
    /// An invite link was edited.
    InviteLinkEdited,
    /// An invite link was revoked.
    InviteLinkRevoked,
    /// An invite link was deleted.
    InviteLinkDeleted,
    /// A member was invited.
    MemberInvited,
    /// A member joined.
    MemberJoined,
    /// A member left.
    MemberLeft,
    /// An administrator's privileges changed.
    AdministratorPrivilegesChanged,
    /// A member's permissions changed.
    MemberPermissionsChanged,
    /// A poll was stopped.
    PollStopped,
    /// Invites were enabled or disabled.
    InvitesEnabled,
    /// The history was hidden or shown to new members.
    HistoryHidden,
    /// Signatures were enabled or disabled.
    SignaturesEnabled,
    /// The slow mode changed.
    SlowModeChanged,
    /// A message was pinned.
    MessagePinned,
    /// A message was unpinned.
    MessageUnpinned,
    /// A forum topic was created.
    CreatedForumTopic,
    /// A forum topic was edited.
    EditedForumTopic,
    /// A forum topic was deleted.
    DeletedForumTopic,
    /// A member's tag changed.
    MemberTagChanged,
    /// An action pyrofork doesn't read: pyrofork's
    /// `"ChatEventAction.UNKNOWN-types.<constructor>"`, here the constructor
    /// (`"ChannelAdminLogEventActionChangeStickerSet"`, ...).
    Unknown(String),
}

/// An event of a chat's event log (pyrofork `ChatEvent`): its action and
/// the fields of that action.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatEvent {
    /// Its id.
    pub id: i64,
    /// When it happened (unix time).
    pub date: i32,
    /// Who did it (a user with only its id when it didn't come along).
    pub user: Option<User>,
    /// What it is about.
    pub action: ChatEventAction,
    /// The previous description.
    pub old_description: Option<String>,
    /// The new description.
    pub new_description: Option<String>,
    /// The previous auto-delete timer.
    pub old_history_ttl: Option<i32>,
    /// The new auto-delete timer.
    pub new_history_ttl: Option<i32>,
    /// The previous linked chat.
    pub old_linked_chat: Option<Box<Chat>>,
    /// The new linked chat.
    pub new_linked_chat: Option<Box<Chat>>,
    /// The previous photo.
    pub old_photo: Option<Photo>,
    /// The new photo.
    pub new_photo: Option<Photo>,
    /// The previous title.
    pub old_title: Option<String>,
    /// The new title.
    pub new_title: Option<String>,
    /// The previous username.
    pub old_username: Option<String>,
    /// The new username.
    pub new_username: Option<String>,
    /// The previous default permissions.
    pub old_chat_permissions: Option<ChatPermissions>,
    /// The new default permissions.
    pub new_chat_permissions: Option<ChatPermissions>,
    /// The deleted message.
    pub deleted_message: Option<Box<Message>>,
    /// The message before the edit.
    pub old_message: Option<Box<Message>>,
    /// The message after the edit.
    pub new_message: Option<Box<Message>>,
    /// The invited member.
    pub invited_member: Option<Box<ChatMember>>,
    /// The administrator before the change.
    pub old_administrator_privileges: Option<Box<ChatMember>>,
    /// The administrator after the change.
    pub new_administrator_privileges: Option<Box<ChatMember>>,
    /// The member before the change.
    pub old_member_permissions: Option<Box<ChatMember>>,
    /// The member after the change.
    pub new_member_permissions: Option<Box<ChatMember>>,
    /// The message of the stopped poll.
    pub stopped_poll: Option<Box<Message>>,
    /// Invites are enabled.
    pub invites_enabled: Option<bool>,
    /// The history is hidden from new members.
    pub history_hidden: Option<bool>,
    /// Signatures are enabled.
    pub signatures_enabled: Option<bool>,
    /// The previous slow mode delay.
    pub old_slow_mode: Option<i32>,
    /// The new slow mode delay.
    pub new_slow_mode: Option<i32>,
    /// The pinned message.
    pub pinned_message: Option<Box<Message>>,
    /// The unpinned message.
    pub unpinned_message: Option<Box<Message>>,
    /// The invite link before the edit.
    pub old_invite_link: Option<ChatInviteLink>,
    /// The invite link after the edit.
    pub new_invite_link: Option<ChatInviteLink>,
    /// The revoked invite link.
    pub revoked_invite_link: Option<ChatInviteLink>,
    /// The deleted invite link.
    pub deleted_invite_link: Option<ChatInviteLink>,
    /// The created forum topic (also the deleted one, as pyrofork).
    pub created_forum_topic: Option<ForumTopic>,
    /// The forum topic before the edit.
    pub old_forum_topic: Option<ForumTopic>,
    /// The forum topic after the edit.
    pub new_forum_topic: Option<ForumTopic>,
    /// The deleted forum topic (pyrofork never sets it).
    pub deleted_forum_topic: Option<ForumTopic>,
    /// The member whose tag changed.
    pub member_tag_user: Option<User>,
    /// The previous tag.
    pub old_member_tag: Option<String>,
    /// The new tag.
    pub new_member_tag: Option<String>,
}

/// The messages of an event, which pyrofork reads with `Message._parse`
/// (completed by the method, with the replied message and the like).
pub(crate) enum EventMessage {
    Deleted,
    Old,
    New,
    StoppedPoll,
    Pinned,
    Unpinned,
}

impl ChatEvent {
    /// A chat event with only its id, date, user and action.
    fn new(id: i64, date: i32, user: Option<User>, action: ChatEventAction) -> Self {
        ChatEvent {
            id,
            date,
            user,
            action,
            old_description: None,
            new_description: None,
            old_history_ttl: None,
            new_history_ttl: None,
            old_linked_chat: None,
            new_linked_chat: None,
            old_photo: None,
            new_photo: None,
            old_title: None,
            new_title: None,
            old_username: None,
            new_username: None,
            old_chat_permissions: None,
            new_chat_permissions: None,
            deleted_message: None,
            old_message: None,
            new_message: None,
            invited_member: None,
            old_administrator_privileges: None,
            new_administrator_privileges: None,
            old_member_permissions: None,
            new_member_permissions: None,
            stopped_poll: None,
            invites_enabled: None,
            history_hidden: None,
            signatures_enabled: None,
            old_slow_mode: None,
            new_slow_mode: None,
            pinned_message: None,
            unpinned_message: None,
            old_invite_link: None,
            new_invite_link: None,
            revoked_invite_link: None,
            deleted_invite_link: None,
            created_forum_topic: None,
            old_forum_topic: None,
            new_forum_topic: None,
            deleted_forum_topic: None,
            member_tag_user: None,
            old_member_tag: None,
            new_member_tag: None,
        }
    }

    /// pyrofork `ChatEvent._parse`, with the messages of the event parsed
    /// without the other messages they refer to; the raw messages are
    /// returned with where they go, for the method to complete them.
    pub(crate) fn from_raw<'a>(
        event: &'a enums::ChannelAdminLogEvent,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> (Self, Vec<(EventMessage, &'a enums::Message)>) {
        use enums::ChannelAdminLogEventAction as A;
        use ChatEventAction as E;
        let enums::ChannelAdminLogEvent::ChannelAdminLogEvent(event) = event;
        // pyrofork `User._parse_id`.
        let user = match users.get(&event.user_id) {
            None => Some(User {
                id: event.user_id,
                ..User::default()
            }),
            Some(u) => User::from_raw(u),
        };
        let mut out = ChatEvent::new(event.id, event.date, user, E::Unknown(String::new()));
        let mut messages = Vec::new();
        let chat = |id: &i64| chats.get(id).and_then(Chat::from_raw).map(Box::new);
        let member = |m: &enums::ChannelParticipant| {
            Some(Box::new(ChatMember::from_channel_participant(
                m, users, chats,
            )))
        };
        let link = |l: &enums::ExportedChatInvite| ChatInviteLink::from_raw(l, users);
        out.action = match &event.action {
            A::ChannelAdminLogEventActionChangeAbout(a) => {
                out.old_description = Some(a.prev_value.clone());
                out.new_description = Some(a.new_value.clone());
                E::DescriptionChanged
            }
            A::ChannelAdminLogEventActionChangeHistoryTTL(a) => {
                out.old_history_ttl = Some(a.prev_value);
                out.new_history_ttl = Some(a.new_value);
                E::HistoryTtlChanged
            }
            A::ChannelAdminLogEventActionChangeLinkedChat(a) => {
                out.old_linked_chat = chat(&a.prev_value);
                out.new_linked_chat = chat(&a.new_value);
                E::LinkedChatChanged
            }
            A::ChannelAdminLogEventActionChangePhoto(a) => {
                out.old_photo = Photo::from_raw(&a.prev_photo, None);
                out.new_photo = Photo::from_raw(&a.new_photo, None);
                E::PhotoChanged
            }
            A::ChannelAdminLogEventActionChangeTitle(a) => {
                out.old_title = Some(a.prev_value.clone());
                out.new_title = Some(a.new_value.clone());
                E::TitleChanged
            }
            A::ChannelAdminLogEventActionChangeUsername(a) => {
                out.old_username = Some(a.prev_value.clone());
                out.new_username = Some(a.new_value.clone());
                E::UsernameChanged
            }
            A::ChannelAdminLogEventActionDefaultBannedRights(a) => {
                out.old_chat_permissions = Some(ChatPermissions::from_raw(&a.prev_banned_rights));
                out.new_chat_permissions = Some(ChatPermissions::from_raw(&a.new_banned_rights));
                E::ChatPermissionsChanged
            }
            A::ChannelAdminLogEventActionDeleteMessage(a) => {
                messages.push((EventMessage::Deleted, &a.message));
                E::MessageDeleted
            }
            A::ChannelAdminLogEventActionEditMessage(a) => {
                messages.push((EventMessage::Old, &a.prev_message));
                messages.push((EventMessage::New, &a.new_message));
                E::MessageEdited
            }
            A::ChannelAdminLogEventActionParticipantInvite(a) => {
                out.invited_member = member(&a.participant);
                E::MemberInvited
            }
            A::ChannelAdminLogEventActionParticipantToggleAdmin(a) => {
                out.old_administrator_privileges = member(&a.prev_participant);
                out.new_administrator_privileges = member(&a.new_participant);
                E::AdministratorPrivilegesChanged
            }
            A::ChannelAdminLogEventActionParticipantToggleBan(a) => {
                out.old_member_permissions = member(&a.prev_participant);
                out.new_member_permissions = member(&a.new_participant);
                E::MemberPermissionsChanged
            }
            A::ChannelAdminLogEventActionStopPoll(a) => {
                messages.push((EventMessage::StoppedPoll, &a.message));
                E::PollStopped
            }
            A::ChannelAdminLogEventActionParticipantJoin => E::MemberJoined,
            A::ChannelAdminLogEventActionParticipantLeave => E::MemberLeft,
            A::ChannelAdminLogEventActionToggleInvites(a) => {
                out.invites_enabled = Some(a.new_value);
                E::InvitesEnabled
            }
            A::ChannelAdminLogEventActionTogglePreHistoryHidden(a) => {
                out.history_hidden = Some(a.new_value);
                E::HistoryHidden
            }
            A::ChannelAdminLogEventActionToggleSignatures(a) => {
                out.signatures_enabled = Some(a.new_value);
                E::SignaturesEnabled
            }
            A::ChannelAdminLogEventActionToggleSlowMode(a) => {
                out.old_slow_mode = Some(a.prev_value);
                out.new_slow_mode = Some(a.new_value);
                E::SlowModeChanged
            }
            A::ChannelAdminLogEventActionUpdatePinned(a) => {
                // Only regular messages can be pinned (pyrofork reads
                // `message.pinned`).
                if matches!(&a.message, enums::Message::Message(m) if m.pinned) {
                    messages.push((EventMessage::Pinned, &a.message));
                    E::MessagePinned
                } else {
                    messages.push((EventMessage::Unpinned, &a.message));
                    E::MessageUnpinned
                }
            }
            A::ChannelAdminLogEventActionExportedInviteEdit(a) => {
                out.old_invite_link = link(&a.prev_invite);
                out.new_invite_link = link(&a.new_invite);
                E::InviteLinkEdited
            }
            A::ChannelAdminLogEventActionExportedInviteRevoke(a) => {
                out.revoked_invite_link = link(&a.invite);
                E::InviteLinkRevoked
            }
            A::ChannelAdminLogEventActionExportedInviteDelete(a) => {
                out.deleted_invite_link = link(&a.invite);
                E::InviteLinkDeleted
            }
            A::ChannelAdminLogEventActionCreateTopic(a) => {
                out.created_forum_topic = Some(ForumTopic::from_raw(&a.topic));
                E::CreatedForumTopic
            }
            A::ChannelAdminLogEventActionEditTopic(a) => {
                out.old_forum_topic = Some(ForumTopic::from_raw(&a.prev_topic));
                out.new_forum_topic = Some(ForumTopic::from_raw(&a.new_topic));
                E::EditedForumTopic
            }
            A::ChannelAdminLogEventActionDeleteTopic(a) => {
                // pyrofork sets created_forum_topic here.
                out.created_forum_topic = Some(ForumTopic::from_raw(&a.topic));
                E::DeletedForumTopic
            }
            A::ChannelAdminLogEventActionParticipantEditRank(a) => {
                out.member_tag_user = users.get(&a.user_id).and_then(User::from_raw);
                out.old_member_tag = Some(a.prev_rank.clone());
                out.new_member_tag = Some(a.new_rank.clone());
                E::MemberTagChanged
            }
            other => E::Unknown(constructor_name(other)),
        };
        (out, messages)
    }

    /// Puts a parsed message of the event where it goes.
    pub(crate) fn set_message(&mut self, place: EventMessage, message: Message) {
        let message = Some(Box::new(message));
        match place {
            EventMessage::Deleted => self.deleted_message = message,
            EventMessage::Old => self.old_message = message,
            EventMessage::New => self.new_message = message,
            EventMessage::StoppedPoll => self.stopped_poll = message,
            EventMessage::Pinned => self.pinned_message = message,
            EventMessage::Unpinned => self.unpinned_message = message,
        }
    }
}

/// The constructor of an action, as its Debug form starts with it.
fn constructor_name(action: &enums::ChannelAdminLogEventAction) -> String {
    let debug = format!("{action:?}");
    debug
        .split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or_default()
        .to_string()
}

/// The kinds of events to read (pyrofork `ChatEventFilter`); none set means
/// every kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChatEventFilter {
    /// Restrictions, bans and their removal.
    pub new_restrictions: bool,
    /// Promotions and demotions.
    pub new_privileges: bool,
    /// Joins and invites.
    pub new_members: bool,
    /// Changes of the title, description, photo, username, ...
    pub chat_info: bool,
    /// Changes of the settings.
    pub chat_settings: bool,
    /// Changes of invite links.
    pub invite_links: bool,
    /// Deleted messages.
    pub deleted_messages: bool,
    /// Edited messages.
    pub edited_messages: bool,
    /// Pinned messages.
    pub pinned_messages: bool,
    /// Members who left.
    pub leaving_members: bool,
    /// Video chats.
    pub video_chats: bool,
    /// Changes of member tags.
    pub member_tags: bool,
}

impl ChatEventFilter {
    /// pyrofork `ChatEventFilter.write`.
    pub fn to_raw(self) -> enums::ChannelAdminLogEventsFilter {
        types::ChannelAdminLogEventsFilter {
            join: self.new_members,
            leave: self.leaving_members,
            invite: self.new_members,
            ban: self.new_restrictions,
            unban: self.new_restrictions,
            kick: self.new_restrictions,
            unkick: self.new_restrictions,
            promote: self.new_privileges,
            demote: self.new_privileges,
            info: self.chat_info,
            settings: self.chat_settings,
            pinned: self.pinned_messages,
            edit: self.edited_messages,
            delete: self.deleted_messages,
            group_call: self.video_chats,
            invites: self.invite_links,
            send: false,
            forums: false,
            sub_extend: false,
            edit_rank: self.member_tags,
        }
        .into()
    }
}
