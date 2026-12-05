//! Gift service messages, gift crafting results, Premium gift codes and
//! gifted Premium (pyrofork `Gift._parse_action`,
//! `types/payments/craft_gift_result.py`, `gift_code.py`,
//! `checked_gift_code.py`, `gifted_premium.py` and
//! `enums/craft_gift_result_type.py`, `gift_for_resale_order.py`).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{Chat, Gift, MessageEntity, User};
use crate::utils::raw_peer_id;

/// pyrofork `utils.get_premium_duration_month_count` (TDLib's): the months
/// of a Premium duration in days, 0 when it isn't a whole number of months.
pub fn premium_month_count(day_count: i32) -> i32 {
    let months = (day_count / 30).max(1);
    if months * 30 + months / 3 + months / 12 == day_count || day_count % 30 == 0 {
        months
    } else {
        0
    }
}

/// pyrofork `utils.parse_text_with_entities`: an empty text is none.
fn text(message: Option<&enums::TextWithEntities>) -> (Option<String>, Vec<MessageEntity>) {
    match message {
        Some(enums::TextWithEntities::TextWithEntities(t)) => (
            Some(t.text.clone()).filter(|t| !t.is_empty()),
            t.entities.iter().map(MessageEntity::from_raw).collect(),
        ),
        None => (None, Vec::new()),
    }
}

impl Gift {
    /// pyrofork `Gift._parse_action`: the gift of a messageActionStarGift
    /// or messageActionStarGiftUnique service message (`None` for other
    /// actions).
    pub fn from_action(
        message: &types::MessageService,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Option<Gift> {
        // pyrofork reads the action's saved_id (an attribute every action has).
        let saved = |id: Option<i64>| id.and_then(|id| i32::try_from(id).ok());
        let mut gift = match &message.action {
            enums::MessageAction::MessageActionStarGift(a) => {
                let mut gift = Gift::from_raw(&a.gift, users, chats);
                (gift.caption, gift.caption_entities) = text(a.message.as_ref());
                gift.is_name_hidden = Some(a.name_hidden);
                gift.is_saved = Some(a.saved);
                gift.is_converted = Some(a.converted);
                gift.is_upgraded = Some(a.upgraded);
                gift.is_refunded = Some(a.refunded);
                gift.can_upgrade = Some(a.can_upgrade);
                gift.convert_price = a.convert_stars;
                gift.upgrade_price = a.upgrade_stars;
                gift.message_id = saved(a.saved_id);
                gift.upgrade_message_id = a.upgrade_msg_id;
                gift
            }
            enums::MessageAction::MessageActionStarGiftUnique(a) => {
                let mut gift = Gift::from_raw(&a.gift, users, chats);
                (gift.caption, gift.caption_entities) = text(a.message.as_ref());
                gift.is_name_hidden = Some(a.name_hidden);
                gift.is_upgraded = Some(a.upgrade);
                gift.is_transferred = Some(a.transferred);
                gift.is_saved = Some(a.saved);
                gift.is_refunded = Some(a.refunded);
                gift.can_export_at = a.can_export_at.filter(|d| *d != 0);
                gift.can_craft_at = a.can_craft_at.filter(|d| *d != 0);
                gift.transfer_price = a.transfer_stars;
                gift.message_id = saved(a.saved_id);
                gift.upgrade_message_id = Some(message.id);
                if a.craft {
                    gift.is_crafted = Some(true);
                }
                gift
            }
            _ => return None,
        };
        gift.date = Some(message.date).filter(|d| *d != 0);
        Some(gift)
    }
}

/// How a gift crafting ended (pyrofork `CraftGiftResultType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftGiftResultType {
    /// A new gift was crafted.
    Success,
    /// Too early: [`CraftGiftResult::retry_after`] seconds are left.
    TooEarly,
    /// A gift can't be used for crafting.
    InvalidGift,
    /// The crafting failed (the gifts are lost).
    Fail,
}

/// The result of [`crate::Client::craft_gift`] (pyrofork `CraftGiftResult`).
#[derive(Debug, Clone, PartialEq)]
pub struct CraftGiftResult {
    /// How it ended.
    pub kind: CraftGiftResultType,
    /// The crafted gift.
    pub gift: Option<Box<Gift>>,
    /// The crafted gift's owned gift id (its message id).
    pub owned_gift_id: Option<String>,
    /// The seconds to wait (too early).
    pub retry_after: Option<u64>,
}

impl CraftGiftResult {
    fn of(kind: CraftGiftResultType) -> Self {
        CraftGiftResult {
            kind,
            gift: None,
            owned_gift_id: None,
            retry_after: None,
        }
    }

    /// pyrofork `CraftGiftResult._parse`: a failure update, else the
    /// service message of the crafted gift; `None` without either.
    pub fn from_updates(updates: &enums::Updates) -> Option<Self> {
        use enums::Updates as U;
        let (list, users, chats): (Vec<&enums::Update>, &[enums::User], &[enums::Chat]) =
            match updates {
                U::UpdateShort(u) => (vec![&u.update], &[], &[]),
                U::Updates(u) => (u.updates.iter().collect(), &u.users, &u.chats),
                U::UpdatesCombined(u) => (u.updates.iter().collect(), &u.users, &u.chats),
                _ => (Vec::new(), &[], &[]),
            };
        if list
            .iter()
            .any(|u| matches!(u, enums::Update::UpdateStarGiftCraftFail))
        {
            return Some(Self::of(CraftGiftResultType::Fail));
        }
        let users: HashMap<i64, enums::User> = users
            .iter()
            .map(|u| match u {
                enums::User::User(x) => (x.id, u.clone()),
                enums::User::UserEmpty(x) => (x.id, u.clone()),
            })
            .collect();
        let chats: HashMap<i64, enums::Chat> = chats
            .iter()
            .filter_map(|c| crate::client::raw_chat_id(c).map(|id| (id, c.clone())))
            .collect();
        list.iter().find_map(|u| {
            let message = match u {
                enums::Update::UpdateNewMessage(m) => &m.message,
                enums::Update::UpdateNewChannelMessage(m) => &m.message,
                _ => return None,
            };
            let enums::Message::MessageService(m) = message else {
                return None;
            };
            if !matches!(
                m.action,
                enums::MessageAction::MessageActionStarGiftUnique(_)
            ) {
                return None;
            }
            Some(CraftGiftResult {
                gift: Gift::from_action(m, &users, &chats).map(Box::new),
                owned_gift_id: Some(m.id.to_string()),
                ..Self::of(CraftGiftResultType::Success)
            })
        })
    }

    /// pyrofork `CraftGiftResult._parse_error`: the errors that are results.
    pub fn from_error(error: &pyrorust_errors::RpcError) -> Option<Self> {
        match error.id.as_str() {
            "STARGIFT_CRAFT_TOO_EARLY_X" => Some(CraftGiftResult {
                retry_after: error.value,
                ..Self::of(CraftGiftResultType::TooEarly)
            }),
            "STARGIFT_CRAFT_UNAVAILABLE" | "STARGIFT_ALREADY_CRAFTED" => {
                Some(Self::of(CraftGiftResultType::InvalidGift))
            }
            _ => None,
        }
    }
}

/// The order of [`crate::Client::search_gifts_for_resale`] (pyrofork
/// `GiftForResaleOrder`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GiftForResaleOrder {
    /// The cheapest first.
    Price,
    /// The latest price changes first.
    #[default]
    ChangeDate,
    /// By number.
    Number,
}

/// An attribute of the upgraded gifts to look for (the raw
/// `StarGiftAttributeId`; pyrofork names a type it doesn't have, D130).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradedGiftAttributeId {
    /// A model, by its sticker's id.
    Model(i64),
    /// A symbol, by its sticker's id.
    Symbol(i64),
    /// A backdrop, by its id.
    Backdrop(i32),
}

impl UpgradedGiftAttributeId {
    pub(crate) fn to_raw(self) -> enums::StarGiftAttributeId {
        match self {
            Self::Model(document_id) => types::StarGiftAttributeIdModel { document_id }.into(),
            Self::Symbol(document_id) => types::StarGiftAttributeIdPattern { document_id }.into(),
            Self::Backdrop(backdrop_id) => {
                types::StarGiftAttributeIdBackdrop { backdrop_id }.into()
            }
        }
    }
}

/// A Premium gift code of a service message (pyrofork `GiftCode`).
#[derive(Debug, Clone, PartialEq)]
pub struct GiftCode {
    /// The months of Premium (0 when not a whole number of months).
    pub months: i32,
    /// The days of Premium.
    pub days: i32,
    /// The code, for `t.me/giftcode/<slug>`.
    pub slug: String,
    /// It comes from a giveaway.
    pub is_giveaway: bool,
    /// Nobody won it.
    pub is_unclaimed: bool,
    /// The channel the code boosts, when it came along.
    pub boosted_chat: Option<Box<Chat>>,
    /// The currency paid.
    pub currency: Option<String>,
    /// The price, in the smallest units of the currency.
    pub amount: Option<i64>,
    /// The cryptocurrency paid.
    pub crypto_currency: Option<String>,
    /// The price, in the smallest units of the cryptocurrency.
    pub crypto_amount: Option<i64>,
}

impl GiftCode {
    /// pyrofork `GiftCode._parse`.
    pub fn from_raw(
        action: &types::MessageActionGiftCode,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Self {
        GiftCode {
            months: premium_month_count(action.days),
            days: action.days,
            slug: action.slug.clone(),
            is_giveaway: action.via_giveaway,
            is_unclaimed: action.unclaimed,
            boosted_chat: action
                .boost_peer
                .as_ref()
                .and_then(|p| chats.get(&raw_peer_id(p)))
                .and_then(Chat::from_raw)
                .map(Box::new),
            currency: action.currency.clone(),
            amount: action.amount,
            crypto_currency: action.crypto_currency.clone(),
            crypto_amount: action.crypto_amount,
        }
    }
}

/// What [`crate::Client::check_gift_code`] tells of a Premium gift code
/// (pyrofork `CheckedGiftCode`).
#[derive(Debug, Clone, PartialEq)]
pub struct CheckedGiftCode {
    /// When it was made.
    pub date: i32,
    /// The months of Premium (0 when not a whole number of months).
    pub months: i32,
    /// The days of Premium.
    pub days: i32,
    /// It comes from a giveaway.
    pub via_giveaway: bool,
    /// The chat that made it, when it came along.
    pub from_chat: Option<Box<Chat>>,
    /// Who it is for, when known.
    pub winner: Option<User>,
    /// The message of its giveaway.
    pub giveaway_message_id: Option<i32>,
    /// When it was used.
    pub used_date: Option<i32>,
}

impl CheckedGiftCode {
    /// pyrofork `CheckedGiftCode._parse`.
    pub fn from_raw(
        code: &types::payments::CheckedGiftCode,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Self {
        CheckedGiftCode {
            date: code.date,
            months: premium_month_count(code.days),
            days: code.days,
            via_giveaway: code.via_giveaway,
            from_chat: code
                .from_id
                .as_ref()
                .and_then(|p| chats.get(&raw_peer_id(p)))
                .and_then(Chat::from_raw)
                .map(Box::new),
            winner: code
                .to_id
                .and_then(|id| users.get(&id))
                .and_then(User::from_raw),
            giveaway_message_id: code.giveaway_msg_id,
            used_date: code.used_date.filter(|d| *d != 0),
        }
    }
}

/// Premium given to the other user of a private chat, from a service
/// message (pyrofork `GiftedPremium`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiftedPremium {
    /// Who gave it (the message's sender).
    pub gifter_user_id: i64,
    /// The currency paid.
    pub currency: String,
    /// The price, in the smallest units of the currency.
    pub amount: i64,
    /// The cryptocurrency paid.
    pub cryptocurrency: Option<String>,
    /// The price, in the smallest units of the cryptocurrency.
    pub cryptocurrency_amount: Option<i64>,
    /// The months of Premium (0 when not a whole number of months).
    pub month_count: i32,
    /// The days of Premium.
    pub day_count: i32,
}

impl GiftedPremium {
    /// pyrofork `GiftedPremium._parse`.
    pub fn from_raw(action: &types::MessageActionGiftPremium, gifter_user_id: i64) -> Self {
        GiftedPremium {
            gifter_user_id,
            currency: action.currency.clone(),
            amount: action.amount,
            cryptocurrency: action.crypto_currency.clone(),
            cryptocurrency_amount: action.crypto_amount,
            month_count: premium_month_count(action.days),
            day_count: action.days,
        }
    }
}
