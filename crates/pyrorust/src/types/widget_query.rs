//! Queries of widgets (pyrofork `types/widgets`): a widget asking its bot
//! for data, to sign data with the user's TON wallet or about a sent
//! transaction (D142).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::file_id::b64_encode;
use crate::types::{pack_inline_message_id, Chat, TonWalletCard, User};
use crate::{Client, ClientError};

/// Standard base64 with padding (Python's `base64.b64encode`).
fn std_b64(data: &[u8]) -> String {
    let mut out: String = b64_encode(data)
        .chars()
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            c => c,
        })
        .collect();
    while !out.len().is_multiple_of(4) {
        out.push('=');
    }
    out
}

/// The TON wallet of the user of a widget query (pyrofork `WidgetQueryWallet`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WidgetQueryWallet {
    /// Its address.
    pub address: String,
    /// Its balance in nanotoncoins, as text.
    pub amount: String,
    /// Its public key, in hexadecimal.
    pub public_key: Option<String>,
    /// Its state init, in base64.
    pub state_init: Option<String>,
}

impl WidgetQueryWallet {
    /// pyrofork `WidgetQueryWallet._parse`.
    pub fn from_raw(wallet: &enums::UserWallet) -> WidgetQueryWallet {
        let enums::UserWallet::UserWallet(w) = wallet;
        WidgetQueryWallet {
            address: w.address.clone(),
            amount: w.balance.to_string(),
            public_key: w
                .public_key
                .as_ref()
                .map(|k| k.iter().map(|b| format!("{b:02x}")).collect()),
            state_init: w.state_init.as_deref().map(std_b64),
        }
    }
}

/// A widget asks for data (pyrofork `WidgetQueryTypeData`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WidgetQueryTypeData {
    /// The card of the user's TON wallet, when the widget asked for it.
    pub wallet_card: Option<TonWalletCard>,
}

/// A widget asks to sign data with the user's wallet (pyrofork
/// `WidgetQueryTypeSignData`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WidgetQueryTypeSignData {
    /// The wallet.
    pub wallet: WidgetQueryWallet,
    /// The data to sign, as JSON.
    pub sign_data: String,
}

/// A widget tells about a transaction sent from the user's wallet (pyrofork
/// `WidgetQueryTypeSentTransaction`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WidgetQueryTypeSentTransaction {
    /// The wallet.
    pub wallet: WidgetQueryWallet,
    /// The hash of the transaction's message.
    pub msg_hash: String,
}

/// What a widget asks (pyrofork `WidgetQueryType` and its subclasses).
#[derive(Debug, Clone, PartialEq)]
pub enum WidgetQueryType {
    /// Data.
    Data(WidgetQueryTypeData),
    /// To sign data.
    SignData(WidgetQueryTypeSignData),
    /// About a sent transaction.
    SentTransaction(WidgetQueryTypeSentTransaction),
}

impl Default for WidgetQueryType {
    fn default() -> Self {
        WidgetQueryType::Data(WidgetQueryTypeData::default())
    }
}

impl WidgetQueryType {
    /// pyrofork `WidgetQueryType._parse`: the wallet card only for data.
    pub fn from_raw(
        query_type: &enums::WidgetQueryType,
        wallet_card: Option<&enums::wallet::Card>,
    ) -> WidgetQueryType {
        match query_type {
            enums::WidgetQueryType::WidgetQueryTypeData(_) => {
                WidgetQueryType::Data(WidgetQueryTypeData {
                    wallet_card: wallet_card.map(TonWalletCard::from_raw),
                })
            }
            enums::WidgetQueryType::WidgetQueryTypeSignData(t) => {
                let enums::DataJSON::DataJSON(data) = &t.sign_data;
                WidgetQueryType::SignData(WidgetQueryTypeSignData {
                    wallet: WidgetQueryWallet::from_raw(&t.wallet),
                    sign_data: data.data.clone(),
                })
            }
            enums::WidgetQueryType::WidgetQueryTypeSentTransaction(t) => {
                WidgetQueryType::SentTransaction(WidgetQueryTypeSentTransaction {
                    wallet: WidgetQueryWallet::from_raw(&t.wallet),
                    msg_hash: t.msg_hash.clone(),
                })
            }
        }
    }
}

/// A query of a widget of a message, for its bot (pyrofork `WidgetQuery`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WidgetQuery {
    /// Its id, for [`Client::answer_widget_query`] (pyrofork: a string).
    pub id: i64,
    /// Who uses the widget.
    pub from_user: Option<User>,
    /// Identifies the chat of the message (pyrofork: a string).
    pub chat_instance: i64,
    /// What it asks.
    pub r#type: WidgetQueryType,
    /// Its data (pyrofork: text when it is UTF-8; see [`Self::data_str`]).
    pub data: Vec<u8>,
    /// The chat of the message, for messages the bot sent.
    pub chat: Option<Chat>,
    /// The id of the message, for messages the bot sent.
    pub message_id: Option<i32>,
    /// The id of the inline message, for inline messages.
    pub inline_message_id: Option<String>,
    /// The type of the chat of the inline message.
    pub chat_type: Option<String>,
    /// The widget's id.
    pub widget_id: Option<i64>,
}

impl WidgetQuery {
    /// pyrofork `WidgetQuery._parse` of updateBotWidgetQuery: the chat of
    /// the message, or one with only its id when it didn't come.
    pub fn from_raw(
        update: &types::UpdateBotWidgetQuery,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> WidgetQuery {
        WidgetQuery {
            id: update.query_id,
            from_user: users.get(&update.user_id).and_then(User::from_raw),
            chat_instance: update.chat_instance,
            r#type: WidgetQueryType::from_raw(&update.query_type, update.wallet_card.as_ref()),
            data: update.data.clone(),
            chat: Some(
                Chat::from_peer(&update.peer, users, chats)
                    .unwrap_or_else(|| Chat::minimal(&update.peer)),
            ),
            message_id: Some(update.msg_id),
            inline_message_id: None,
            chat_type: None,
            widget_id: update.widget_id,
        }
    }

    /// pyrofork `WidgetQuery._parse` of updateInlineBotWidgetQuery.
    pub fn from_inline(
        update: &types::UpdateInlineBotWidgetQuery,
        users: &HashMap<i64, enums::User>,
    ) -> WidgetQuery {
        WidgetQuery {
            id: update.query_id,
            from_user: users.get(&update.user_id).and_then(User::from_raw),
            chat_instance: update.chat_instance,
            r#type: WidgetQueryType::from_raw(&update.query_type, update.wallet_card.as_ref()),
            data: update.data.clone(),
            chat: None,
            message_id: None,
            inline_message_id: Some(pack_inline_message_id(&update.inline_message_id)),
            chat_type: Some(update.chat_type.clone()),
            widget_id: update.widget_id,
        }
    }

    /// The data as text, when it is UTF-8 (pyrofork decodes it when it can).
    pub fn data_str(&self) -> Option<&str> {
        std::str::from_utf8(&self.data).ok()
    }

    /// Answers the query (pyrofork `WidgetQuery.answer`).
    pub async fn answer(&self, client: &Client, data: Option<&str>) -> Result<bool, ClientError> {
        client.answer_widget_query(self.id, data).await
    }
}

/// A query of a shared widget, for its bot (pyrofork `SharedWidgetQuery`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SharedWidgetQuery {
    /// Its id, for [`Client::answer_widget_query`] (pyrofork: a string).
    pub id: i64,
    /// Who uses the widget.
    pub from_user: Option<User>,
    /// What it asks.
    pub r#type: WidgetQueryType,
    /// Its data (pyrofork: text when it is UTF-8; see [`Self::data_str`]).
    pub data: Vec<u8>,
    /// The widget's id.
    pub widget_id: i64,
}

impl SharedWidgetQuery {
    /// pyrofork `SharedWidgetQuery._parse` of updateBotWidgetCopyQuery.
    pub fn from_raw(
        update: &types::UpdateBotWidgetCopyQuery,
        users: &HashMap<i64, enums::User>,
    ) -> SharedWidgetQuery {
        SharedWidgetQuery {
            id: update.query_id,
            from_user: users.get(&update.user_id).and_then(User::from_raw),
            r#type: WidgetQueryType::from_raw(&update.query_type, update.wallet_card.as_ref()),
            data: update.data.clone(),
            widget_id: update.widget_id,
        }
    }

    /// The data as text, when it is UTF-8 (pyrofork decodes it when it can).
    pub fn data_str(&self) -> Option<&str> {
        std::str::from_utf8(&self.data).ok()
    }

    /// Answers the query (pyrofork `SharedWidgetQuery.answer`).
    pub async fn answer(&self, client: &Client, data: Option<&str>) -> Result<bool, ClientError> {
        client.answer_widget_query(self.id, data).await
    }
}
