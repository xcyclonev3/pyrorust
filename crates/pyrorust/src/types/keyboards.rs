//! Keyboards (port of pyrogram/types/bots_and_keyboards: InlineKeyboardMarkup,
//! InlineKeyboardButton(Buy), LoginUrl, ReplyKeyboardMarkup, KeyboardButton,
//! RequestPeerType*, ReplyKeyboardRemove, ForceReply; enums.ButtonStyle,
//! enums.PollType; types.ChatPrivileges).
//!
//! Buttons hold one action as an enum (pyrofork has one optional field per
//! action and fails when none is set): a button without an action cannot be
//! built. Reading follows pyrofork's `read`, writing its `write`.

use pyrorust_tl::{enums, types};

use crate::{ClientError, PeerRef};

/// The look of a button (pyrofork `enums.ButtonStyle`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ButtonStyle {
    /// The default look.
    Default,
    /// Dark blue.
    Primary,
    /// Red.
    Danger,
    /// Green.
    Success,
    /// Shown as a link: callback buttons of rich messages only.
    Link,
}

/// pyrofork `utils.parse_button_style`.
fn parse_style(style: &Option<enums::KeyboardButtonStyle>) -> (Option<ButtonStyle>, Option<i64>) {
    let Some(enums::KeyboardButtonStyle::KeyboardButtonStyle(s)) = style else {
        return (None, None);
    };
    let kind = if s.bg_primary {
        ButtonStyle::Primary
    } else if s.bg_danger {
        ButtonStyle::Danger
    } else if s.bg_success {
        ButtonStyle::Success
    } else {
        ButtonStyle::Default
    };
    (Some(kind), s.icon)
}

/// pyrofork `utils.get_button_style`: none for the default look.
fn write_style(
    style: Option<ButtonStyle>,
    icon: Option<i64>,
) -> Option<enums::KeyboardButtonStyle> {
    if matches!(style, None | Some(ButtonStyle::Default)) && icon.is_none() {
        return None;
    }
    Some(
        types::KeyboardButtonStyle {
            bg_primary: style == Some(ButtonStyle::Primary),
            bg_danger: style == Some(ButtonStyle::Danger),
            bg_success: style == Some(ButtonStyle::Success),
            icon,
        }
        .into(),
    )
}

/// A login button (pyrofork `types.LoginUrl`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LoginUrl {
    /// The URL opened with the user's authorization data.
    pub url: String,
    /// The button text in forwarded messages.
    pub forward_text: Option<String>,
    /// The bot that authorizes the user (this bot when `None`).
    pub bot_username: Option<String>,
    /// Ask for the permission to message the user.
    pub request_write_access: bool,
    /// The button id (in buttons read from messages).
    pub button_id: Option<i32>,
}

/// What an inline button does.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InlineButtonAction {
    /// Sends a callback query with `data` (1-64 bytes).
    Callback {
        /// The data.
        data: Vec<u8>,
        /// Ask for the 2FA password first.
        requires_password: bool,
    },
    /// Opens a URL.
    Url(String),
    /// Logs the user in on a website.
    LoginUrl(LoginUrl),
    /// Opens a user's profile.
    UserProfile(i64),
    /// Starts an inline query in a chat the user picks.
    SwitchInlineQuery(String),
    /// Starts an inline query in this chat.
    SwitchInlineQueryCurrentChat(String),
    /// Starts the message's game.
    Game,
    /// Opens a web app.
    WebApp(String),
    /// Copies a text.
    CopyText(String),
    /// Pays an invoice (pyrofork `InlineKeyboardButtonBuy`).
    Buy,
    /// Does nothing (shown disabled).
    Disabled,
}

/// An inline keyboard button (pyrofork `InlineKeyboardButton` / `InlineKeyboardButtonBuy`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineKeyboardButton {
    /// Label.
    pub text: String,
    /// What it does.
    pub action: InlineButtonAction,
    /// Look.
    pub style: Option<ButtonStyle>,
    /// A custom emoji shown on the button.
    pub icon_custom_emoji_id: Option<i64>,
}

impl InlineKeyboardButton {
    /// A button with an action and the default look.
    pub fn new(text: impl Into<String>, action: InlineButtonAction) -> Self {
        InlineKeyboardButton {
            text: text.into(),
            action,
            style: None,
            icon_custom_emoji_id: None,
        }
    }

    /// A callback button.
    pub fn callback(text: impl Into<String>, data: impl Into<Vec<u8>>) -> Self {
        Self::new(
            text,
            InlineButtonAction::Callback {
                data: data.into(),
                requires_password: false,
            },
        )
    }

    /// A URL button.
    pub fn url(text: impl Into<String>, url: impl Into<String>) -> Self {
        Self::new(text, InlineButtonAction::Url(url.into()))
    }

    /// The callback data, if any.
    pub fn callback_data(&self) -> Option<&[u8]> {
        match &self.action {
            InlineButtonAction::Callback { data, .. } => Some(data),
            _ => None,
        }
    }

    /// pyrofork `InlineKeyboardButton.read`. Input-only types (as sent) are
    /// read as what they send; a profile button of an unresolved user reads
    /// as disabled (pyrofork: a button without action).
    pub fn from_raw(raw: &enums::KeyboardInlineButton) -> Self {
        let enums::KeyboardInlineButton::KeyboardInlineButton(b) = raw;
        use enums::InlineButtonType as T;
        let action = match &b.r#type {
            T::InlineButtonTypeCallback(t) => InlineButtonAction::Callback {
                data: t.data.clone(),
                requires_password: t.requires_password,
            },
            T::InlineButtonTypeUrl(t) => InlineButtonAction::Url(t.url.clone()),
            T::InlineButtonTypeUrlAuth(t) => InlineButtonAction::LoginUrl(LoginUrl {
                url: t.url.clone(),
                forward_text: t.fwd_text.clone(),
                button_id: Some(t.button_id),
                ..LoginUrl::default()
            }),
            T::InputInlineButtonTypeUrlAuth(t) => InlineButtonAction::LoginUrl(LoginUrl {
                url: t.url.clone(),
                forward_text: t.fwd_text.clone(),
                request_write_access: t.request_write_access,
                ..LoginUrl::default()
            }),
            T::InlineButtonTypeUserProfile(t) => InlineButtonAction::UserProfile(t.user_id),
            T::InputInlineButtonTypeUserProfile(t) => match &t.user_id {
                enums::InputUser::InputUser(u) => InlineButtonAction::UserProfile(u.user_id),
                _ => InlineButtonAction::Disabled,
            },
            T::InlineButtonTypeSwitchInline(t) if t.same_peer => {
                InlineButtonAction::SwitchInlineQueryCurrentChat(t.query.clone())
            }
            T::InlineButtonTypeSwitchInline(t) => {
                InlineButtonAction::SwitchInlineQuery(t.query.clone())
            }
            T::InlineButtonTypeGame => InlineButtonAction::Game,
            T::InlineButtonTypeWebView(t) => InlineButtonAction::WebApp(t.url.clone()),
            T::InlineButtonTypeCopy(t) => InlineButtonAction::CopyText(t.copy_text.clone()),
            T::InlineButtonTypeBuy => InlineButtonAction::Buy,
            T::InlineButtonTypeDisabled => InlineButtonAction::Disabled,
        };
        let (style, icon_custom_emoji_id) = parse_style(&b.style);
        InlineKeyboardButton {
            text: b.text.clone(),
            action,
            style,
            icon_custom_emoji_id,
        }
    }

    /// pyrofork `InlineKeyboardButton.write`; `resolve` gives the input users
    /// of profile and login buttons.
    pub fn to_raw(
        &self,
        resolve: &dyn Fn(&PeerRef) -> Option<enums::InputUser>,
    ) -> Result<enums::KeyboardInlineButton, ClientError> {
        use InlineButtonAction as A;
        let user = |peer: PeerRef| {
            resolve(&peer).ok_or_else(|| ClientError::PeerNotFound(format!("{peer:?}")))
        };
        let kind: enums::InlineButtonType = match &self.action {
            A::Disabled => enums::InlineButtonType::InlineButtonTypeDisabled,
            A::Callback {
                data,
                requires_password,
            } => types::InlineButtonTypeCallback {
                requires_password: *requires_password,
                data: data.clone(),
            }
            .into(),
            A::Url(url) => types::InlineButtonTypeUrl { url: url.clone() }.into(),
            A::LoginUrl(login) => {
                let bot = match &login.bot_username {
                    Some(name) => PeerRef::from(name.as_str()),
                    None => PeerRef::Me,
                };
                types::InputInlineButtonTypeUrlAuth {
                    request_write_access: login.request_write_access,
                    fwd_text: login.forward_text.clone(),
                    url: login.url.clone(),
                    bot: Some(user(bot)?),
                }
                .into()
            }
            A::UserProfile(id) => types::InputInlineButtonTypeUserProfile {
                user_id: user(PeerRef::Id(*id))?,
            }
            .into(),
            A::SwitchInlineQuery(query) => types::InlineButtonTypeSwitchInline {
                same_peer: false,
                query: query.clone(),
                peer_types: None,
            }
            .into(),
            A::SwitchInlineQueryCurrentChat(query) => types::InlineButtonTypeSwitchInline {
                same_peer: true,
                query: query.clone(),
                peer_types: None,
            }
            .into(),
            A::Game => enums::InlineButtonType::InlineButtonTypeGame,
            A::WebApp(url) => types::InlineButtonTypeWebView { url: url.clone() }.into(),
            A::CopyText(text) => types::InlineButtonTypeCopy {
                copy_text: text.clone(),
            }
            .into(),
            A::Buy => enums::InlineButtonType::InlineButtonTypeBuy,
        };
        Ok(types::KeyboardInlineButton {
            style: write_style(self.style, self.icon_custom_emoji_id),
            text: self.text.clone(),
            r#type: kind,
        }
        .into())
    }
}

/// An inline keyboard (pyrofork `InlineKeyboardMarkup`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InlineKeyboardMarkup {
    /// Rows of buttons.
    pub inline_keyboard: Vec<Vec<InlineKeyboardButton>>,
    /// Also ask for a reply.
    pub force_reply: bool,
}

/// What a poll button asks for (pyrofork `enums.PollType` in `KeyboardButtonPollType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PollType {
    /// A regular poll.
    Regular,
    /// A quiz.
    Quiz,
}

/// An administrator's rights (pyrofork `types.ChatPrivileges`; its default
/// can manage the chat and nothing else, as pyrofork's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct ChatPrivileges {
    pub can_manage_chat: bool,
    pub can_delete_messages: bool,
    pub can_manage_video_chats: bool,
    pub can_restrict_members: bool,
    pub can_promote_members: bool,
    pub can_change_info: bool,
    pub can_post_messages: bool,
    pub can_edit_messages: bool,
    pub can_invite_users: bool,
    pub can_pin_messages: bool,
    pub can_manage_topics: bool,
    pub can_post_stories: bool,
    pub can_edit_stories: bool,
    pub can_delete_stories: bool,
    pub is_anonymous: bool,
    pub can_manage_direct_messages: bool,
    pub can_manage_tags: bool,
    pub can_send_welcome_messages: bool,
    pub can_edit_chat_list: bool,
}

impl Default for ChatPrivileges {
    fn default() -> Self {
        ChatPrivileges {
            can_manage_chat: true,
            can_delete_messages: false,
            can_manage_video_chats: false,
            can_restrict_members: false,
            can_promote_members: false,
            can_change_info: false,
            can_post_messages: false,
            can_edit_messages: false,
            can_invite_users: false,
            can_pin_messages: false,
            can_manage_topics: false,
            can_post_stories: false,
            can_edit_stories: false,
            can_delete_stories: false,
            is_anonymous: false,
            can_manage_direct_messages: false,
            can_manage_tags: false,
            can_send_welcome_messages: false,
            can_edit_chat_list: false,
        }
    }
}

impl ChatPrivileges {
    /// pyrofork `ChatPrivileges._parse`.
    pub fn from_raw(raw: &enums::ChatAdminRights) -> Self {
        let enums::ChatAdminRights::ChatAdminRights(r) = raw;
        ChatPrivileges {
            can_manage_chat: r.other,
            can_delete_messages: r.delete_messages,
            can_manage_video_chats: r.manage_call,
            can_restrict_members: r.ban_users,
            can_promote_members: r.add_admins,
            can_change_info: r.change_info,
            can_post_messages: r.post_messages,
            can_edit_messages: r.edit_messages,
            can_invite_users: r.invite_users,
            can_pin_messages: r.pin_messages,
            can_manage_topics: r.manage_topics,
            can_post_stories: r.post_stories,
            can_edit_stories: r.edit_stories,
            can_delete_stories: r.delete_stories,
            is_anonymous: r.anonymous,
            can_manage_direct_messages: r.manage_direct_messages,
            can_manage_tags: r.manage_ranks,
            can_send_welcome_messages: r.manage_welcome_messages,
            can_edit_chat_list: r.manage_linked_peers,
        }
    }

    /// pyrofork `KeyboardButton._write_privileges`.
    pub fn to_raw(&self) -> enums::ChatAdminRights {
        types::ChatAdminRights {
            change_info: self.can_change_info,
            post_messages: self.can_post_messages,
            edit_messages: self.can_edit_messages,
            delete_messages: self.can_delete_messages,
            ban_users: self.can_restrict_members,
            invite_users: self.can_invite_users,
            pin_messages: self.can_pin_messages,
            add_admins: self.can_promote_members,
            anonymous: self.is_anonymous,
            manage_call: self.can_manage_video_chats,
            other: self.can_manage_chat,
            manage_topics: self.can_manage_topics,
            post_stories: self.can_post_stories,
            edit_stories: self.can_edit_stories,
            delete_stories: self.can_delete_stories,
            manage_direct_messages: self.can_manage_direct_messages,
            manage_ranks: self.can_manage_tags,
            manage_linked_peers: self.can_edit_chat_list,
            manage_welcome_messages: self.can_send_welcome_messages,
        }
        .into()
    }
}

/// What the user shares (name, username, photo), asked by request buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestedFields {
    /// The name.
    pub name: bool,
    /// The username.
    pub username: bool,
    /// The photo.
    pub photo: bool,
}

impl Default for RequestedFields {
    /// pyrofork asks for all three by default.
    fn default() -> Self {
        RequestedFields {
            name: true,
            username: true,
            photo: true,
        }
    }
}

/// A button asking for users (pyrofork `RequestPeerTypeUser`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestPeerTypeUser {
    /// Shared back with this id.
    pub button_id: i32,
    /// Bots only (`Some(true)`), no bots (`Some(false)`) or any.
    pub is_bot: Option<bool>,
    /// Premium users only, or none, or any.
    pub is_premium: Option<bool>,
    /// How many users may be picked.
    pub max: i32,
    /// What is shared.
    pub requested: RequestedFields,
}

/// A button asking for a group (pyrofork `RequestPeerTypeChat`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct RequestPeerTypeChat {
    pub button_id: i32,
    pub is_creator: bool,
    pub is_bot_participant: bool,
    pub is_username: Option<bool>,
    pub is_forum: Option<bool>,
    pub max: i32,
    pub requested: RequestedFields,
    pub user_privileges: Option<ChatPrivileges>,
    pub bot_privileges: Option<ChatPrivileges>,
}

/// A button asking for a channel (pyrofork `RequestPeerTypeChannel`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct RequestPeerTypeChannel {
    pub button_id: i32,
    pub is_creator: bool,
    pub is_username: Option<bool>,
    pub max: i32,
    pub requested: RequestedFields,
    pub user_privileges: Option<ChatPrivileges>,
    pub bot_privileges: Option<ChatPrivileges>,
}

/// A button asking to create a bot managed by this one (pyrofork `RequestPeerTypeManagedBot`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct RequestPeerTypeManagedBot {
    pub button_id: i32,
    pub suggested_name: Option<String>,
    pub suggested_username: Option<String>,
}

/// What a reply keyboard button sends.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum KeyboardButtonKind {
    /// Its text.
    Text,
    /// The user's phone number.
    RequestContact,
    /// The user's location.
    RequestLocation,
    /// Users.
    RequestUser(RequestPeerTypeUser),
    /// A group.
    RequestChat(RequestPeerTypeChat),
    /// A channel.
    RequestChannel(RequestPeerTypeChannel),
    /// A new managed bot.
    RequestManagedBot(RequestPeerTypeManagedBot),
    /// Opens a web app.
    WebApp(String),
    /// A poll the user creates (of this type, or any).
    RequestPoll(Option<PollType>),
}

/// A reply keyboard button (pyrofork `KeyboardButton`, or a plain string).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardButton {
    /// Label (and the text sent, for text buttons).
    pub text: String,
    /// What it sends.
    pub kind: KeyboardButtonKind,
    /// Look.
    pub style: Option<ButtonStyle>,
    /// A custom emoji shown on the button.
    pub icon_custom_emoji_id: Option<i64>,
}

impl From<&str> for KeyboardButton {
    fn from(text: &str) -> Self {
        KeyboardButton::new(text, KeyboardButtonKind::Text)
    }
}

fn privileges(raw: &Option<enums::ChatAdminRights>) -> Option<ChatPrivileges> {
    raw.as_ref().map(ChatPrivileges::from_raw)
}

impl KeyboardButton {
    /// A button with the default look.
    pub fn new(text: impl Into<String>, kind: KeyboardButtonKind) -> Self {
        KeyboardButton {
            text: text.into(),
            kind,
            style: None,
            icon_custom_emoji_id: None,
        }
    }

    /// pyrofork `KeyboardButton.read` (plain strings become text buttons).
    pub fn from_raw(raw: &enums::KeyboardButton) -> Self {
        let enums::KeyboardButton::KeyboardButton(b) = raw;
        use enums::ButtonType as T;
        use KeyboardButtonKind as K;
        let kind = match &b.r#type {
            T::ButtonTypeRequestPoll(p) => K::RequestPoll(p.quiz.map(|quiz| {
                if quiz {
                    PollType::Quiz
                } else {
                    PollType::Regular
                }
            })),
            T::ButtonTypeRequestPhone => K::RequestContact,
            T::ButtonTypeRequestGeoLocation => K::RequestLocation,
            T::ButtonTypeSimpleWebView(w) => K::WebApp(w.url.clone()),
            T::ButtonTypeRequestPeer(r) => peer_kind(
                &r.peer_type,
                r.button_id,
                r.max_quantity,
                RequestedFields::default(),
            ),
            T::InputButtonTypeRequestPeer(r) => peer_kind(
                &r.peer_type,
                r.button_id,
                r.max_quantity,
                RequestedFields {
                    name: r.name_requested,
                    username: r.username_requested,
                    photo: r.photo_requested,
                },
            ),
            T::ButtonTypeDefault => K::Text,
        };
        let (style, icon_custom_emoji_id) = parse_style(&b.style);
        KeyboardButton {
            text: b.text.clone(),
            kind,
            style,
            icon_custom_emoji_id,
        }
    }

    /// pyrofork `KeyboardButton.write`.
    pub fn to_raw(&self) -> enums::KeyboardButton {
        use KeyboardButtonKind as K;
        let request =
            |button_id, peer_type: enums::RequestPeerType, max_quantity, f: RequestedFields| {
                enums::ButtonType::from(types::InputButtonTypeRequestPeer {
                    name_requested: f.name,
                    username_requested: f.username,
                    photo_requested: f.photo,
                    button_id,
                    peer_type,
                    max_quantity,
                })
            };
        let kind = match &self.kind {
            K::Text => enums::ButtonType::ButtonTypeDefault,
            K::RequestContact => enums::ButtonType::ButtonTypeRequestPhone,
            K::RequestLocation => enums::ButtonType::ButtonTypeRequestGeoLocation,
            K::RequestChannel(c) => request(
                c.button_id,
                types::RequestPeerTypeBroadcast {
                    creator: c.is_creator,
                    has_username: c.is_username,
                    user_admin_rights: c.user_privileges.map(|p| p.to_raw()),
                    bot_admin_rights: c.bot_privileges.map(|p| p.to_raw()),
                }
                .into(),
                c.max,
                c.requested,
            ),
            K::RequestChat(c) => request(
                c.button_id,
                types::RequestPeerTypeChat {
                    creator: c.is_creator,
                    bot_participant: c.is_bot_participant,
                    has_username: c.is_username,
                    forum: c.is_forum,
                    user_admin_rights: c.user_privileges.map(|p| p.to_raw()),
                    bot_admin_rights: c.bot_privileges.map(|p| p.to_raw()),
                }
                .into(),
                c.max,
                c.requested,
            ),
            K::RequestUser(u) => request(
                u.button_id,
                types::RequestPeerTypeUser {
                    bot: u.is_bot,
                    premium: u.is_premium,
                }
                .into(),
                u.max,
                u.requested,
            ),
            K::WebApp(url) => types::ButtonTypeSimpleWebView { url: url.clone() }.into(),
            K::RequestPoll(kind) => types::ButtonTypeRequestPoll {
                quiz: kind.map(|k| k == PollType::Quiz),
            }
            .into(),
            K::RequestManagedBot(b) => request(
                b.button_id,
                types::RequestPeerTypeCreateBot {
                    bot_managed: true,
                    suggested_name: b.suggested_name.clone(),
                    suggested_username: b.suggested_username.clone(),
                }
                .into(),
                1,
                RequestedFields::default(),
            ),
        };
        types::KeyboardButton {
            style: write_style(self.style, self.icon_custom_emoji_id),
            text: self.text.clone(),
            r#type: kind,
        }
        .into()
    }
}

fn peer_kind(
    peer_type: &enums::RequestPeerType,
    button_id: i32,
    max: i32,
    requested: RequestedFields,
) -> KeyboardButtonKind {
    use enums::RequestPeerType as R;
    match peer_type {
        R::RequestPeerTypeBroadcast(p) => {
            KeyboardButtonKind::RequestChannel(RequestPeerTypeChannel {
                button_id,
                is_creator: p.creator,
                is_username: p.has_username,
                max,
                requested,
                user_privileges: privileges(&p.user_admin_rights),
                bot_privileges: privileges(&p.bot_admin_rights),
            })
        }
        R::RequestPeerTypeChat(p) => KeyboardButtonKind::RequestChat(RequestPeerTypeChat {
            button_id,
            is_creator: p.creator,
            is_bot_participant: p.bot_participant,
            is_username: p.has_username,
            is_forum: p.forum,
            max,
            requested,
            user_privileges: privileges(&p.user_admin_rights),
            bot_privileges: privileges(&p.bot_admin_rights),
        }),
        R::RequestPeerTypeUser(p) => KeyboardButtonKind::RequestUser(RequestPeerTypeUser {
            button_id,
            is_bot: p.bot,
            is_premium: p.premium,
            max,
            requested,
        }),
        R::RequestPeerTypeCreateBot(p) => {
            KeyboardButtonKind::RequestManagedBot(RequestPeerTypeManagedBot {
                button_id,
                suggested_name: p.suggested_name.clone(),
                suggested_username: p.suggested_username.clone(),
            })
        }
    }
}

/// A reply keyboard (pyrofork `ReplyKeyboardMarkup`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[allow(missing_docs)]
pub struct ReplyKeyboardMarkup {
    pub keyboard: Vec<Vec<KeyboardButton>>,
    pub is_persistent: bool,
    pub resize_keyboard: bool,
    pub one_time_keyboard: bool,
    pub selective: bool,
    pub placeholder: Option<String>,
    pub force_reply: bool,
}

/// The keyboard of a message (pyrofork's four reply markup types).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplyMarkup {
    /// Buttons under the message.
    InlineKeyboard(InlineKeyboardMarkup),
    /// A custom keyboard.
    ReplyKeyboard(ReplyKeyboardMarkup),
    /// Removes the custom keyboard (pyrofork `ReplyKeyboardRemove`).
    ReplyKeyboardRemove {
        /// Only for the mentioned users / the replied user.
        selective: bool,
    },
    /// Asks for a reply (pyrofork `ForceReply`).
    ForceReply {
        /// Only for the mentioned users / the replied user.
        selective: bool,
        /// Placeholder of the input field.
        placeholder: Option<String>,
    },
}

impl ReplyMarkup {
    /// pyrofork's `read` of the four markups.
    pub fn from_raw(raw: &enums::ReplyMarkup) -> ReplyMarkup {
        use enums::ReplyMarkup as R;
        match raw {
            R::ReplyInlineMarkup(m) => ReplyMarkup::InlineKeyboard(InlineKeyboardMarkup {
                inline_keyboard: m
                    .rows
                    .iter()
                    .map(
                        |enums::KeyboardInlineButtonRow::KeyboardInlineButtonRow(r)| {
                            r.buttons
                                .iter()
                                .map(InlineKeyboardButton::from_raw)
                                .collect()
                        },
                    )
                    .collect(),
                force_reply: m.force_reply,
            }),
            R::ReplyKeyboardMarkup(m) => ReplyMarkup::ReplyKeyboard(ReplyKeyboardMarkup {
                keyboard: m
                    .rows
                    .iter()
                    .map(|enums::KeyboardButtonRow::KeyboardButtonRow(r)| {
                        r.buttons.iter().map(KeyboardButton::from_raw).collect()
                    })
                    .collect(),
                is_persistent: m.persistent,
                resize_keyboard: m.resize,
                one_time_keyboard: m.single_use,
                selective: m.selective,
                placeholder: m.placeholder.clone(),
                force_reply: m.force_reply,
            }),
            R::ReplyKeyboardHide(m) => ReplyMarkup::ReplyKeyboardRemove {
                selective: m.selective,
            },
            R::ReplyKeyboardForceReply(m) => ReplyMarkup::ForceReply {
                selective: m.selective,
                placeholder: m.placeholder.clone(),
            },
        }
    }

    /// The peers inline buttons need resolved before [`ReplyMarkup::to_raw`].
    pub fn peers(&self) -> Vec<PeerRef> {
        let ReplyMarkup::InlineKeyboard(k) = self else {
            return Vec::new();
        };
        k.inline_keyboard
            .iter()
            .flatten()
            .filter_map(|b| match &b.action {
                InlineButtonAction::UserProfile(id) => Some(PeerRef::Id(*id)),
                InlineButtonAction::LoginUrl(l) => Some(match &l.bot_username {
                    Some(name) => PeerRef::from(name.as_str()),
                    None => PeerRef::Me,
                }),
                _ => None,
            })
            .collect()
    }

    /// pyrofork's `write` of the four markups.
    pub fn to_raw(
        &self,
        resolve: &dyn Fn(&PeerRef) -> Option<enums::InputUser>,
    ) -> Result<enums::ReplyMarkup, ClientError> {
        Ok(match self {
            ReplyMarkup::InlineKeyboard(k) => {
                let mut rows = Vec::with_capacity(k.inline_keyboard.len());
                for row in &k.inline_keyboard {
                    let buttons = row
                        .iter()
                        .map(|b| b.to_raw(resolve))
                        .collect::<Result<Vec<_>, _>>()?;
                    rows.push(types::KeyboardInlineButtonRow { buttons }.into());
                }
                types::ReplyInlineMarkup {
                    force_reply: k.force_reply,
                    rows,
                }
                .into()
            }
            ReplyMarkup::ReplyKeyboard(k) => types::ReplyKeyboardMarkup {
                resize: k.resize_keyboard,
                single_use: k.one_time_keyboard,
                selective: k.selective,
                persistent: k.is_persistent,
                force_reply: k.force_reply,
                rows: k
                    .keyboard
                    .iter()
                    .map(|row| {
                        types::KeyboardButtonRow {
                            buttons: row.iter().map(KeyboardButton::to_raw).collect(),
                        }
                        .into()
                    })
                    .collect(),
                placeholder: k.placeholder.clone().filter(|p| !p.is_empty()),
            }
            .into(),
            ReplyMarkup::ReplyKeyboardRemove { selective } => types::ReplyKeyboardHide {
                selective: *selective,
            }
            .into(),
            ReplyMarkup::ForceReply {
                selective,
                placeholder,
            } => types::ReplyKeyboardForceReply {
                single_use: true,
                selective: *selective,
                placeholder: placeholder.clone().filter(|p| !p.is_empty()),
            }
            .into(),
        })
    }
}
