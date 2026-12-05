//! The parts of a full chat get_chat reads (pyrofork `ChatReactions`,
//! `BotVerification` and `CommunityChat`, D167; `ChatShareTheme`,
//! `ChatShareThemeEmoji` and `ChatShareThemeUniqueGift`, D169).

use std::collections::HashMap;

use pyrorust_tl::enums;

use crate::types::{Chat, Gift, MessageEntity, Reaction, User};

/// The reactions a chat allows (pyrofork `ChatReactions`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChatReactions {
    /// Every reaction is allowed.
    pub all_are_enabled: bool,
    /// Custom emoji too (with `all_are_enabled`).
    pub allow_custom_emoji: bool,
    /// The reactions allowed, when not all are (none: empty).
    pub reactions: Vec<Reaction>,
}

impl ChatReactions {
    /// pyrofork `ChatReactions._parse`: none when no reaction is allowed.
    pub fn from_raw(reactions: &enums::ChatReactions) -> Option<ChatReactions> {
        match reactions {
            enums::ChatReactions::ChatReactionsAll(r) => Some(ChatReactions {
                all_are_enabled: true,
                allow_custom_emoji: r.allow_custom,
                reactions: Vec::new(),
            }),
            enums::ChatReactions::ChatReactionsSome(r) => Some(ChatReactions {
                // pyrofork keeps a none for an empty reaction (D167).
                reactions: r.reactions.iter().filter_map(Reaction::from_raw).collect(),
                ..ChatReactions::default()
            }),
            enums::ChatReactions::ChatReactionsNone => None,
        }
    }
}

/// How a bot verified a chat (pyrofork `BotVerification`).
#[derive(Debug, Clone, PartialEq)]
pub struct BotVerification {
    /// The bot, when it came along.
    pub bot: Option<User>,
    /// The custom emoji of the verification's icon.
    pub custom_emoji_id: i64,
    /// What the verification says (none for an empty text).
    pub description: Option<String>,
    /// The entities of the description.
    pub description_entities: Vec<MessageEntity>,
}

impl BotVerification {
    /// pyrofork `BotVerification._parse`.
    pub fn from_raw(
        verification: &enums::BotVerification,
        users: &HashMap<i64, enums::User>,
    ) -> BotVerification {
        let enums::BotVerification::BotVerification(v) = verification;
        let enums::TextWithEntities::TextWithEntities(text) = &v.description;
        BotVerification {
            bot: users.get(&v.bot_id).and_then(User::from_raw),
            custom_emoji_id: v.icon,
            description: Some(text.text.clone()).filter(|t| !t.is_empty()),
            description_entities: text.entities.iter().map(MessageEntity::from_raw).collect(),
        }
    }
}

/// A chat of a community (pyrofork `CommunityChat`).
#[derive(Debug, Clone, PartialEq)]
pub struct CommunityChat {
    /// The chat.
    pub chat: Chat,
    /// The community's members can read its history.
    pub can_view_history: bool,
    /// It is hidden (only the administrators of the community are told).
    pub is_hidden: bool,
}

impl CommunityChat {
    /// pyrofork `CommunityChat._parse`: none for a chat that didn't come
    /// along.
    pub fn from_raw(
        peer: &enums::CommunityPeer,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Option<CommunityChat> {
        let enums::CommunityPeer::CommunityPeer(p) = peer;
        Some(CommunityChat {
            chat: Chat::from_peer(&p.peer, users, chats)?,
            can_view_history: p.can_view_history,
            is_hidden: p.visible == Some(false),
        })
    }
}

/// The theme of the screen sharing a link to a user or a chat (pyrofork
/// `ChatShareTheme`).
#[derive(Debug, Clone, PartialEq)]
pub enum ChatShareTheme {
    /// Emoji on a background (pyrofork `ChatShareThemeEmoji`).
    Emoji(ChatShareThemeEmoji),
    /// A unique gift the user or chat owns (pyrofork
    /// `ChatShareThemeUniqueGift`; its stickers' set names are read by
    /// get_chat).
    UniqueGift(Box<Gift>),
}

/// The theme with emoji placed on a background (pyrofork
/// `ChatShareThemeEmoji`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ChatShareThemeEmoji {
    /// The emoji.
    pub emojis: Vec<Reaction>,
    /// The background (see `get_chat_share_theme_backdrops`); none for the
    /// default one.
    pub background_backdrop_id: Option<i32>,
}

impl ChatShareTheme {
    /// pyrofork `ChatShareTheme._parse`: none for the default theme.
    pub fn from_raw(
        theme: &enums::ShareTheme,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Option<ChatShareTheme> {
        match theme {
            enums::ShareTheme::ShareThemeEmojiBackdrop(t) => {
                Some(ChatShareTheme::Emoji(ChatShareThemeEmoji {
                    emojis: t
                        .emojis
                        .iter()
                        .flatten()
                        .filter_map(Reaction::from_raw)
                        .collect(),
                    background_backdrop_id: t.backdrop_id,
                }))
            }
            enums::ShareTheme::ShareThemeGift(t) => Some(ChatShareTheme::UniqueGift(Box::new(
                Gift::from_raw(&t.stargift, users, chats),
            ))),
            enums::ShareTheme::ShareThemeDefault | enums::ShareTheme::InputShareThemeGift(_) => {
                None
            }
        }
    }
}
