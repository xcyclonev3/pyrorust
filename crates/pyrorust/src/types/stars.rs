//! Telegram Stars and boosts (pyrofork `types/payments/stars_status.py`,
//! `stars_transaction.py`, `input_stars_transaction.py`,
//! `currency_exchange_rate.py`, `types/user_and_chats/chat_boost*.py`).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::User;

/// An amount of Stars or of Toncoins (raw `StarsAmount`, as pyrofork
/// leaves it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StarsAmount {
    /// Stars, with their nanostars.
    Stars {
        /// Whole Stars.
        amount: i64,
        /// Nanostars (1 / 10^9 of a Star).
        nanos: i32,
    },
    /// Nanotoncoins.
    Ton {
        /// The amount.
        amount: i64,
    },
}

impl StarsAmount {
    /// The raw amount.
    pub fn from_raw(amount: &enums::StarsAmount) -> StarsAmount {
        match amount {
            enums::StarsAmount::StarsAmount(a) => StarsAmount::Stars {
                amount: a.amount,
                nanos: a.nanos,
            },
            enums::StarsAmount::StarsTonAmount(a) => StarsAmount::Ton { amount: a.amount },
        }
    }

    /// The whole amount (pyrofork `amount`).
    pub fn amount(&self) -> i64 {
        match self {
            StarsAmount::Stars { amount, .. } | StarsAmount::Ton { amount } => *amount,
        }
    }
}

/// The Stars of an account or chat and their transactions (pyrofork
/// `StarsStatus`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarsStatus {
    /// The balance.
    pub balance: StarsAmount,
    /// Transactions.
    pub history: Vec<StarsTransaction>,
}

impl StarsStatus {
    /// pyrofork `StarsStatus._parse`.
    pub fn from_raw(status: &enums::payments::StarsStatus) -> StarsStatus {
        let enums::payments::StarsStatus::StarsStatus(s) = status;
        let users = crate::methods::chat_members::users_by_id(s.users.clone());
        StarsStatus {
            balance: StarsAmount::from_raw(&s.balance),
            history: s
                .history
                .iter()
                .flatten()
                .map(|t| StarsTransaction::from_raw(t, &users))
                .collect(),
        }
    }
}

/// A Stars transaction (pyrofork `StarsTransaction`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarsTransaction {
    /// Its id.
    pub id: String,
    /// The amount.
    pub stars: StarsAmount,
    /// Unix time.
    pub date: i32,
    /// The user on the other side, if it is a user Telegram sent.
    pub chat: Option<User>,
    /// A refund.
    pub is_refund: bool,
    /// Not done yet.
    pub is_pending: bool,
    /// Failed.
    pub is_failed: bool,
    /// Its title.
    pub title: Option<String>,
    /// Its description.
    pub description: Option<String>,
    /// Unix time of a withdrawal.
    pub transaction_date: Option<i32>,
    /// The URL of a withdrawal.
    pub transaction_url: Option<String>,
    /// The bot's payload (pyrofork: a `str` when it is UTF-8).
    pub payload: Option<Vec<u8>>,
    /// The message of a paid media purchase or reaction.
    pub message_id: Option<i32>,
}

impl StarsTransaction {
    /// pyrofork `StarsTransaction._parse` (with the layer's `amount`).
    pub fn from_raw(
        transaction: &enums::StarsTransaction,
        users: &HashMap<i64, enums::User>,
    ) -> StarsTransaction {
        let enums::StarsTransaction::StarsTransaction(t) = transaction;
        let chat = match &t.peer {
            enums::StarsTransactionPeer::StarsTransactionPeer(p) => users
                .get(&crate::utils::peer_id(&p.peer))
                .and_then(User::from_raw),
            _ => None,
        };
        StarsTransaction {
            id: t.id.clone(),
            stars: StarsAmount::from_raw(&t.amount),
            date: t.date,
            chat,
            is_refund: t.refund,
            is_pending: t.pending,
            is_failed: t.failed,
            title: t.title.clone(),
            description: t.description.clone(),
            transaction_date: t.transaction_date,
            transaction_url: t.transaction_url.clone(),
            payload: t.bot_payload.clone(),
            message_id: t.msg_id,
        }
    }
}

/// A transaction to look up (pyrofork `InputStarsTransaction`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputStarsTransaction {
    /// Its id.
    pub id: String,
    /// Whether it is a refund.
    pub is_refund: bool,
}

impl InputStarsTransaction {
    /// pyrofork `InputStarsTransaction.write`.
    pub fn to_raw(&self) -> enums::InputStarsTransaction {
        types::InputStarsTransaction {
            refund: self.is_refund,
            id: self.id.clone(),
        }
        .into()
    }
}

/// The rate of a currency (pyrofork `CurrencyExchangeRate`).
#[derive(Debug, Clone, PartialEq)]
pub struct CurrencyExchangeRate {
    /// The currency code.
    pub currency: String,
    /// Its rate.
    pub rate: f64,
}

impl CurrencyExchangeRate {
    /// pyrofork `CurrencyExchangeRate._parse`.
    pub fn from_raw(rate: &enums::CurrencyRate) -> CurrencyExchangeRate {
        let enums::CurrencyRate::CurrencyRate(r) = rate;
        CurrencyExchangeRate {
            currency: r.currency.clone(),
            rate: r.rate,
        }
    }
}

/// Where a boost comes from (pyrofork `ChatBoostSource*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatBoostSource {
    /// A Premium subscriber's (pyrofork `ChatBoostSourcePremium`).
    Premium {
        /// The booster.
        user: User,
    },
    /// A gift code's (pyrofork `ChatBoostSourceGiftCode`).
    GiftCode {
        /// The user the code was created for.
        user: User,
    },
    /// A giveaway's (pyrofork `ChatBoostSourceGiveaway`).
    Giveaway {
        /// The giveaway message (0 until it is sent).
        giveaway_message_id: i32,
        /// The winner, if any.
        user: Option<User>,
        /// The Stars of a Stars giveaway.
        prize_star_count: Option<i64>,
        /// Nobody won it.
        is_unclaimed: bool,
    },
}

/// A boost of a chat (pyrofork `ChatBoost`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatBoost {
    /// Its id.
    pub boost_id: String,
    /// Unix time it was added.
    pub add_date: i32,
    /// Unix time it expires.
    pub expiration_date: i32,
    /// Where it comes from.
    pub source: ChatBoostSource,
}

impl ChatBoost {
    /// pyrofork `ChatBoost._parse`: `None` for a boost without its user
    /// (but giveaways), as TDLib.
    pub fn from_raw(boost: &enums::Boost, users: &HashMap<i64, enums::User>) -> Option<ChatBoost> {
        let enums::Boost::Boost(b) = boost;
        let user = |id: i64| {
            users.get(&id).and_then(User::from_raw).unwrap_or(User {
                id,
                ..User::default()
            })
        };
        let source = if b.giveaway {
            ChatBoostSource::Giveaway {
                giveaway_message_id: b.giveaway_msg_id.unwrap_or(0),
                user: b.user_id.filter(|id| *id != 0).map(user),
                prize_star_count: b.stars.filter(|s| *s != 0),
                is_unclaimed: b.unclaimed,
            }
        } else {
            let id = b.user_id.filter(|id| *id != 0)?;
            if b.gift {
                ChatBoostSource::GiftCode { user: user(id) }
            } else {
                ChatBoostSource::Premium { user: user(id) }
            }
        };
        Some(ChatBoost {
            boost_id: b.id.clone(),
            add_date: b.date,
            expiration_date: b.expires,
            source,
        })
    }
}
