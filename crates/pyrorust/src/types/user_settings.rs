//! Emoji statuses and web browser settings of the user (pyrofork
//! `types/user_and_chats/emoji_status.py`, `web_browser_settings.py` and
//! `web_domain_exception.py`).

use pyrorust_tl::{enums, types};

/// An emoji status, or a collectible one (pyrofork `EmojiStatus`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmojiStatus {
    /// The custom emoji.
    pub custom_emoji_id: Option<i64>,
    /// The collectible gift (collectible statuses).
    pub gift_id: Option<i64>,
    /// Shown until this unix time.
    pub until_date: Option<i32>,
    /// The collectible's title.
    pub title: Option<String>,
    /// The collectible's name.
    pub name: Option<String>,
    /// The collectible's pattern emoji.
    pub pattern_custom_emoji_id: Option<i64>,
    /// The collectible's center color (RGB).
    pub center_color: Option<i32>,
    /// The collectible's edge color (RGB).
    pub edge_color: Option<i32>,
    /// The collectible's pattern color (RGB).
    pub pattern_color: Option<i32>,
    /// The collectible's text color (RGB).
    pub text_color: Option<i32>,
}

impl EmojiStatus {
    /// pyrofork `EmojiStatus._parse`: `None` for no status.
    pub fn from_raw(status: &enums::EmojiStatus) -> Option<EmojiStatus> {
        match status {
            enums::EmojiStatus::EmojiStatus(s) => Some(EmojiStatus {
                custom_emoji_id: Some(s.document_id),
                until_date: s.until,
                ..EmojiStatus::default()
            }),
            enums::EmojiStatus::EmojiStatusCollectible(s) => Some(EmojiStatus {
                custom_emoji_id: Some(s.document_id),
                gift_id: Some(s.collectible_id),
                until_date: s.until,
                title: Some(s.title.clone()),
                name: Some(s.slug.clone()),
                pattern_custom_emoji_id: Some(s.pattern_document_id),
                center_color: Some(s.center_color),
                edge_color: Some(s.edge_color),
                pattern_color: Some(s.pattern_color),
                text_color: Some(s.text_color),
            }),
            _ => None,
        }
    }

    /// pyrofork `EmojiStatus.write`: a collectible by its gift, else the
    /// custom emoji (0 without one).
    pub fn to_raw(&self) -> enums::EmojiStatus {
        match self.gift_id.filter(|id| *id != 0) {
            Some(collectible_id) => types::InputEmojiStatusCollectible {
                collectible_id,
                until: self.until_date,
            }
            .into(),
            None => types::EmojiStatus {
                document_id: self.custom_emoji_id.unwrap_or_default(),
                until: self.until_date,
            }
            .into(),
        }
    }
}

/// A site with its own browser setting (pyrofork `WebDomainException`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WebDomainException {
    /// The address the exception was made for.
    pub url: String,
    /// Its domain.
    pub domain: String,
    /// The site's title.
    pub title: String,
    /// The custom emoji of its icon.
    pub favicon_custom_emoji_id: Option<i64>,
}

impl WebDomainException {
    /// pyrofork `WebDomainException._parse`.
    pub fn from_raw(exception: &enums::WebDomainException) -> WebDomainException {
        let enums::WebDomainException::WebDomainException(e) = exception;
        WebDomainException {
            url: e.url.clone(),
            domain: e.domain.clone(),
            title: e.title.clone(),
            favicon_custom_emoji_id: e.favicon,
        }
    }
}

/// How links are opened (pyrofork `WebBrowserSettings`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WebBrowserSettings {
    /// Links open in an external browser by default.
    pub open_external_browser: bool,
    /// The in-app browser shows a close button.
    pub display_close_button: bool,
    /// Sites opened in the external browser.
    pub external_exceptions: Vec<WebDomainException>,
    /// Sites opened in the in-app browser.
    pub in_app_exceptions: Vec<WebDomainException>,
}

impl WebBrowserSettings {
    /// pyrofork `WebBrowserSettings._parse`: `None` for
    /// account.webBrowserSettingsNotModified.
    pub fn from_raw(settings: &enums::account::WebBrowserSettings) -> Option<WebBrowserSettings> {
        let enums::account::WebBrowserSettings::WebBrowserSettings(s) = settings else {
            return None;
        };
        Some(WebBrowserSettings {
            open_external_browser: s.open_external_browser,
            display_close_button: s.display_close_button,
            external_exceptions: s
                .external_exceptions
                .iter()
                .map(WebDomainException::from_raw)
                .collect(),
            in_app_exceptions: s
                .inapp_exceptions
                .iter()
                .map(WebDomainException::from_raw)
                .collect(),
        })
    }
}
