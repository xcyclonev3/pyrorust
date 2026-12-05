//! Shipping and pre-checkout queries, bought paid media and business bots
//! connected to the account (pyrofork `types/business/shipping_query.py`,
//! `pre_checkout_query.py`, `shipping_option.py`,
//! `business_connected_bot.py`, `types/payments/purchased_paid_media.py`).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{LabeledPrice, PaymentInfo, ShippingAddress, User};

/// A shipping option of an invoice.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShippingOption {
    /// The option's id.
    pub id: String,
    /// The option's title.
    pub title: String,
    /// Its prices.
    pub prices: Vec<LabeledPrice>,
}

impl ShippingOption {
    /// A shipping option.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        prices: Vec<LabeledPrice>,
    ) -> ShippingOption {
        ShippingOption {
            id: id.into(),
            title: title.into(),
            prices,
        }
    }

    /// pyrofork `ShippingOption._parse`.
    pub fn from_raw(option: &enums::ShippingOption) -> ShippingOption {
        let enums::ShippingOption::ShippingOption(o) = option;
        ShippingOption {
            id: o.id.clone(),
            title: o.title.clone(),
            prices: o
                .prices
                .iter()
                .map(|enums::LabeledPrice::LabeledPrice(p)| LabeledPrice::new(&p.label, p.amount))
                .collect(),
        }
    }

    /// pyrofork `ShippingOption.write`.
    pub(crate) fn to_raw(&self) -> enums::ShippingOption {
        types::ShippingOption {
            id: self.id.clone(),
            title: self.title.clone(),
            prices: self.prices.iter().map(LabeledPrice::to_raw).collect(),
        }
        .into()
    }
}

/// A shipping query: a user asks where an invoice with a flexible price
/// can be shipped (`updateBotShippingQuery`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShippingQuery {
    /// The query's id (pyrofork: an int too).
    pub id: i64,
    /// The user who asks, if they came along.
    pub from_user: Option<User>,
    /// The bot's invoice payload (pyrofork decodes it to a string when it
    /// is UTF-8, else keeps the bytes).
    pub payload: Vec<u8>,
    /// The address the user gave.
    pub shipping_address: Option<ShippingAddress>,
}

impl ShippingQuery {
    /// pyrofork `ShippingQuery._parse` (pyrofork fails on every address,
    /// reading a `country_code` Telegram doesn't send; D132).
    pub fn from_raw(
        query: &types::UpdateBotShippingQuery,
        users: &HashMap<i64, enums::User>,
    ) -> ShippingQuery {
        ShippingQuery {
            id: query.query_id,
            from_user: users.get(&query.user_id).and_then(User::from_raw),
            payload: query.payload.clone(),
            shipping_address: Some(ShippingAddress::from_raw(&query.shipping_address)),
        }
    }
}

/// A pre-checkout query: a user is about to pay an invoice
/// (`updateBotPrecheckoutQuery`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PreCheckoutQuery {
    /// The query's id (pyrofork: its string).
    pub id: i64,
    /// The user who pays: the one that came along, or one with only its id
    /// (pyrofork `User._parse_id`).
    pub from_user: Option<User>,
    /// The three-letter ISO 4217 currency code, or `XTR` for Stars.
    pub currency: String,
    /// The price, in the smallest units of the currency.
    pub total_amount: i64,
    /// The bot's invoice payload (pyrofork decodes it to a string when it
    /// is UTF-8, else keeps the bytes).
    pub payload: Vec<u8>,
    /// The shipping option chosen.
    pub shipping_option_id: Option<String>,
    /// What the user gave.
    pub payment_info: Option<PaymentInfo>,
}

impl PreCheckoutQuery {
    /// pyrofork `PreCheckoutQuery._parse` (an address is read as in
    /// ShippingQuery: pyrofork fails on it).
    pub fn from_raw(
        query: &types::UpdateBotPrecheckoutQuery,
        users: &HashMap<i64, enums::User>,
    ) -> PreCheckoutQuery {
        PreCheckoutQuery {
            id: query.query_id,
            from_user: user_of(users, query.user_id),
            currency: query.currency.clone(),
            total_amount: query.total_amount,
            payload: query.payload.clone(),
            shipping_option_id: query.shipping_option_id.clone(),
            payment_info: query.info.as_ref().map(PaymentInfo::from_raw),
        }
    }
}

/// A user bought paid media the bot sent (`updateBotPurchasedPaidMedia`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PurchasedPaidMedia {
    /// The user who bought it, if they came along.
    pub from_user: Option<User>,
    /// The bot's payload of the paid media.
    pub payload: String,
}

impl PurchasedPaidMedia {
    /// pyrofork `PurchasedPaidMedia._parse`.
    pub fn from_raw(
        update: &types::UpdateBotPurchasedPaidMedia,
        users: &HashMap<i64, enums::User>,
    ) -> PurchasedPaidMedia {
        PurchasedPaidMedia {
            from_user: users.get(&update.user_id).and_then(User::from_raw),
            payload: update.payload.clone(),
        }
    }
}

/// A business bot connected to the account (`updateNewBotConnection`):
/// one connected from another device must be confirmed
/// (`Client::confirm_business_connected_bot`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BusinessConnectedBot {
    /// The bot: the one that came along, or one with only its id.
    pub bot: User,
    /// Whether the connection is confirmed.
    pub is_confirmed: bool,
    /// When it was connected (unix time).
    pub connection_date: Option<i32>,
    /// The device it was connected from.
    pub device_model: Option<String>,
    /// Where it was connected from.
    pub location: Option<String>,
}

impl BusinessConnectedBot {
    /// pyrofork `BusinessConnectedBot._parse`.
    pub fn from_raw(
        update: &types::UpdateNewBotConnection,
        users: &HashMap<i64, enums::User>,
    ) -> BusinessConnectedBot {
        BusinessConnectedBot {
            bot: users
                .get(&update.bot_id)
                .and_then(User::from_raw)
                .unwrap_or_else(|| User {
                    id: update.bot_id,
                    ..User::default()
                }),
            is_confirmed: update.confirmed,
            // pyrofork: no date for 0.
            connection_date: update.date.filter(|d| *d != 0),
            device_model: update.device.clone(),
            location: update.location.clone(),
        }
    }
}

/// pyrofork `User._parse_id`: the user that came along, a user with only
/// its id if it didn't, `None` for a deleted one.
fn user_of(users: &HashMap<i64, enums::User>, id: i64) -> Option<User> {
    match users.get(&id) {
        Some(u) => User::from_raw(u),
        None => Some(User {
            id,
            ..User::default()
        }),
    }
}
