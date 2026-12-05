//! Users (pyrofork `types.User`, D180).

use pyrorust_tl::enums;

use super::chat::community_id;
use super::{ChatColor, ChatPhoto, EmojiStatus, ProfileColor, ReplyColor, Restriction, Username};

/// When a user was last online (pyrofork `enums.UserStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UserStatus {
    /// Online now.
    Online,
    /// Offline (with the time last seen).
    Offline,
    /// Recently (hidden time).
    Recently,
    /// Within a week.
    LastWeek,
    /// Within a month.
    LastMonth,
    /// Long ago (or unknown).
    LongAgo,
}

/// pyrofork `User._parse_status`: (status, last online, next offline).
fn parse_status(
    status: Option<&enums::UserStatus>,
    is_bot: bool,
) -> (Option<UserStatus>, Option<i32>, Option<i32>) {
    use enums::UserStatus as S;
    let (status, date) = match status {
        Some(S::UserStatusOnline(s)) => (UserStatus::Online, Some(s.expires)),
        Some(S::UserStatusOffline(s)) => (UserStatus::Offline, Some(s.was_online)),
        Some(S::UserStatusRecently(_)) => (UserStatus::Recently, None),
        Some(S::UserStatusLastWeek(_)) => (UserStatus::LastWeek, None),
        Some(S::UserStatusLastMonth(_)) => (UserStatus::LastMonth, None),
        _ => (UserStatus::LongAgo, None),
    };
    if is_bot {
        return (None, None, None);
    }
    match status {
        UserStatus::Online => (Some(status), None, date),
        UserStatus::Offline => (Some(status), date, None),
        _ => (Some(status), None, None),
    }
}

/// A Telegram user or bot.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct User {
    /// Unique identifier.
    pub id: i64,
    /// The logged-in account.
    pub is_self: bool,
    /// In your contacts.
    pub is_contact: bool,
    /// Mutual contact.
    pub is_mutual_contact: bool,
    /// Deleted account.
    pub is_deleted: bool,
    /// A bot.
    pub is_bot: bool,
    /// Verified by Telegram.
    pub is_verified: bool,
    /// Restricted.
    pub is_restricted: bool,
    /// Flagged as scam.
    pub is_scam: bool,
    /// Flagged as fake.
    pub is_fake: bool,
    /// Telegram support.
    pub is_support: bool,
    /// Telegram Premium.
    pub is_premium: bool,
    /// First name.
    pub first_name: Option<String>,
    /// Last name.
    pub last_name: Option<String>,
    /// Main username: the editable one, else the first other one.
    pub username: Option<String>,
    /// The other usernames (pyrofork's `None` for none is empty).
    pub usernames: Vec<Username>,
    /// IETF language tag.
    pub language_code: Option<String>,
    /// Phone number.
    pub phone_number: Option<String>,
    /// Data center of the profile photo.
    pub dc_id: Option<i32>,
    /// When last online (none for bots).
    pub status: Option<UserStatus>,
    /// Unix time last seen, for offline users.
    pub last_online_date: Option<i32>,
    /// Unix time the online status expires, for online users.
    pub next_offline_date: Option<i32>,
    /// Frozen: it has a verification icon (pyrofork's `frozen_icon`).
    pub is_frozen: bool,
    /// Only contacts or Premium users can write to it.
    pub is_contacts_only: bool,
    /// A bot that can be connected to a business account.
    pub is_bot_business: bool,
    /// Its emoji status.
    pub emoji_status: Option<Box<EmojiStatus>>,
    /// Its profile photo.
    pub photo: Option<Box<ChatPhoto>>,
    /// Why it's restricted.
    pub restrictions: Vec<Restriction>,
    /// The color of its name and replies.
    pub reply_color: Option<ChatColor<ReplyColor>>,
    /// The color of its profile.
    pub profile_color: Option<ChatColor<ProfileColor>>,
    /// A bot's monthly users.
    pub active_users: Option<i32>,
    /// The custom emoji of its verification icon.
    pub frozen_icon: Option<i64>,
    /// The community it's linked to.
    pub community_id: Option<i64>,
    /// A bot with topics (none for users, as the following).
    pub has_topics: Option<bool>,
    /// A bot with topics that lets users create them.
    pub allows_users_to_create_topics: Option<bool>,
    /// A bot that can manage other bots.
    pub can_manage_bots: Option<bool>,
    /// A bot that answers guest queries.
    pub supports_guest_queries: Option<bool>,
    /// A guard bot.
    pub is_guard_bot: Option<bool>,
    /// A bot that can be added to groups.
    pub can_join_groups: Option<bool>,
    /// A bot that reads every message of its groups.
    pub can_read_all_group_messages: Option<bool>,
    /// A bot with inline mode (it has a placeholder, even an empty one).
    pub supports_inline_queries: Option<bool>,
    /// The placeholder of a bot's inline queries (none for an empty one).
    pub inline_query_placeholder: Option<String>,
    /// A bot that asks for the location of inline queries.
    pub needs_inline_query_location: Option<bool>,
    /// A bot with a main web app.
    pub has_main_web_app: Option<bool>,
    /// A bot whose topics are in a sidebar.
    pub has_topic_sidebar: Option<bool>,
}

impl User {
    /// The user `id` of `users`, or, when it didn't come along, a user with
    /// only its id; `None` for a deleted user (pyrofork `User._parse_id`).
    pub(crate) fn from_id(
        users: &std::collections::HashMap<i64, enums::User>,
        id: i64,
    ) -> Option<User> {
        match users.get(&id) {
            Some(user) => User::from_raw(user),
            None => Some(User {
                id,
                ..User::default()
            }),
        }
    }

    /// Parses a raw user (`None` for `userEmpty`, as pyrofork).
    pub fn from_raw(user: &enums::User) -> Option<User> {
        let enums::User::User(u) = user else {
            return None;
        };
        // The editable username is the username; the others follow it
        // (the first becomes the username when none is editable).
        let mut username = u.username.clone();
        let mut usernames = Vec::new();
        for n in u.usernames.iter().flatten() {
            let n = Username::from_raw(n);
            if n.editable {
                username = Some(n.username);
            } else {
                usernames.push(n);
            }
        }
        if username.is_none() && !usernames.is_empty() {
            username = Some(usernames.remove(0).username);
        }
        let dc_id = match &u.photo {
            Some(enums::UserProfilePhoto::UserProfilePhoto(p)) => Some(p.dc_id),
            _ => None,
        };
        let (status, last_online_date, next_offline_date) = parse_status(u.status.as_ref(), u.bot);
        let bot = |flag: bool| u.bot.then_some(flag);
        Some(User {
            id: u.id,
            is_self: u.is_self,
            is_contact: u.contact,
            is_mutual_contact: u.mutual_contact,
            is_deleted: u.deleted,
            is_bot: u.bot,
            is_verified: u.verified,
            is_restricted: u.restricted,
            is_scam: u.scam,
            is_fake: u.fake,
            is_support: u.support,
            is_premium: u.premium,
            first_name: u.first_name.clone(),
            last_name: u.last_name.clone(),
            username,
            usernames,
            language_code: u.lang_code.clone(),
            phone_number: u.phone.clone(),
            dc_id,
            status,
            last_online_date,
            next_offline_date,
            is_frozen: u.bot_verification_icon.is_some_and(|i| i != 0),
            is_contacts_only: u.contact_require_premium,
            is_bot_business: u.bot_business,
            emoji_status: u
                .emoji_status
                .as_ref()
                .and_then(EmojiStatus::from_raw)
                .map(Box::new),
            photo: u
                .photo
                .as_ref()
                .and_then(|p| ChatPhoto::from_user_photo(p, u.id, u.access_hash.unwrap_or(0))),
            restrictions: u
                .restriction_reason
                .iter()
                .flatten()
                .map(Restriction::from_raw)
                .collect(),
            reply_color: u.color.as_ref().map(ChatColor::reply),
            profile_color: u.profile_color.as_ref().map(ChatColor::profile),
            active_users: u.bot_active_users,
            frozen_icon: u.bot_verification_icon,
            community_id: community_id(u.linked_community_id),
            // As TDLib's userTypeBot: users manage the topics of bots
            // that have topics and allow it.
            has_topics: bot(u.bot_forum_view),
            allows_users_to_create_topics: bot(u.bot_forum_view && u.bot_forum_can_manage_topics),
            can_manage_bots: bot(u.bot_can_manage_bots),
            supports_guest_queries: bot(u.bot_guestchat),
            is_guard_bot: bot(u.bot_guard),
            can_join_groups: bot(!u.bot_nochats),
            can_read_all_group_messages: bot(u.bot_chat_history),
            supports_inline_queries: bot(u.bot_inline_placeholder.is_some()),
            inline_query_placeholder: u
                .bot_inline_placeholder
                .clone()
                .filter(|p| u.bot && !p.is_empty()),
            needs_inline_query_location: bot(u.bot_inline_geo),
            has_main_web_app: bot(u.bot_has_main_app),
            has_topic_sidebar: bot(u.bot_forum_sidebar),
        })
    }

    /// pyrofork `User._parse_user_status`: a user with only an id and status.
    pub fn from_status_update(update: &pyrorust_tl::types::UpdateUserStatus) -> User {
        let (status, last_online_date, next_offline_date) =
            parse_status(Some(&update.status), false);
        User {
            id: update.user_id,
            status,
            last_online_date,
            next_offline_date,
            ..User::default()
        }
    }

    /// First and last name.
    pub fn full_name(&self) -> String {
        match (&self.first_name, &self.last_name) {
            (Some(f), Some(l)) => format!("{f} {l}"),
            (Some(f), None) => f.clone(),
            (None, Some(l)) => l.clone(),
            (None, None) => String::new(),
        }
    }
}
