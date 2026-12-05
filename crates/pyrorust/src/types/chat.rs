//! Chats (pyrofork `types.Chat` as its `_parse_*_chat` make it, `enums.ChatType`,
//! `ChatPhoto`, `Username`, `Restriction`, `ChatColor`, `enums.ReplyColor`,
//! `enums.ProfileColor`, `Birthday` and `ChatPreview`), and the full chat of
//! pyrofork's `Chat._parse_full`.

use std::collections::HashMap;

use pyrorust_tl::enums;

use crate::file_id::{FileId, FileLocation, FileType, FileUniqueId, PhotoSource, MAJOR, MINOR};
use crate::types::{
    BotVerification, BusinessInfo, ChatPermissions, ChatReactions, ChatShareTheme, CommunityChat,
    Document, Message, Photo, StoryItem, TonWalletCard, User,
};
use crate::utils::get_channel_id;

/// The kind of a chat (pyrofork `enums.ChatType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ChatType {
    /// A private chat with a user.
    Private,
    /// A private chat with a bot.
    Bot,
    /// A basic group (or a channel that is neither broadcast nor megagroup).
    Group,
    /// A supergroup.
    Supergroup,
    /// A broadcast channel.
    Channel,
    /// A supergroup with topics.
    Forum,
    /// The direct messages of a channel.
    Monoforum,
    /// A community: a group of supergroups, channels and chats with bots.
    Community,
}

/// pyrofork `_parse_channel_chat`: the type of a channel, in its order.
fn channel_type(c: &pyrorust_tl::types::Channel) -> ChatType {
    if c.monoforum {
        ChatType::Monoforum
    } else if c.forum {
        ChatType::Forum
    } else if c.megagroup {
        ChatType::Supergroup
    } else if c.broadcast {
        ChatType::Channel
    } else {
        ChatType::Group
    }
}

/// A chat's photo (pyrofork `ChatPhoto`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatPhoto {
    /// The file id of the small (160x160) photo, for downloads.
    pub small_file_id: String,
    /// Its unique id.
    pub small_photo_unique_id: String,
    /// The file id of the big (640x640) photo, for downloads.
    pub big_file_id: String,
    /// Its unique id.
    pub big_photo_unique_id: String,
    /// Whether the photo is animated.
    pub has_animation: bool,
    /// Whether it's a photo the user set for this account only.
    pub is_personal: bool,
    /// The stripped thumbnail's bytes (pyrofork `StrippedThumbnail.data`).
    pub minithumbnail: Option<Vec<u8>>,
}

impl ChatPhoto {
    /// pyrofork `ChatPhoto._parse` of a user's photo.
    pub fn from_user_photo(
        photo: &enums::UserProfilePhoto,
        peer_id: i64,
        peer_access_hash: i64,
    ) -> Option<Box<ChatPhoto>> {
        match photo {
            enums::UserProfilePhoto::UserProfilePhoto(p) => Some(Box::new(ChatPhoto::new(
                p.dc_id,
                p.photo_id,
                peer_id,
                peer_access_hash,
                p.has_video,
                p.personal,
                p.stripped_thumb.as_deref(),
            ))),
            enums::UserProfilePhoto::UserProfilePhotoEmpty => None,
        }
    }

    /// pyrofork `ChatPhoto._parse` of a group's or channel's photo.
    pub fn from_chat_photo(
        photo: &enums::ChatPhoto,
        peer_id: i64,
        peer_access_hash: i64,
    ) -> Option<Box<ChatPhoto>> {
        match photo {
            enums::ChatPhoto::ChatPhoto(p) => Some(Box::new(ChatPhoto::new(
                p.dc_id,
                p.photo_id,
                peer_id,
                peer_access_hash,
                p.has_video,
                false,
                p.stripped_thumb.as_deref(),
            ))),
            enums::ChatPhoto::ChatPhotoEmpty => None,
        }
    }

    /// pyrofork `chat_photo_file_ids`: both sizes share the unique id.
    fn new(
        dc_id: i32,
        photo_id: i64,
        peer_id: i64,
        peer_access_hash: i64,
        has_animation: bool,
        is_personal: bool,
        stripped_thumb: Option<&[u8]>,
    ) -> ChatPhoto {
        let file_id = |big| {
            FileId {
                major: MAJOR,
                minor: MINOR,
                file_type: FileType::ChatPhoto,
                dc_id,
                file_reference: Vec::new(),
                location: FileLocation::Photo {
                    media_id: photo_id,
                    access_hash: 0,
                    volume_id: 0,
                    source: PhotoSource::ChatPhoto {
                        big,
                        chat_id: peer_id,
                        chat_access_hash: peer_access_hash,
                        local_id: 0,
                    },
                },
            }
            .encode()
        };
        let unique = FileUniqueId::Document { media_id: photo_id }.encode();
        ChatPhoto {
            small_file_id: file_id(false),
            small_photo_unique_id: unique.clone(),
            big_file_id: file_id(true),
            big_photo_unique_id: unique,
            has_animation,
            is_personal,
            minithumbnail: stripped_thumb.filter(|t| !t.is_empty()).map(<[u8]>::to_vec),
        }
    }
}

/// One of the usernames of a user or chat (pyrofork `Username`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Username {
    /// The username.
    pub username: String,
    /// Whether it's the one the owner can edit.
    pub editable: bool,
    /// Whether it's shown.
    pub active: bool,
    /// Whether it can be deleted.
    pub deletable: bool,
    /// Whether it expired.
    pub expired: bool,
}

impl Username {
    /// pyrofork `Username._parse`.
    pub fn from_raw(username: &enums::Username) -> Username {
        let enums::Username::Username(u) = username;
        Username {
            username: u.username.clone(),
            editable: u.editable,
            active: u.active,
            deletable: u.deletable,
            expired: u.expired,
        }
    }
}

/// Why a user or chat is restricted on a platform (pyrofork `Restriction`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Restriction {
    /// The platform (`ios`, `android`, `all`, ...).
    pub platform: String,
    /// The reason (`porn`, ...).
    pub reason: String,
    /// The text to show.
    pub text: String,
}

impl Restriction {
    /// pyrofork `Restriction._parse`.
    pub fn from_raw(restriction: &enums::RestrictionReason) -> Restriction {
        let enums::RestrictionReason::RestrictionReason(r) = restriction;
        Restriction {
            platform: r.platform.clone(),
            reason: r.reason.clone(),
            text: r.text.clone(),
        }
    }
}

macro_rules! color_enum {
    ($(#[$doc:meta])* $name:ident { $($variant:ident = $value:literal,)* }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[allow(missing_docs)]
        pub enum $name {
            $($variant,)*
            /// A value pyrofork doesn't know (pyrofork fails, D72).
            Other(i32),
        }

        impl $name {
            /// The color of a raw value.
            pub fn from_value(value: i32) -> $name {
                match value {
                    $($value => $name::$variant,)*
                    other => $name::Other(other),
                }
            }

            /// The raw value.
            pub fn value(self) -> i32 {
                match self {
                    $($name::$variant => $value,)*
                    $name::Other(other) => other,
                }
            }
        }
    };
}

color_enum!(
    /// The color of a name and of replies (pyrofork `enums.ReplyColor`).
    ReplyColor {
        Red = 0,
        Orange = 1,
        Violet = 2,
        Green = 3,
        Cyan = 4,
        Blue = 5,
        Pink = 6,
        RedDarkRed = 7,
        OrangeDarkOrange = 8,
        VioletDarkViolet = 9,
        GreenDarkGreen = 10,
        CyanDarkCyan = 11,
        BlueDarkBlue = 12,
        PinkDarkPink = 13,
        BlueWhiteRed = 14,
        OrangeWhiteGreen = 15,
        GreenWhiteRed = 16,
        CyanWhiteGreen = 17,
        CyanYellowPink = 18,
        VioletYellowOrange = 19,
        BlueWhiteOrange = 20,
        Dynamic = 21,
    }
);

color_enum!(
    /// The color of a profile (pyrofork `enums.ProfileColor`).
    ProfileColor {
        Red = 0,
        Orange = 1,
        Violet = 2,
        Green = 3,
        Cyan = 4,
        Blue = 5,
        Pink = 6,
        Gray = 7,
        RedLightRed = 8,
        OrangeLightOrange = 9,
        VioletLightViolet = 10,
        GreenLightGreen = 11,
        CyanLightCyan = 12,
        BlueLightBlue = 13,
        PinkLightPink = 14,
        GrayLightGray = 15,
    }
);

/// A color of a user or chat (pyrofork `ChatColor`): a [`ReplyColor`] or a
/// [`ProfileColor`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChatColor<C> {
    /// The color; pyrofork gives none for color 0 (its value is falsy).
    pub color: Option<C>,
    /// The custom emoji of the background.
    pub background_emoji_id: Option<i64>,
}

impl<C> ChatColor<C> {
    fn from_raw(color: &enums::PeerColor, make: fn(i32) -> C) -> ChatColor<C> {
        match color {
            enums::PeerColor::PeerColor(c) => ChatColor {
                color: c.color.filter(|v| *v != 0).map(make),
                background_emoji_id: c.background_emoji_id,
            },
            enums::PeerColor::PeerColorCollectible(c) => ChatColor {
                color: None,
                background_emoji_id: Some(c.background_emoji_id),
            },
            // Only sent by clients; pyrofork finds neither field.
            enums::PeerColor::InputPeerColorCollectible(_) => ChatColor {
                color: None,
                background_emoji_id: None,
            },
        }
    }
}

impl ChatColor<ReplyColor> {
    /// pyrofork `ChatColor._parse`.
    pub fn reply(color: &enums::PeerColor) -> ChatColor<ReplyColor> {
        ChatColor::from_raw(color, ReplyColor::from_value)
    }
}

impl ChatColor<ProfileColor> {
    /// pyrofork `ChatColor._parse_profile_color`.
    pub fn profile(color: &enums::PeerColor) -> ChatColor<ProfileColor> {
        ChatColor::from_raw(color, ProfileColor::from_value)
    }
}

/// A chat: a private chat, a group, a supergroup or a channel, with the
/// fields of pyrofork's `_parse_user_chat`, `_parse_chat_chat`,
/// `_parse_channel_chat` and `_parse_community_chat`, and those `get_chat`
/// adds (pyrofork `_parse_full`).
#[derive(Debug, Clone, PartialEq)]
pub struct Chat {
    /// Bot API style id (users > 0, groups < 0, channels < -10^12).
    pub id: i64,
    /// Kind.
    pub kind: ChatType,
    /// Verified by Telegram.
    pub is_verified: bool,
    /// Restricted (see `restrictions`).
    pub is_restricted: bool,
    /// Made by the current user.
    pub is_creator: bool,
    /// Flagged as scam.
    pub is_scam: bool,
    /// Flagged as fake.
    pub is_fake: bool,
    /// Telegram's support.
    pub is_support: bool,
    /// Joining sends a join request.
    pub is_join_request: bool,
    /// Members must join to send messages.
    pub is_join_to_send: bool,
    /// Slow mode is on.
    pub is_slowmode_enabled: bool,
    /// A community collapsed in the chat list.
    pub is_collapsed: bool,
    /// Title, for groups and channels.
    pub title: Option<String>,
    /// Username, for users, supergroups and channels.
    pub username: Option<String>,
    /// The other usernames (pyrofork: `None` for none).
    pub usernames: Vec<Username>,
    /// First name, for private chats.
    pub first_name: Option<String>,
    /// Last name, for private chats.
    pub last_name: Option<String>,
    /// The chat's photo (boxed: chats are in every message).
    pub photo: Option<Box<ChatPhoto>>,
    /// The data center of the photo.
    pub dc_id: Option<i32>,
    /// Messages can't be forwarded or saved.
    pub has_protected_content: bool,
    /// How many members (groups and channels).
    pub members_count: Option<i32>,
    /// How many users ask to join.
    pub join_requests_count: Option<i32>,
    /// Why the chat is restricted (pyrofork: `None` for none).
    pub restrictions: Vec<Restriction>,
    /// What members may do by default.
    pub permissions: Option<ChatPermissions>,
    /// The color of the name and replies.
    pub reply_color: Option<ChatColor<ReplyColor>>,
    /// The color of the profile (users).
    pub profile_color: Option<ChatColor<ProfileColor>>,
    /// When the user's subscription to the channel ends (unix time).
    pub subscription_until_date: Option<i32>,
    /// The id of the community the chat belongs to.
    pub community_id: Option<i64>,
    /// The members' list is hidden (get_chat).
    pub is_participants_hidden: bool,
    /// Aggressive anti-spam is on (get_chat).
    pub is_antispam: bool,
    /// Paid reactions can be sent (get_chat).
    pub is_paid_reactions_available: bool,
    /// Gifts can be sent to the channel (get_chat).
    pub is_gifts_available: bool,
    /// Messages are translated automatically (get_chat; Telegram's full
    /// channel doesn't say, so pyrofork never sets it).
    pub is_auto_translation_enabled: bool,
    /// The user's bio (get_chat).
    pub bio: Option<String>,
    /// The group's or channel's description (get_chat).
    pub description: Option<String>,
    /// The chat folder (get_chat).
    pub folder_id: Option<i32>,
    /// The primary invite link (get_chat).
    pub invite_link: Option<String>,
    /// The pinned message (get_chat).
    pub pinned_message: Option<Box<Message>>,
    /// The sticker set's short name (get_chat).
    pub sticker_set_name: Option<String>,
    /// The sticker set can be changed (get_chat).
    pub can_set_sticker_set: bool,
    /// Seconds between two messages of a member (get_chat).
    pub slow_mode_delay: Option<i32>,
    /// The linked discussion group or channel (get_chat).
    pub linked_chat: Option<Box<Chat>>,
    /// The channel's direct messages (get_chat).
    pub linked_forum: Option<Box<Chat>>,
    /// The chat messages are sent as by default (get_chat).
    pub send_as_chat: Option<Box<Chat>>,
    /// The user's personal channel (get_chat).
    pub personal_chat: Option<Box<Chat>>,
    /// The user's birthday (get_chat).
    pub birthday: Option<Birthday>,
    /// How many reactions a message can have (get_chat).
    pub max_reaction_count: Option<i32>,
    /// How many gifts the user or channel has (get_chat).
    pub gifts_count: Option<i32>,
    /// How many administrators (get_chat).
    pub administrators_count: Option<i32>,
    /// How many banned members (get_chat).
    pub banned_members_count: Option<i32>,
    /// How many chats ask to join the community (get_chat).
    pub chat_requests_count: Option<i32>,
    /// The chat has welcome messages (get_chat).
    pub has_welcome_messages: bool,
    /// The bot guarding the chat (get_chat).
    pub guard_bot: Option<Box<User>>,
    /// Telegram warns about the user's unofficial app (get_chat).
    pub uses_unofficial_app: bool,
    /// The bot managing the user's account (get_chat).
    pub manager_bot: Option<Box<User>>,
    /// The card of the user's TON wallet (get_chat).
    pub ton_wallet_card: Option<Box<TonWalletCard>>,
    /// The reactions the group or channel allows (get_chat; none for none).
    pub available_reactions: Option<Box<ChatReactions>>,
    /// The bot verification of the channel (get_chat).
    pub bot_verification: Option<Box<BotVerification>>,
    /// The wallpaper's file, `wallpaper.jpg` (get_chat).
    pub wallpaper: Option<Box<Document>>,
    /// The community's chats (get_chat; pyrofork: `None` for none).
    pub community_chats: Vec<CommunityChat>,
    /// The user's business information (get_chat).
    pub business_info: Option<Box<BusinessInfo>>,
    /// The theme of the screen sharing a link to the user or channel
    /// (get_chat).
    pub share_theme: Option<Box<ChatShareTheme>>,
    /// The user's or channel's active stories (get_chat; pyrofork: `None`
    /// for none).
    pub stories: Vec<StoryItem>,
}

/// pyrofork `Chat._parse_community_id`.
pub(crate) fn community_id(raw: Option<i64>) -> Option<i64> {
    raw.filter(|id| *id != 0).map(get_channel_id)
}

impl Chat {
    /// A chat with only an id and a kind (pyrofork `Chat(id=..., type=...)`).
    pub fn new(id: i64, kind: ChatType) -> Chat {
        Chat {
            id,
            kind,
            is_verified: false,
            is_restricted: false,
            is_creator: false,
            is_scam: false,
            is_fake: false,
            is_support: false,
            is_join_request: false,
            is_join_to_send: false,
            is_slowmode_enabled: false,
            is_collapsed: false,
            title: None,
            username: None,
            usernames: Vec::new(),
            first_name: None,
            last_name: None,
            photo: None,
            dc_id: None,
            has_protected_content: false,
            members_count: None,
            join_requests_count: None,
            restrictions: Vec::new(),
            permissions: None,
            reply_color: None,
            profile_color: None,
            subscription_until_date: None,
            community_id: None,
            is_participants_hidden: false,
            is_antispam: false,
            is_paid_reactions_available: false,
            is_gifts_available: false,
            is_auto_translation_enabled: false,
            bio: None,
            description: None,
            folder_id: None,
            invite_link: None,
            pinned_message: None,
            sticker_set_name: None,
            can_set_sticker_set: false,
            slow_mode_delay: None,
            linked_chat: None,
            linked_forum: None,
            send_as_chat: None,
            personal_chat: None,
            birthday: None,
            max_reaction_count: None,
            gifts_count: None,
            administrators_count: None,
            banned_members_count: None,
            chat_requests_count: None,
            has_welcome_messages: false,
            guard_bot: None,
            uses_unofficial_app: false,
            manager_bot: None,
            ton_wallet_card: None,
            available_reactions: None,
            bot_verification: None,
            wallpaper: None,
            community_chats: Vec::new(),
            business_info: None,
            share_theme: None,
            stories: Vec::new(),
        }
    }

    /// The private chat with a parsed user: the fields a [`User`] keeps
    /// (use [`Chat::from_raw_user`] for the others).
    pub fn from_user(user: &User) -> Chat {
        Chat {
            title: None,
            username: user.username.clone(),
            first_name: user.first_name.clone(),
            last_name: user.last_name.clone(),
            is_verified: user.is_verified,
            is_restricted: user.is_restricted,
            is_scam: user.is_scam,
            is_fake: user.is_fake,
            is_support: user.is_support,
            dc_id: user.dc_id,
            ..Chat::new(
                user.id,
                if user.is_bot {
                    ChatType::Bot
                } else {
                    ChatType::Private
                },
            )
        }
    }

    /// The private chat with a user (pyrofork `_parse_user_chat`); `None`
    /// for an empty user.
    pub fn from_raw_user(user: &enums::User) -> Option<Chat> {
        let enums::User::User(u) = user else {
            return None;
        };
        let photo = u
            .photo
            .as_ref()
            .and_then(|p| ChatPhoto::from_user_photo(p, u.id, u.access_hash.unwrap_or(0)));
        let dc_id = match &u.photo {
            Some(enums::UserProfilePhoto::UserProfilePhoto(p)) => Some(p.dc_id),
            _ => None,
        };
        Some(Chat {
            is_verified: u.verified,
            is_restricted: u.restricted,
            is_scam: u.scam,
            is_fake: u.fake,
            is_support: u.support,
            username: u.username.clone(),
            first_name: u.first_name.clone(),
            last_name: u.last_name.clone(),
            photo,
            restrictions: u
                .restriction_reason
                .iter()
                .flatten()
                .map(Restriction::from_raw)
                .collect(),
            dc_id,
            reply_color: u.color.as_ref().map(ChatColor::reply),
            profile_color: u.profile_color.as_ref().map(ChatColor::profile),
            community_id: community_id(u.linked_community_id),
            ..Chat::new(
                u.id,
                if u.bot {
                    ChatType::Bot
                } else {
                    ChatType::Private
                },
            )
        })
    }

    /// Parses a raw chat, channel or community (pyrofork `_parse_chat_chat`,
    /// `_parse_channel_chat`, `_parse_community_chat`); `None` for an empty
    /// chat.
    pub fn from_raw(chat: &enums::Chat) -> Option<Chat> {
        Some(match chat {
            enums::Chat::Chat(c) => {
                let id = c.id.wrapping_neg();
                Chat {
                    title: Some(c.title.clone()),
                    is_creator: c.creator,
                    photo: ChatPhoto::from_chat_photo(&c.photo, id, 0),
                    permissions: c
                        .default_banned_rights
                        .as_ref()
                        .map(ChatPermissions::from_raw),
                    members_count: Some(c.participants_count),
                    dc_id: photo_dc(&c.photo),
                    has_protected_content: c.noforwards,
                    ..Chat::new(id, ChatType::Group)
                }
            }
            enums::Chat::ChatForbidden(c) => Chat {
                title: Some(c.title.clone()),
                ..Chat::new(c.id.wrapping_neg(), ChatType::Group)
            },
            enums::Chat::Channel(c) => {
                let id = get_channel_id(c.id);
                // The editable username is the username; the others follow
                // it (the first becomes the username when none is editable).
                let mut username = c.username.clone();
                let mut usernames = Vec::new();
                for u in c.usernames.iter().flatten() {
                    let u = Username::from_raw(u);
                    if u.editable {
                        username = Some(u.username);
                    } else {
                        usernames.push(u);
                    }
                }
                if username.is_none() && !usernames.is_empty() {
                    username = Some(usernames.remove(0).username);
                }
                Chat {
                    is_verified: c.verified,
                    is_restricted: c.restricted,
                    is_creator: c.creator,
                    is_scam: c.scam,
                    is_fake: c.fake,
                    is_join_request: c.join_request,
                    is_join_to_send: c.join_to_send,
                    is_slowmode_enabled: c.slowmode_enabled,
                    title: Some(c.title.clone()),
                    username,
                    usernames,
                    photo: ChatPhoto::from_chat_photo(&c.photo, id, c.access_hash.unwrap_or(0)),
                    restrictions: c
                        .restriction_reason
                        .iter()
                        .flatten()
                        .map(Restriction::from_raw)
                        .collect(),
                    permissions: c
                        .default_banned_rights
                        .as_ref()
                        .map(ChatPermissions::from_raw),
                    members_count: c.participants_count,
                    dc_id: photo_dc(&c.photo),
                    has_protected_content: c.noforwards,
                    reply_color: c.color.as_ref().map(ChatColor::reply),
                    subscription_until_date: c.subscription_until_date,
                    community_id: community_id(c.linked_community_id),
                    ..Chat::new(id, channel_type(c))
                }
            }
            enums::Chat::ChannelForbidden(c) => Chat {
                title: Some(c.title.clone()),
                ..Chat::new(
                    get_channel_id(c.id),
                    if c.monoforum {
                        ChatType::Monoforum
                    } else if c.megagroup {
                        ChatType::Supergroup
                    } else if c.broadcast {
                        ChatType::Channel
                    } else {
                        ChatType::Group
                    },
                )
            },
            enums::Chat::Community(c) => {
                let id = get_channel_id(c.id);
                Chat {
                    is_creator: c.creator,
                    is_collapsed: c.collapsed_in_dialogs,
                    title: Some(c.title.clone()),
                    photo: ChatPhoto::from_chat_photo(&c.photo, id, c.access_hash.unwrap_or(0)),
                    permissions: c
                        .default_banned_rights
                        .as_ref()
                        .map(ChatPermissions::from_raw),
                    dc_id: photo_dc(&c.photo),
                    ..Chat::new(id, ChatType::Community)
                }
            }
            enums::Chat::CommunityForbidden(c) => Chat {
                title: Some(c.title.clone()),
                ..Chat::new(get_channel_id(c.id), ChatType::Community)
            },
            enums::Chat::ChatEmpty(_) => return None,
        })
    }

    /// A chat with only an id and the most likely type (pyrofork `_parse_peer`
    /// with `fallback=True`, for peers that came without their chat).
    pub fn minimal(peer: &enums::Peer) -> Chat {
        match peer {
            enums::Peer::PeerUser(p) => Chat::new(p.user_id, ChatType::Private),
            enums::Peer::PeerChat(p) => Chat::new(p.chat_id.wrapping_neg(), ChatType::Group),
            enums::Peer::PeerChannel(p) => {
                Chat::new(get_channel_id(p.channel_id), ChatType::Supergroup)
            }
        }
    }

    /// The chat of a peer, from the users and chats that came with it.
    pub fn from_peer(
        peer: &enums::Peer,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Option<Chat> {
        match peer {
            enums::Peer::PeerUser(p) => users.get(&p.user_id).and_then(Chat::from_raw_user),
            enums::Peer::PeerChat(p) => chats.get(&p.chat_id).and_then(Chat::from_raw),
            enums::Peer::PeerChannel(p) => chats.get(&p.channel_id).and_then(Chat::from_raw),
        }
    }
}

/// The data center of a chat photo (pyrofork `getattr(photo, "dc_id", None)`).
fn photo_dc(photo: &enums::ChatPhoto) -> Option<i32> {
    match photo {
        enums::ChatPhoto::ChatPhoto(p) => Some(p.dc_id),
        enums::ChatPhoto::ChatPhotoEmpty => None,
    }
}

/// A user's birthday (pyrofork `Birthday`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Birthday {
    /// Day of the month.
    pub day: i32,
    /// Month.
    pub month: i32,
    /// Year, when the user shows it.
    pub year: Option<i32>,
}

impl Birthday {
    /// pyrofork `Birthday._parse`.
    pub fn from_raw(birthday: &enums::Birthday) -> Birthday {
        let enums::Birthday::Birthday(b) = birthday;
        Birthday {
            day: b.day,
            month: b.month,
            year: b.year,
        }
    }

    /// pyrofork `Birthday.write`.
    pub fn to_raw(&self) -> enums::Birthday {
        pyrorust_tl::types::Birthday {
            day: self.day,
            month: self.month,
            year: self.year,
        }
        .into()
    }
}

/// A chat the user can join by an invite link but isn't in (pyrofork
/// `ChatPreview`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChatPreview {
    /// The title.
    pub title: String,
    /// `Group`, `Channel` or `Supergroup` (pyrofork: the strings "group",
    /// "channel", "supergroup").
    pub kind: ChatType,
    /// How many members.
    pub members_count: i32,
    /// The chat's photo.
    pub photo: Option<Photo>,
    /// Some of the members.
    pub members: Vec<User>,
}

impl ChatPreview {
    /// pyrofork `ChatPreview._parse`.
    pub fn from_raw(invite: &pyrorust_tl::types::ChatInvite) -> ChatPreview {
        ChatPreview {
            title: invite.title.clone(),
            kind: if !invite.channel {
                ChatType::Group
            } else if invite.broadcast {
                ChatType::Channel
            } else {
                ChatType::Supergroup
            },
            members_count: invite.participants_count,
            photo: Photo::from_raw(&invite.photo, None),
            members: invite
                .participants
                .iter()
                .flatten()
                .filter_map(User::from_raw)
                .collect(),
        }
    }
}

/// pyrofork `Chat._parse_user`: the user of an id, from the users if it's
/// there; none for no id.
fn user_of(id: Option<i64>, users: &HashMap<i64, enums::User>) -> Option<Box<User>> {
    let id = id.filter(|id| *id != 0)?;
    Some(Box::new(
        users
            .get(&id)
            .and_then(User::from_raw)
            .unwrap_or_else(|| User {
                id,
                ..User::default()
            }),
    ))
}

impl Chat {
    /// The private chat of a full user (pyrofork `Chat._parse_full` of a
    /// `users.UserFull`), without what get_chat asks Telegram for (the
    /// personal channel and the pinned message).
    pub fn from_user_full(full: &enums::users::UserFull) -> Chat {
        let enums::users::UserFull::UserFull(r) = full;
        let enums::UserFull::UserFull(f) = &r.full_user;
        let users = by_id(&r.users);
        // pyrofork: KeyError for a user that didn't come along (D73).
        let mut chat = users
            .get(&f.id)
            .and_then(Chat::from_raw_user)
            .unwrap_or_else(|| Chat::new(f.id, ChatType::Private));
        chat.bio = f.about.clone();
        chat.folder_id = f.folder_id;
        chat.business_info = BusinessInfo::from_user_full(f, &users).map(Box::new);
        chat.birthday = f.birthday.as_ref().map(Birthday::from_raw);
        chat.gifts_count = f.stargifts_count;
        // Like TDLib: protected if either user turned the protection on.
        chat.has_protected_content = f.noforwards_my_enabled || f.noforwards_peer_enabled;
        chat.uses_unofficial_app = f.unofficial_security_risk;
        chat.manager_bot = user_of(f.bot_manager_id, &users);
        let chats: HashMap<i64, enums::Chat> = r
            .chats
            .iter()
            .map(|c| (raw_chat_id(c), c.clone()))
            .collect();
        chat.share_theme = share_theme(f.share_theme.as_ref(), &users, &chats);
        chat.ton_wallet_card = f
            .wallet_card
            .as_ref()
            .map(|c| Box::new(TonWalletCard::from_raw(c)));
        chat.wallpaper = wallpaper(f.wallpaper.as_ref());
        chat
    }

    /// A full group, channel or community (pyrofork `Chat._parse_full` of a
    /// `messages.ChatFull`), without the pinned message get_chat asks for.
    pub fn from_chat_full(full: &enums::messages::ChatFull) -> Chat {
        let enums::messages::ChatFull::ChatFull(r) = full;
        let users = by_id(&r.users);
        let chats: HashMap<i64, &enums::Chat> =
            r.chats.iter().map(|c| (raw_chat_id(c), c)).collect();
        let parsed = |id: i64, fallback: Chat| {
            chats
                .get(&id)
                .and_then(|c| Chat::from_raw(c))
                .unwrap_or(fallback)
        };
        let (mut chat, invite, reactions_limit, reactions) = match &r.full_chat {
            enums::ChatFull::CommunityFull(f) => {
                let mut chat = parsed(f.id, Chat::new(get_channel_id(f.id), ChatType::Community));
                chat.description = Some(f.about.clone()).filter(|a| !a.is_empty());
                let owned: HashMap<i64, enums::Chat> =
                    chats.iter().map(|(id, c)| (*id, (*c).clone())).collect();
                chat.community_chats = f
                    .linked_peers
                    .iter()
                    .filter_map(|p| CommunityChat::from_raw(p, &users, &owned))
                    .collect();
                chat.administrators_count = f.admins_count;
                chat.banned_members_count = f.kicked_count;
                chat.chat_requests_count = f.peer_link_requests_pending;
                return chat;
            }
            enums::ChatFull::ChatFull(f) => {
                let mut chat = parsed(f.id, Chat::new(f.id.wrapping_neg(), ChatType::Group));
                chat.description = Some(f.about.clone()).filter(|a| !a.is_empty());
                chat.has_welcome_messages = f.has_welcome_messages;
                if let enums::ChatParticipants::ChatParticipants(p) = &f.participants {
                    chat.members_count = Some(p.participants.len() as i32);
                }
                chat.join_requests_count = f.requests_pending;
                (
                    chat,
                    f.exported_invite.as_ref(),
                    f.reactions_limit,
                    f.available_reactions.as_ref(),
                )
            }
            enums::ChatFull::ChannelFull(f) => {
                let raw = chats.get(&f.id);
                let mut chat = parsed(f.id, Chat::new(get_channel_id(f.id), ChatType::Supergroup));
                chat.members_count = f.participants_count;
                chat.join_requests_count = f.requests_pending;
                chat.slow_mode_delay = f.slowmode_seconds;
                chat.description = Some(f.about.clone()).filter(|a| !a.is_empty());
                chat.can_set_sticker_set = f.can_set_stickers;
                chat.sticker_set_name = f.stickerset.as_ref().map(|s| {
                    let enums::StickerSet::StickerSet(s) = s;
                    s.short_name.clone()
                });
                chat.is_participants_hidden = f.participants_hidden;
                chat.is_antispam = f.antispam;
                chat.is_paid_reactions_available = f.paid_reactions_available;
                chat.is_gifts_available = f.stargifts_available;
                chat.gifts_count = f.stargifts_count;
                chat.folder_id = f.folder_id;
                chat.administrators_count = f.admins_count;
                chat.banned_members_count = f.kicked_count;
                chat.has_welcome_messages = f.has_welcome_messages;
                chat.guard_bot = user_of(f.guard_bot_id, &users);
                let owned: HashMap<i64, enums::Chat> =
                    chats.iter().map(|(id, c)| (*id, (*c).clone())).collect();
                chat.share_theme = share_theme(f.share_theme.as_ref(), &users, &owned);
                chat.linked_chat = f
                    .linked_chat_id
                    .and_then(|id| chats.get(&id))
                    .and_then(|c| Chat::from_raw(c))
                    .map(Box::new);
                let monoforum = match raw {
                    Some(enums::Chat::Channel(c)) => c.linked_monoforum_id,
                    _ => None,
                };
                chat.linked_forum = monoforum
                    .and_then(|id| chats.get(&id))
                    .and_then(|c| Chat::from_raw(c))
                    .map(Box::new);
                // pyrofork: KeyError for a chat that didn't come along (D73).
                chat.send_as_chat = f
                    .default_send_as
                    .as_ref()
                    .and_then(|p| Chat::from_peer(p, &users, &owned))
                    .map(Box::new);
                chat.wallpaper = wallpaper(f.wallpaper.as_ref());
                chat.bot_verification = f
                    .bot_verification
                    .as_ref()
                    .map(|v| Box::new(BotVerification::from_raw(v, &users)));
                (
                    chat,
                    f.exported_invite.as_ref(),
                    f.reactions_limit,
                    f.available_reactions.as_ref(),
                )
            }
        };
        if let Some(enums::ExportedChatInvite::ChatInviteExported(i)) = invite {
            chat.invite_link = Some(i.link.clone());
        }
        chat.max_reaction_count = reactions_limit;
        chat.available_reactions = reactions.and_then(ChatReactions::from_raw).map(Box::new);
        chat
    }
}

fn share_theme(
    theme: Option<&enums::ShareTheme>,
    users: &HashMap<i64, enums::User>,
    chats: &HashMap<i64, enums::Chat>,
) -> Option<Box<ChatShareTheme>> {
    ChatShareTheme::from_raw(theme?, users, chats).map(Box::new)
}

/// pyrofork's wallpaper of a full chat: the file of a wallpaper that has
/// one, named `wallpaper.jpg`.
fn wallpaper(wallpaper: Option<&enums::WallPaper>) -> Option<Box<Document>> {
    match wallpaper? {
        enums::WallPaper::WallPaper(w) => match &w.document {
            enums::Document::Document(d) => Some(Box::new(Document::from_document(
                d,
                Some("wallpaper.jpg".into()),
            ))),
            enums::Document::DocumentEmpty(_) => None,
        },
        enums::WallPaper::WallPaperNoFile(_) => None,
    }
}

fn by_id(users: &[enums::User]) -> HashMap<i64, enums::User> {
    users
        .iter()
        .map(|u| {
            let id = match u {
                enums::User::User(x) => x.id,
                enums::User::UserEmpty(x) => x.id,
            };
            (id, u.clone())
        })
        .collect()
}

fn raw_chat_id(chat: &enums::Chat) -> i64 {
    match chat {
        enums::Chat::ChatEmpty(x) => x.id,
        enums::Chat::Chat(x) => x.id,
        enums::Chat::ChatForbidden(x) => x.id,
        enums::Chat::Channel(x) => x.id,
        enums::Chat::ChannelForbidden(x) => x.id,
        enums::Chat::Community(x) => x.id,
        enums::Chat::CommunityForbidden(x) => x.id,
    }
}

/// A backdrop of the share themes of chats (pyrofork
/// `ChatShareThemeBackdrop`); colors are RGB.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatShareThemeBackdrop {
    /// Its identifier.
    pub id: i32,
    /// Its name.
    pub name: String,
    /// The color of the center.
    pub center_color: i32,
    /// The color of the edges.
    pub edge_color: i32,
    /// The color of the pattern.
    pub pattern_color: i32,
    /// The color of texts.
    pub text_color: i32,
}

impl ChatShareThemeBackdrop {
    /// pyrofork `ChatShareThemeBackdrop._parse`.
    pub fn from_raw(backdrop: &enums::ShareThemeBackdropOption) -> Self {
        let enums::ShareThemeBackdropOption::ShareThemeBackdropOption(b) = backdrop;
        ChatShareThemeBackdrop {
            id: b.backdrop_id,
            name: b.name.clone(),
            center_color: b.center_color,
            edge_color: b.edge_color,
            pattern_color: b.pattern_color,
            text_color: b.text_color,
        }
    }
}
