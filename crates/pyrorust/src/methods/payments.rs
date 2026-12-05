//! Telegram Stars, paid reactions, currency rates and boosts (pyrofork
//! `methods/payments`).

use pyrorust_tl::{enums, functions};

use crate::client::random_id;
use crate::methods::chat_members::{chats_by_id, users_by_id};
use crate::types::rich_messages::input_user;
use crate::types::{
    ChatBoost, CurrencyExchangeRate, InputStarsTransaction, MessageReactions, StarsStatus,
};
use crate::{Client, ClientError, PeerRef};

/// Options of [`Client::get_stars_transactions`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GetStarsTransactionsOptions {
    /// At most this many (0: Telegram's default).
    pub limit: i32,
    /// The `next_offset` of the page before.
    pub offset: String,
    /// Incoming transactions only.
    pub is_inbound: bool,
    /// Outgoing transactions only.
    pub is_outbound: bool,
    /// Oldest first.
    pub is_ascending: bool,
}

impl Client {
    /// The Stars balance of the account, or of a chat or bot it manages
    /// (pyrofork `get_stars_balance`).
    pub async fn get_stars_balance(&self, chat: Option<PeerRef>) -> Result<i64, ClientError> {
        let peer = match chat {
            None => enums::InputPeer::InputPeerSelf,
            Some(chat) => self.resolve_peer(chat).await?,
        };
        let enums::payments::StarsStatus::StarsStatus(r) = self
            .invoke(&functions::payments::GetStarsStatus { ton: false, peer })
            .await?;
        Ok(crate::types::StarsAmount::from_raw(&r.balance).amount())
    }

    /// The Stars and transactions of the account (`PeerRef::Me`), or of a
    /// chat or bot it manages (pyrofork `get_stars_transactions`).
    pub async fn get_stars_transactions(
        &self,
        chat: impl Into<PeerRef>,
        options: GetStarsTransactionsOptions,
    ) -> Result<StarsStatus, ClientError> {
        let answer = self
            .invoke(&functions::payments::GetStarsTransactions {
                inbound: options.is_inbound,
                outbound: options.is_outbound,
                ascending: options.is_ascending,
                ton: false,
                subscription_id: None,
                peer: self.resolve_peer(chat).await?,
                offset: options.offset,
                limit: options.limit,
            })
            .await?;
        Ok(StarsStatus::from_raw(&answer))
    }

    /// Transactions by id (pyrofork `get_stars_transactions_by_id`).
    pub async fn get_stars_transactions_by_id(
        &self,
        transactions: &[InputStarsTransaction],
        chat: impl Into<PeerRef>,
    ) -> Result<StarsStatus, ClientError> {
        let answer = self
            .invoke(&functions::payments::GetStarsTransactionsByID {
                ton: false,
                peer: self.resolve_peer(chat).await?,
                id: transactions
                    .iter()
                    .map(InputStarsTransaction::to_raw)
                    .collect(),
            })
            .await?;
        Ok(StarsStatus::from_raw(&answer))
    }

    /// Refunds a Stars payment to a user (bots; pyrofork
    /// `refund_star_payment`): `true`.
    pub async fn refund_star_payment(
        &self,
        user: impl Into<PeerRef>,
        telegram_payment_charge_id: &str,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::payments::RefundStarsCharge {
            user_id: input_user(self.resolve_peer(user).await?)?,
            charge_id: telegram_payment_charge_id.to_string(),
        })
        .await?;
        Ok(true)
    }

    /// Cancels, or restores, a user's Stars subscription to the bot
    /// (pyrofork `edit_user_star_subscription`).
    pub async fn edit_user_star_subscription(
        &self,
        user: impl Into<PeerRef>,
        telegram_payment_charge_id: &str,
        is_canceled: bool,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::payments::BotCancelStarsSubscription {
            restore: !is_canceled,
            user_id: input_user(self.resolve_peer(user).await?)?,
            charge_id: telegram_payment_charge_id.to_string(),
        })
        .await
    }

    /// Sends Stars to a message as a paid reaction (pyrofork
    /// `send_paid_reaction`): the message's reactions from the answer's
    /// updateMessageReactions, `None` without one. `anonymous`: `Some(true)`
    /// hides the sender, `Some(false)` shows it, `None` keeps the default.
    pub async fn send_paid_reaction(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        amount: i32,
        anonymous: Option<bool>,
    ) -> Result<Option<MessageReactions>, ClientError> {
        let answer = self
            .invoke(&functions::messages::SendPaidReaction {
                peer: self.resolve_peer(chat).await?,
                msg_id: message_id,
                count: amount,
                random_id: random_id(),
                private: anonymous.map(|anonymous| {
                    if anonymous {
                        enums::PaidReactionPrivacy::PaidReactionPrivacyAnonymous
                    } else {
                        enums::PaidReactionPrivacy::PaidReactionPrivacyDefault
                    }
                }),
            })
            .await?;
        let (updates, users, chats) = match answer {
            enums::Updates::Updates(u) => (u.updates, u.users, u.chats),
            enums::Updates::UpdatesCombined(u) => (u.updates, u.users, u.chats),
            _ => (Vec::new(), Vec::new(), Vec::new()),
        };
        let (users, chats) = (users_by_id(users), chats_by_id(chats));
        Ok(updates.iter().find_map(|u| match u {
            enums::Update::UpdateMessageReactions(u) => {
                Some(MessageReactions::from_raw(&u.reactions, &users, &chats))
            }
            _ => None,
        }))
    }

    /// The exchange rates of the currencies Telegram knows (pyrofork
    /// `get_currency_exchange_rates`).
    pub async fn get_currency_exchange_rates(
        &self,
    ) -> Result<Vec<CurrencyExchangeRate>, ClientError> {
        let enums::payments::CurrencyRates::CurrencyRates(r) = self
            .invoke(&functions::payments::GetCurrencyRates {})
            .await?;
        Ok(r.rates.iter().map(CurrencyExchangeRate::from_raw).collect())
    }

    /// The boosts a user gave a chat (pyrofork `get_user_chat_boosts`).
    pub async fn get_user_chat_boosts(
        &self,
        chat: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
    ) -> Result<Vec<ChatBoost>, ClientError> {
        let enums::premium::BoostsList::BoostsList(r) = self
            .invoke(&functions::premium::GetUserBoosts {
                peer: self.resolve_peer(chat).await?,
                user_id: input_user(self.resolve_peer(user).await?)?,
            })
            .await?;
        let users = users_by_id(r.users);
        Ok(r.boosts
            .iter()
            .filter_map(|b| ChatBoost::from_raw(b, &users))
            .collect())
    }
}
