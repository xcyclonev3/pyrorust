//! Shipping and pre-checkout queries, bought paid media and business bots connected to the account.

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

    /// Parses a raw `ShippingOption`.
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
    /// The query's id.
    pub id: i64,
    /// The user who asks, if they came along.
    pub from_user: Option<User>,
    /// The bot's invoice payload.
    pub payload: Vec<u8>,
    /// The address the user gave.
    pub shipping_address: Option<ShippingAddress>,
}

impl ShippingQuery {
    /// Parses a raw `UpdateBotShippingQuery`.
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
    /// The query's id.
    pub id: i64,
    /// The user who pays: the one that came along, or one with only its id.
    pub from_user: Option<User>,
    /// The three-letter ISO 4217 currency code, or `XTR` for Stars.
    pub currency: String,
    /// The price, in the smallest units of the currency.
    pub total_amount: i64,
    /// The bot's invoice payload.
    pub payload: Vec<u8>,
    /// The shipping option chosen.
    pub shipping_option_id: Option<String>,
    /// What the user gave.
    pub payment_info: Option<PaymentInfo>,
}

impl PreCheckoutQuery {
    /// Parses a raw `UpdateBotPrecheckoutQuery`.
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
    /// Parses a raw `UpdateBotPurchasedPaidMedia`.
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
    /// Parses a raw `UpdateNewBotConnection`.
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
            // No date for 0.
            connection_date: update.date.filter(|d| *d != 0),
            device_model: update.device.clone(),
            location: update.location.clone(),
        }
    }
}

/// The user that came along, a user with only its id if it didn't, `None` for a deleted one.
fn user_of(users: &HashMap<i64, enums::User>, id: i64) -> Option<User> {
    match users.get(&id) {
        Some(u) => User::from_raw(u),
        None => Some(User {
            id,
            ..User::default()
        }),
    }
}
