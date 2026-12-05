//! Keyboard helpers (pyrofork `pyrogram.helpers`, from pyromod, D175):
//! `ikb`, `btn`, `bki`, `ntb`, `kb`, `kbtn`, `force_reply` and
//! `array_chunk`.

use crate::types::{
    InlineButtonAction, InlineKeyboardButton, InlineKeyboardMarkup, KeyboardButton, LoginUrl,
    ReplyKeyboardMarkup, ReplyMarkup,
};

/// What a button made by [`btn`] does (pyrofork's `type`, the name of an
/// `InlineKeyboardButton` argument).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ButtonType {
    /// `callback_data` (the default).
    #[default]
    CallbackData,
    /// `url`.
    Url,
    /// `switch_inline_query`.
    SwitchInlineQuery,
    /// `switch_inline_query_current_chat`.
    SwitchInlineQueryCurrentChat,
    /// `callback_game` (its value is ignored).
    CallbackGame,
    /// `user_id` (its value is the user's id).
    UserId,
    /// `web_app` (its value is the web app's URL).
    WebApp,
    /// `login_url` (its value is the URL).
    LoginUrl,
    /// `copy_text`.
    CopyText,
}

/// A button as pyrofork's helpers write it: its text, value and type
/// (pyrofork's `"text"`, `("text", "value")` or `("text", "value",
/// "type")`; `ntb`'s `[text, value]` or `[text, value, type]`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ButtonSpec {
    /// Its text.
    pub text: String,
    /// Its value (none: a game button's, or a button `ntb` can't read).
    pub value: Option<String>,
    /// Its type.
    pub kind: ButtonType,
}

impl From<&str> for ButtonSpec {
    /// A callback button whose data is its text (pyrofork's `btn(button,
    /// button)` of a string).
    fn from(text: &str) -> ButtonSpec {
        ButtonSpec {
            text: text.to_string(),
            value: Some(text.to_string()),
            kind: ButtonType::CallbackData,
        }
    }
}

impl From<(&str, &str)> for ButtonSpec {
    fn from((text, value): (&str, &str)) -> ButtonSpec {
        ButtonSpec {
            text: text.to_string(),
            value: Some(value.to_string()),
            kind: ButtonType::CallbackData,
        }
    }
}

impl From<(String, String)> for ButtonSpec {
    fn from((text, value): (String, String)) -> ButtonSpec {
        ButtonSpec {
            text,
            value: Some(value),
            kind: ButtonType::CallbackData,
        }
    }
}

impl From<(&str, &str, ButtonType)> for ButtonSpec {
    fn from((text, value, kind): (&str, &str, ButtonType)) -> ButtonSpec {
        ButtonSpec {
            text: text.to_string(),
            value: Some(value.to_string()),
            kind,
        }
    }
}

/// An inline keyboard button (pyrofork `btn(text, value, type)`). A user
/// id that isn't a number is 0.
pub fn btn(text: &str, value: &str, kind: ButtonType) -> InlineKeyboardButton {
    let value = value.to_string();
    let action = match kind {
        ButtonType::CallbackData => InlineButtonAction::Callback {
            data: value.into_bytes(),
            requires_password: false,
        },
        ButtonType::Url => InlineButtonAction::Url(value),
        ButtonType::SwitchInlineQuery => InlineButtonAction::SwitchInlineQuery(value),
        ButtonType::SwitchInlineQueryCurrentChat => {
            InlineButtonAction::SwitchInlineQueryCurrentChat(value)
        }
        ButtonType::CallbackGame => InlineButtonAction::Game,
        ButtonType::UserId => InlineButtonAction::UserProfile(value.parse().unwrap_or(0)),
        ButtonType::WebApp => InlineButtonAction::WebApp(value),
        ButtonType::LoginUrl => InlineButtonAction::LoginUrl(LoginUrl {
            url: value,
            ..LoginUrl::default()
        }),
        ButtonType::CopyText => InlineButtonAction::CopyText(value),
    };
    InlineKeyboardButton::new(text, action)
}

/// An inline keyboard from rows of buttons (pyrofork `ikb`).
pub fn ikb<R, B>(rows: impl IntoIterator<Item = R>) -> InlineKeyboardMarkup
where
    R: IntoIterator<Item = B>,
    B: Into<ButtonSpec>,
{
    InlineKeyboardMarkup {
        inline_keyboard: rows
            .into_iter()
            .map(|row| {
                row.into_iter()
                    .map(|b| {
                        let b = b.into();
                        btn(&b.text, b.value.as_deref().unwrap_or_default(), b.kind)
                    })
                    .collect()
            })
            .collect(),
        ..InlineKeyboardMarkup::default()
    }
}

/// A button as [`btn`] takes it (pyrofork `ntb`): the first of its callback
/// data, URL, switch inline query, switch inline query for the current chat
/// and game that it has; a button with none of them is a game button
/// without a value, as pyrofork's.
pub fn ntb(button: &InlineKeyboardButton) -> ButtonSpec {
    let (value, kind) = match &button.action {
        InlineButtonAction::Callback { data, .. } if !data.is_empty() => (
            Some(String::from_utf8_lossy(data).into_owned()),
            ButtonType::CallbackData,
        ),
        InlineButtonAction::Url(url) if !url.is_empty() => (Some(url.clone()), ButtonType::Url),
        InlineButtonAction::SwitchInlineQuery(q) if !q.is_empty() => {
            (Some(q.clone()), ButtonType::SwitchInlineQuery)
        }
        InlineButtonAction::SwitchInlineQueryCurrentChat(q) if !q.is_empty() => {
            (Some(q.clone()), ButtonType::SwitchInlineQueryCurrentChat)
        }
        _ => (None, ButtonType::CallbackGame),
    };
    ButtonSpec {
        text: button.text.clone(),
        value,
        kind,
    }
}

/// The rows of an inline keyboard as [`ikb`] takes them (pyrofork `bki`).
pub fn bki(keyboard: &InlineKeyboardMarkup) -> Vec<Vec<ButtonSpec>> {
    keyboard
        .inline_keyboard
        .iter()
        .map(|row| row.iter().map(ntb).collect())
        .collect()
}

/// A reply keyboard from rows of buttons (pyrofork `kb`); `options` gives
/// the other fields.
pub fn kb<R, B>(rows: impl IntoIterator<Item = R>, options: ReplyKeyboardMarkup) -> ReplyMarkup
where
    R: IntoIterator<Item = B>,
    B: Into<KeyboardButton>,
{
    ReplyMarkup::ReplyKeyboard(ReplyKeyboardMarkup {
        keyboard: rows
            .into_iter()
            .map(|row| row.into_iter().map(Into::into).collect())
            .collect(),
        ..options
    })
}

/// A reply keyboard button with this text (pyrofork `kbtn`, its
/// `KeyboardButton`).
pub fn kbtn(text: &str) -> KeyboardButton {
    KeyboardButton::from(text)
}

/// A forced reply (pyrofork `force_reply`; pyrofork's default is
/// `selective=True`).
pub fn force_reply(selective: bool) -> ReplyMarkup {
    ReplyMarkup::ForceReply {
        selective,
        placeholder: None,
    }
}

/// `input` in chunks of `size` (pyrofork `array_chunk`; a size of 0 is no
/// chunk, where pyrofork's range raises).
pub fn array_chunk<T: Clone>(input: &[T], size: usize) -> Vec<Vec<T>> {
    if size == 0 {
        return Vec::new();
    }
    input.chunks(size).map(<[T]>::to_vec).collect()
}
