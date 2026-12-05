//! A bot's name and descriptions, and its menu button (pyrofork
//! `types/bots_and_keyboards/bot_info.py`, `menu_button*.py` and
//! `web_app_info.py`).

use pyrorust_tl::{enums, types};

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
