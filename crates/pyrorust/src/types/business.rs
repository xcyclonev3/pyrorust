//! Business connections of bots (port of pyrofork `BotBusinessConnection`
//! and `BusinessBotRights`).

use std::collections::HashMap;

use pyrorust_tl::enums;

use crate::types::User;

/// What a business bot may do in the business account it is connected to
/// (pyrofork `BusinessBotRights`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(missing_docs)]
pub struct BusinessBotRights {
    pub can_reply: bool,
    pub can_read_messages: bool,
    pub can_delete_sent_messages: bool,
    pub can_delete_all_messages: bool,
    pub can_edit_name: bool,
    pub can_edit_bio: bool,
    pub can_edit_profile_photo: bool,
    pub can_edit_username: bool,
    pub can_view_gifts_and_stars: bool,
    pub can_convert_gifts_to_stars: bool,
    pub can_change_gift_settings: bool,
    pub can_transfer_and_upgrade_gifts: bool,
    pub can_transfer_stars: bool,
    pub can_manage_stories: bool,
}

impl BusinessBotRights {
    /// pyrofork `BusinessBotRights._parse`.
    pub fn from_raw(raw: &enums::BusinessBotRights) -> BusinessBotRights {
        let enums::BusinessBotRights::BusinessBotRights(r) = raw;
        BusinessBotRights {
            can_reply: r.reply,
            can_read_messages: r.read_messages,
            can_delete_sent_messages: r.delete_sent_messages,
            can_delete_all_messages: r.delete_received_messages,
            can_edit_name: r.edit_name,
            can_edit_bio: r.edit_bio,
            can_edit_profile_photo: r.edit_profile_photo,
            can_edit_username: r.edit_username,
            can_view_gifts_and_stars: r.view_gifts,
            can_convert_gifts_to_stars: r.sell_gifts,
            can_change_gift_settings: r.change_gift_settings,
            can_transfer_and_upgrade_gifts: r.transfer_and_upgrade_gifts,
            can_transfer_stars: r.transfer_stars,
            can_manage_stories: r.manage_stories,
        }
    }
}

/// A bot's connection to a business account (pyrofork
/// `BotBusinessConnection`): queries through it act on that account and go
/// to its data center.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotBusinessConnection {
    /// The connection's id (`business_connection_id` of the methods).
    pub bot_connection_id: String,
    /// The business account; only its id when the user didn't come along.
    pub user: User,
    /// The data center of the account.
    pub dc_id: i32,
    /// Unix time of the connection.
    pub date: i32,
    /// The bot may reply in the account's chats.
    pub can_reply: bool,
    /// The connection is disabled.
    pub is_disabled: bool,
    /// What the bot may do; `None` before Telegram sent rights.
    pub rights: Option<BusinessBotRights>,
}

impl BotBusinessConnection {
    /// pyrofork `BotBusinessConnection._parse`, with the user taken from
    /// `users` (pyrofork asks Telegram for a missing one: here it has only
    /// its id, D60).
    pub fn from_raw(
        raw: &enums::BotBusinessConnection,
        users: &HashMap<i64, enums::User>,
    ) -> BotBusinessConnection {
        let enums::BotBusinessConnection::BotBusinessConnection(c) = raw;
        let user = users
            .get(&c.user_id)
            .and_then(User::from_raw)
            .unwrap_or_else(|| User {
                id: c.user_id,
                ..User::default()
            });
        let rights = c.rights.as_ref().map(BusinessBotRights::from_raw);
        BotBusinessConnection {
            bot_connection_id: c.connection_id.clone(),
            user,
            dc_id: c.dc_id,
            date: c.date,
            // botBusinessConnection has no can_reply since its rights came.
            can_reply: rights.is_some_and(|r| r.can_reply),
            is_disabled: c.disabled,
            rights,
        }
    }
}

/// The gifts an account accepts (pyrofork `AcceptedGiftTypes`): all by
/// default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcceptedGiftTypes {
    /// Unlimited regular gifts.
    pub unlimited_gifts: bool,
    /// Limited regular gifts.
    pub limited_gifts: bool,
    /// Upgraded gifts, and the transfers of upgraded gifts.
    pub unique_gifts: bool,
    /// Telegram Premium subscriptions.
    pub premium_subscription: bool,
    /// Gifts from channels.
    pub gifts_from_channels: bool,
}

impl Default for AcceptedGiftTypes {
    fn default() -> Self {
        AcceptedGiftTypes {
            unlimited_gifts: true,
            limited_gifts: true,
            unique_gifts: true,
            premium_subscription: true,
            gifts_from_channels: true,
        }
    }
}

impl AcceptedGiftTypes {
    /// pyrofork `AcceptedGiftTypes._parse`: every gift without settings.
    pub fn from_raw(disallowed: Option<&enums::DisallowedGiftsSettings>) -> AcceptedGiftTypes {
        let Some(enums::DisallowedGiftsSettings::DisallowedGiftsSettings(d)) = disallowed else {
            return AcceptedGiftTypes::default();
        };
        AcceptedGiftTypes {
            unlimited_gifts: !d.disallow_unlimited_stargifts,
            limited_gifts: !d.disallow_limited_stargifts,
            unique_gifts: !d.disallow_unique_stargifts,
            premium_subscription: !d.disallow_premium_gifts,
            gifts_from_channels: !d.disallow_stargifts_from_channels,
        }
    }

    /// pyrofork `AcceptedGiftTypes.write`: no settings when every gift is
    /// accepted.
    pub(crate) fn to_raw(self) -> Option<enums::DisallowedGiftsSettings> {
        if self == AcceptedGiftTypes::default() {
            return None;
        }
        Some(
            pyrorust_tl::types::DisallowedGiftsSettings {
                disallow_unlimited_stargifts: !self.unlimited_gifts,
                disallow_limited_stargifts: !self.limited_gifts,
                disallow_unique_stargifts: !self.unique_gifts,
                disallow_premium_gifts: !self.premium_subscription,
                disallow_stargifts_from_channels: !self.gifts_from_channels,
            }
            .into(),
        )
    }
}
