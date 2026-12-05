//! pyrofork `Message.click` (D174): presses a button of the message's
//! keyboard.

use std::time::Duration;

use pyrorust_tl::{enums, functions};

use crate::methods::message_replies::MessageReply;
use crate::types::{Chat, InlineButtonAction, Message, ReplyMarkup};
use crate::utils::input_user;
use crate::{Client, ClientError, SendOptions};

/// The button [`Message::click`] presses (pyrofork's `x` and `y`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ButtonRef {
    /// The button at this index of the keyboard read row by row (pyrofork's
    /// `x` alone; a negative index counts from the end, as Python's).
    Index(isize),
    /// The button at column `x` of row `y` (negative: from the end).
    At {
        /// Its column.
        x: isize,
        /// Its row.
        y: isize,
    },
    /// The first button with this text (pyrofork's `x` as a `str`).
    Label(String),
}

impl Default for ButtonRef {
    /// pyrofork's default: the first button.
    fn default() -> ButtonRef {
        ButtonRef::Index(0)
    }
}

impl From<i32> for ButtonRef {
    fn from(index: i32) -> ButtonRef {
        ButtonRef::Index(index as isize)
    }
}

impl From<(i32, i32)> for ButtonRef {
    fn from((x, y): (i32, i32)) -> ButtonRef {
        ButtonRef::At {
            x: x as isize,
            y: y as isize,
        }
    }
}

impl From<&str> for ButtonRef {
    fn from(label: &str) -> ButtonRef {
        ButtonRef::Label(label.to_string())
    }
}

impl From<String> for ButtonRef {
    fn from(label: String) -> ButtonRef {
        ButtonRef::Label(label)
    }
}

/// Options of [`Message::click`] (pyrofork's keyword arguments).
#[derive(Debug, Clone)]
pub struct ClickOptions {
    /// For a reply keyboard: quote the message (see [`MessageReply`]).
    pub quote: Option<bool>,
    /// How long the bot has to answer a callback button.
    pub timeout: Duration,
    /// The account's two-step verification password, for a callback button
    /// that requires it.
    pub password: Option<String>,
}

impl Default for ClickOptions {
    /// pyrofork's defaults: a timeout of 10 seconds.
    fn default() -> ClickOptions {
        ClickOptions {
            quote: None,
            timeout: Duration::from_secs(10),
            password: None,
        }
    }
}

/// What pressing a button gave (pyrofork's `click` returns any of these).
#[derive(Debug, Clone, PartialEq)]
pub enum ClickResult {
    /// The bot's answer to a callback button.
    CallbackAnswer(enums::messages::BotCallbackAnswer),
    /// The address of a URL button.
    Url(String),
    /// The address of the web app of a web app button.
    WebApp(String),
    /// The user of a user profile button.
    Chat(Box<Chat>),
    /// The query of a switch inline button.
    SwitchInlineQuery(String),
    /// The query of a switch inline button for the current chat.
    SwitchInlineQueryCurrentChat(String),
    /// The message sent with a reply keyboard button's text (pyrofork
    /// returns nothing).
    Replied(Box<Message>),
}

/// Python's index of a sequence of `len` items (negative from the end).
fn python_index(index: isize, len: usize) -> Option<usize> {
    let len = isize::try_from(len).ok()?;
    let at = if index < 0 { index + len } else { index };
    (0..len).contains(&at).then_some(at as usize)
}

/// The button of `keyboard` that `button` designates, with pyrofork's
/// ValueErrors.
fn find<'a, T>(
    keyboard: &'a [Vec<T>],
    button: &ButtonRef,
    text: impl Fn(&T) -> &str,
) -> Result<&'a T, ClientError> {
    match button {
        ButtonRef::Index(x) => {
            let all: Vec<&T> = keyboard.iter().flatten().collect();
            python_index(*x, all.len())
                .map(|at| all[at])
                .ok_or(ClientError::InvalidArgument(
                    "the button at this index doesn't exist",
                ))
        }
        ButtonRef::At { x, y } => python_index(*y, keyboard.len())
            .map(|y| &keyboard[y])
            .and_then(|row| python_index(*x, row.len()).map(|x| &row[x]))
            .ok_or(ClientError::InvalidArgument(
                "the button at this position doesn't exist",
            )),
        ButtonRef::Label(label) => keyboard.iter().flatten().find(|b| text(b) == label).ok_or(
            ClientError::InvalidArgument("the button with this label doesn't exist"),
        ),
    }
}

impl Message {
    /// Presses a button of the message's keyboard (pyrofork
    /// `Message.click`). Of an inline keyboard: a callback button asks the
    /// bot (with the password when it requires one and has no data, as
    /// pyrofork's), a URL button gives its address, a web app button opens
    /// the web app for the sender bot (`via_bot`, else a bot `from_user`)
    /// on [`crate::ClientConfig::client_platform`], a user profile button
    /// gives the user's chat and a switch inline button its query; other
    /// buttons are `InvalidArgument`. Of a reply keyboard: replies with the
    /// button's text.
    pub async fn click(
        &self,
        client: &Client,
        button: impl Into<ButtonRef>,
        options: ClickOptions,
    ) -> Result<ClickResult, ClientError> {
        let button = button.into();
        match &self.reply_markup {
            Some(ReplyMarkup::InlineKeyboard(markup)) => {
                let button = find(&markup.inline_keyboard, &button, |b| &b.text)?;
                self.click_inline(client, &button.action, options).await
            }
            Some(ReplyMarkup::ReplyKeyboard(markup)) => {
                let button = find(&markup.keyboard, &button, |b| &b.text)?;
                let reply = MessageReply {
                    quote: options.quote,
                    reply_in_chat_id: None,
                };
                let sent = self
                    .reply_text(client, &button.text, reply, SendOptions::default())
                    .await?;
                Ok(ClickResult::Replied(Box::new(sent)))
            }
            _ => Err(ClientError::InvalidArgument(
                "the message doesn't contain any keyboard",
            )),
        }
    }

    async fn click_inline(
        &self,
        client: &Client,
        action: &InlineButtonAction,
        options: ClickOptions,
    ) -> Result<ClickResult, ClientError> {
        let chat = self
            .chat
            .as_ref()
            .map(|c| c.id)
            .ok_or(ClientError::InvalidArgument("the message has no chat"))?;
        match action {
            InlineButtonAction::Callback { data, .. } if !data.is_empty() => {
                let answer = client
                    .request_callback_answer(chat, self.id, data.clone(), None, options.timeout)
                    .await?;
                Ok(ClickResult::CallbackAnswer(answer))
            }
            InlineButtonAction::Callback {
                data,
                requires_password: true,
            } => {
                let password = options.password.ok_or(ClientError::InvalidArgument(
                    "this button requires a password",
                ))?;
                let answer = client
                    .request_callback_answer(
                        chat,
                        self.id,
                        data.clone(),
                        Some(&password),
                        options.timeout,
                    )
                    .await?;
                Ok(ClickResult::CallbackAnswer(answer))
            }
            InlineButtonAction::Url(url) if !url.is_empty() => Ok(ClickResult::Url(url.clone())),
            InlineButtonAction::WebApp(url) => {
                let bot = self
                    .via_bot
                    .as_ref()
                    .map(|b| b.id)
                    .filter(|&id| id != 0)
                    .or(self
                        .from_user
                        .as_ref()
                        .filter(|u| u.is_bot)
                        .map(|u| u.id)
                        .filter(|&id| id != 0))
                    .ok_or(ClientError::InvalidArgument(
                        "this button requires a bot as the sender",
                    ))?;
                let peer = client.resolve_peer(chat).await?;
                let bot = input_user(&client.resolve_peer(bot).await?)
                    .ok_or(ClientError::InvalidArgument("the sender is not a bot"))?;
                let enums::WebViewResult::WebViewResultUrl(r) = client
                    .invoke(&functions::messages::RequestWebView {
                        from_bot_menu: false,
                        silent: false,
                        compact: false,
                        fullscreen: false,
                        peer,
                        bot,
                        url: Some(url.clone()),
                        start_param: None,
                        theme_params: None,
                        platform: client.config().client_platform.value().to_string(),
                        reply_to: None,
                        send_as: None,
                    })
                    .await?;
                Ok(ClickResult::WebApp(r.url))
            }
            InlineButtonAction::UserProfile(user_id) if *user_id != 0 => Ok(ClickResult::Chat(
                Box::new(client.get_chat(*user_id).await?),
            )),
            InlineButtonAction::SwitchInlineQuery(query) if !query.is_empty() => {
                Ok(ClickResult::SwitchInlineQuery(query.clone()))
            }
            InlineButtonAction::SwitchInlineQueryCurrentChat(query) if !query.is_empty() => {
                Ok(ClickResult::SwitchInlineQueryCurrentChat(query.clone()))
            }
            _ => Err(ClientError::InvalidArgument(
                "this button is not supported yet",
            )),
        }
    }
}
