//! A bot's name and descriptions, its menu button, and who may use a
//! managed bot (pyrofork `types/bots_and_keyboards/bot_info.py`,
//! `menu_button*.py`, `web_app_info.py` and `bot_access_settings.py`).

use pyrorust_tl::{enums, types};

use crate::types::{pack_inline_message_id, User};

/// The name and descriptions of a bot in a language (pyrofork `BotInfo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotInfo {
    /// Its name.
    pub name: String,
    /// Its short description, on its profile.
    pub about: String,
    /// Its description, in empty chats with it.
    pub description: String,
    /// The URL of its privacy policy (pyrofork reads one that
    /// `bots.getBotInfo` doesn't give: always `None` there).
    pub privacy_policy_url: Option<String>,
}

impl BotInfo {
    /// pyrofork `BotInfo._parse`.
    pub fn from_raw(info: &enums::bots::BotInfo) -> Self {
        let enums::bots::BotInfo::BotInfo(i) = info;
        BotInfo {
            name: i.name.clone(),
            about: i.about.clone(),
            description: i.description.clone(),
            privacy_policy_url: None,
        }
    }
}

/// A web app (pyrofork `WebAppInfo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebAppInfo {
    /// Its HTTPS URL.
    pub url: String,
}

/// The menu button of a bot in a private chat (pyrofork's `MenuButton`
/// classes).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum MenuButton {
    /// The list of the bot's commands (`MenuButtonCommands`).
    Commands,
    /// No specific button: Telegram's default (`MenuButtonDefault`).
    #[default]
    Default,
    /// A button opening a web app (`MenuButtonWebApp`).
    WebApp {
        /// The text of the button.
        text: String,
        /// The web app.
        web_app: WebAppInfo,
    },
}

impl MenuButton {
    /// pyrofork `MenuButton.write`.
    pub fn to_raw(&self) -> enums::BotMenuButton {
        match self {
            MenuButton::Commands => enums::BotMenuButton::BotMenuButtonCommands,
            MenuButton::Default => enums::BotMenuButton::BotMenuButtonDefault,
            MenuButton::WebApp { text, web_app } => types::BotMenuButton {
                text: text.clone(),
                url: web_app.url.clone(),
            }
            .into(),
        }
    }

    /// The menu button of a raw one, as pyrofork's `get_chat_menu_button`.
    pub fn from_raw(button: &enums::BotMenuButton) -> Self {
        match button {
            enums::BotMenuButton::BotMenuButtonCommands => MenuButton::Commands,
            enums::BotMenuButton::BotMenuButtonDefault => MenuButton::Default,
            enums::BotMenuButton::BotMenuButton(b) => MenuButton::WebApp {
                text: b.text.clone(),
                web_app: WebAppInfo { url: b.url.clone() },
            },
        }
    }
}

/// Who may use a bot the user manages (pyrofork `BotAccessSettings`).
#[derive(Debug, Clone, PartialEq)]
pub struct BotAccessSettings {
    /// Only the added users may use it.
    pub is_restricted: bool,
    /// The users added (`None` for none).
    pub added_users: Option<Vec<User>>,
}

impl BotAccessSettings {
    /// pyrofork `BotAccessSettings._parse` (deleted users left out).
    pub fn from_raw(settings: &enums::bots::AccessSettings) -> Self {
        let enums::bots::AccessSettings::AccessSettings(s) = settings;
        let added: Vec<User> = s
            .add_users
            .iter()
            .flatten()
            .filter_map(User::from_raw)
            .collect();
        BotAccessSettings {
            is_restricted: s.restricted,
            added_users: (!added.is_empty()).then_some(added),
        }
    }
}

/// The message a web app sent for its user (pyrofork `SentWebAppMessage`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentWebAppMessage {
    /// The id of the inline message sent, if Telegram gives it.
    pub inline_message_id: Option<String>,
}

impl SentWebAppMessage {
    /// pyrofork `SentWebAppMessage._parse`.
    pub fn from_raw(sent: &enums::WebViewMessageSent) -> Self {
        let enums::WebViewMessageSent::WebViewMessageSent(s) = sent;
        SentWebAppMessage {
            inline_message_id: s.msg_id.as_ref().map(pack_inline_message_id),
        }
    }
}

/// How a bot answers a request to join a chat it guards (pyrofork
/// `enums.ChatJoinResultType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatJoinResultType {
    /// The user may join.
    Approved,
    /// The user may not join.
    Declined,
    /// The request waits for the chat's administrators.
    Queued,
    /// The user is sent to a web app first.
    WebApp,
}

/// What a collectible username or phone number was bought for on Fragment
/// (pyrofork `CollectibleItemInfo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectibleItemInfo {
    /// When it was bought (unix time).
    pub purchase_date: i32,
    /// The fiat currency of `amount`.
    pub currency: String,
    /// The price in the fiat currency's smallest unit.
    pub amount: i64,
    /// The cryptocurrency paid.
    pub cryptocurrency: String,
    /// The price in the cryptocurrency's smallest unit.
    pub cryptocurrency_amount: i64,
    /// Its page on Fragment.
    pub url: String,
}

impl CollectibleItemInfo {
    /// pyrofork `CollectibleItemInfo._parse`.
    pub fn from_raw(info: &enums::fragment::CollectibleInfo) -> Self {
        let enums::fragment::CollectibleInfo::CollectibleInfo(i) = info;
        CollectibleItemInfo {
            purchase_date: i.purchase_date,
            currency: i.currency.clone(),
            amount: i.amount,
            cryptocurrency: i.crypto_currency.clone(),
            cryptocurrency_amount: i.crypto_amount,
            url: i.url.clone(),
        }
    }
}
