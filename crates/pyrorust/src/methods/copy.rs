//! Copying messages (port of pyrofork `copy_message`, `Message.copy` and
//! `copied_reply_markup`).

use crate::methods::media::SendMediaOptions;
use crate::methods::media_misc::{ContactAttributes, LocationAttributes, VenueAttributes};
use pyrorust_tl::{enums, functions, types};

use crate::client::random_id;
use crate::methods::messages::{GetMessagesOptions, MessageIds, RawMessages};
use crate::methods::rich_messages::RichSource;
use crate::methods::todo::SendTodoOptions;
use crate::parser::ParseMode;
use crate::reply::ReplyParams;
use crate::types::{
    InlineButtonAction, InlineKeyboardButton, InlineKeyboardMarkup, InputTodoTask, KeyboardButton,
    KeyboardButtonKind, Message, MessageEntity, MessageMediaType, ReplyKeyboardMarkup, ReplyMarkup,
    RichMessageCopy,
};
use crate::SendRichMessageOptions;
use crate::{Client, ClientError, PeerRef, SendOptions};

/// The keyboard of a copy (pyrofork's `reply_markup` of `copy_message`:
/// not given, `None` or a markup).
#[derive(Debug, Clone, Default, PartialEq)]
pub enum CopyReplyMarkup {
    /// The original keyboard. Of a message this account didn't send, only
    /// the buttons that don't act on behalf of another bot stay (pyrofork
    /// `copied_reply_markup`).
    #[default]
    Keep,
    /// No keyboard.
    Remove,
    /// This keyboard.
    Set(ReplyMarkup),
}

/// Options of [`Client::copy_message`] and [`Message::copy`].
#[derive(Debug, Clone, Default)]
pub struct CopyOptions {
    /// A new caption of a media; the original one (with its formatting) is
    /// kept when `None`, `Some("")` removes it.
    pub caption: Option<String>,
    /// Parse mode of the new caption and of the quote (the client's when
    /// `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the new caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    /// Cover the media with a spoiler or not (the original's when `None`).
    pub has_spoiler: Option<bool>,
    /// Send silently.
    pub disable_notification: bool,
    /// Send in this forum topic / thread.
    pub message_thread_id: Option<i32>,
    /// Quote this part of the replied message ([`Message::copy`]).
    pub quote_text: Option<String>,
    /// Entities of the quote instead of parsing.
    pub quote_entities: Option<Vec<MessageEntity>>,
    /// Reply to this message.
    pub reply_to_message_id: Option<i32>,
    /// The chat of the replied message, when it is another chat.
    pub reply_to_chat_id: Option<PeerRef>,
    /// Schedule for this unix time.
    pub schedule_date: Option<i32>,
    /// Protect from forwarding and saving.
    pub protect_content: bool,
    /// Pay for sending above the free broadcast limit (bots).
    pub allow_paid_broadcast: bool,
    /// Show the caption / link preview above the media (the original's
    /// place when `None`).
    pub invert_media: Option<bool>,
    /// The keyboard of the copy.
    pub reply_markup: CopyReplyMarkup,
}

impl Client {
    /// Copies a message: sends its content again, without a link to the
    /// original (pyrofork `copy_message`).
    pub async fn copy_message(
        &self,
        chat: impl Into<PeerRef>,
        from_chat: impl Into<PeerRef>,
        message_id: i32,
        options: CopyOptions,
    ) -> Result<Message, ClientError> {
        let get = GetMessagesOptions {
            replies: 0,
            ..GetMessagesOptions::default()
        };
        let message = self
            .get_messages(from_chat, MessageIds::Ids(vec![message_id]), get)
            .await?
            .into_iter()
            .next()
            .ok_or(ClientError::UnexpectedAnswer("no message read"))?;
        message.copy(self, chat, options).await
    }

    /// pyrofork `copied_reply_markup`: the keyboard of a message this account
    /// didn't send, as it can be copied.
    async fn copied_reply_markup(&self, markup: ReplyMarkup) -> ReplyMarkup {
        match markup {
            ReplyMarkup::InlineKeyboard(m) => {
                let mut rows = Vec::with_capacity(m.inline_keyboard.len());
                for row in m.inline_keyboard {
                    let mut buttons = Vec::with_capacity(row.len());
                    for button in row {
                        buttons.push(self.copied_inline_button(button).await);
                    }
                    rows.push(buttons);
                }
                ReplyMarkup::InlineKeyboard(InlineKeyboardMarkup {
                    inline_keyboard: rows,
                    force_reply: false,
                })
            }
            // A web app opened from the keyboard would get this bot's user
            // data: it is only a text button in a copy.
            ReplyMarkup::ReplyKeyboard(m) => ReplyMarkup::ReplyKeyboard(ReplyKeyboardMarkup {
                keyboard: m
                    .keyboard
                    .into_iter()
                    .map(|row| {
                        row.into_iter()
                            .map(|b| match b.kind {
                                KeyboardButtonKind::WebApp(_) => KeyboardButton {
                                    kind: KeyboardButtonKind::Text,
                                    ..b
                                },
                                _ => b,
                            })
                            .collect()
                    })
                    .collect(),
                ..m
            }),
            other => other,
        }
    }

    /// pyrofork `copied_inline_button`: links, copy buttons and user profiles
    /// stay, login buttons become links, the buttons acting on behalf of the
    /// bot that sent them are disabled.
    async fn copied_inline_button(&self, button: InlineKeyboardButton) -> InlineKeyboardButton {
        let action = match button.action {
            InlineButtonAction::Buy => {
                return InlineKeyboardButton {
                    text: button.text,
                    action: InlineButtonAction::Disabled,
                    style: None,
                    icon_custom_emoji_id: None,
                }
            }
            InlineButtonAction::Url(url) => InlineButtonAction::Url(url),
            InlineButtonAction::CopyText(text) => InlineButtonAction::CopyText(text),
            InlineButtonAction::LoginUrl(login) => InlineButtonAction::Url(login.url),
            InlineButtonAction::UserProfile(id) => match self.resolve_peer(id).await {
                Ok(_) => InlineButtonAction::UserProfile(id),
                // A user this account can't reach: a link opens its profile
                // for those who can.
                Err(_) => InlineButtonAction::Url(format!("tg://user?id={id}")),
            },
            _ => InlineButtonAction::Disabled,
        };
        InlineKeyboardButton { action, ..button }
    }
}

impl Message {
    /// pyrofork `Message._sent_by_this_account`: the buttons of this message
    /// were made by this account (it sent the message, not via another bot,
    /// or the message was sent via this bot).
    fn sent_by_this_account(&self, client: &Client) -> bool {
        let me = client.me().map(|u| u.id);
        if let Some(bot) = &self.via_bot {
            return me == Some(bot.id);
        }
        self.outgoing || (me.is_some() && self.from_user.as_ref().map(|u| u.id) == me)
    }

    /// Copies this message to `chat` (pyrofork `Message.copy`): text, the
    /// media sent by file id (photos, live photos, videos, ...), contacts,
    /// locations, venues and dice. Service and empty messages, and the media
    /// pyrorust can't send yet (polls, games, link previews of their own,
    /// stories, ...) are errors (D57).
    pub async fn copy(
        &self,
        client: &Client,
        chat: impl Into<PeerRef>,
        options: CopyOptions,
    ) -> Result<Message, ClientError> {
        if self.service.is_some() {
            return Err(ClientError::InvalidArgument(
                "service messages cannot be copied",
            ));
        }
        if self.empty {
            return Err(ClientError::InvalidArgument(
                "empty messages cannot be copied",
            ));
        }
        let invert_media = options.invert_media.unwrap_or(self.invert_media);
        // Only the original keyboard may be lost to a copy made on the
        // server (rich messages).
        let keeps_reply_markup = options.reply_markup == CopyReplyMarkup::Keep;
        let reply_markup = match options.reply_markup {
            CopyReplyMarkup::Keep => match self.reply_markup.clone() {
                Some(m) if !self.sent_by_this_account(client) => {
                    Some(client.copied_reply_markup(m).await)
                }
                other => other,
            },
            CopyReplyMarkup::Remove => None,
            CopyReplyMarkup::Set(m) => Some(m),
        };
        if self.media == Some(MessageMediaType::Game) && !is_bot(client) {
            return Err(ClientError::InvalidArgument(
                "users cannot send messages with games",
            ));
        }
        if let Some(text) = &self.text {
            // What is kept from the original message isn't parsed; the
            // quote follows parse_mode.
            let send = SendOptions {
                parse_mode: Some(ParseMode::Disabled),
                entities: Some(self.entities.clone()),
                disable_web_page_preview: self.media != Some(MessageMediaType::WebPagePreview),
                disable_notification: options.disable_notification,
                reply_to_message_id: options.reply_to_message_id,
                message_thread_id: options.message_thread_id,
                reply_to_chat_id: options.reply_to_chat_id,
                quote_text: options.quote_text,
                quote_entities: options.quote_entities,
                quote_parse_mode: Some(options.parse_mode.unwrap_or(client.config().parse_mode)),
                schedule_date: options.schedule_date,
                protect_content: options.protect_content,
                allow_paid_broadcast: options.allow_paid_broadcast,
                invert_media,
                reply_markup,
                ..SendOptions::default()
            };
            return client.send_message(chat, text, send).await;
        }
        let Some(media) = self.media else {
            if self.rich_message.is_some() {
                let options = CopyOptions {
                    reply_markup: CopyReplyMarkup::Remove,
                    ..options
                };
                return self
                    .copy_rich_message(
                        client,
                        chat.into(),
                        options,
                        reply_markup,
                        keeps_reply_markup,
                    )
                    .await;
            }
            return Err(ClientError::InvalidArgument(
                "this message cannot be copied",
            ));
        };
        let base = SendMediaOptions {
            parse_mode: options.parse_mode,
            disable_notification: options.disable_notification,
            reply_to_message_id: options.reply_to_message_id,
            message_thread_id: options.message_thread_id,
            reply_to_chat_id: options.reply_to_chat_id,
            quote_text: options.quote_text,
            quote_entities: options.quote_entities,
            schedule_date: options.schedule_date,
            protect_content: options.protect_content,
            allow_paid_broadcast: options.allow_paid_broadcast,
            reply_markup,
            ..SendMediaOptions::default()
        };
        let file_id = match media {
            MessageMediaType::Photo => self.photo.as_ref().map(|p| &p.file_id),
            MessageMediaType::Audio => self.audio.as_ref().map(|m| &m.info.file_id),
            MessageMediaType::Document => self.document.as_ref().map(|m| &m.info.file_id),
            MessageMediaType::Video => self.video.as_ref().map(|m| &m.info.file_id),
            MessageMediaType::Animation => self.animation.as_ref().map(|m| &m.info.file_id),
            MessageMediaType::Voice => self.voice.as_ref().map(|m| &m.info.file_id),
            MessageMediaType::Sticker => self.sticker.as_ref().map(|m| &m.info.file_id),
            MessageMediaType::VideoNote => self.video_note.as_ref().map(|m| &m.info.file_id),
            MessageMediaType::Contact => {
                let c = self.contact.as_ref().ok_or(NO_CONTENT)?;
                let attributes = ContactAttributes {
                    last_name: c.last_name.clone(),
                    vcard: c.vcard.clone(),
                };
                return client
                    .send_contact(chat, &c.phone_number, &c.first_name, attributes, base)
                    .await;
            }
            MessageMediaType::Location => {
                // A live location is copied where it is, as TDLib copies it:
                // only its sender can update it.
                let l = self.location.as_ref().ok_or(NO_CONTENT)?;
                let attributes = LocationAttributes {
                    horizontal_accuracy: l.horizontal_accuracy.map(f64::from),
                };
                return client
                    .send_location(chat, l.latitude, l.longitude, attributes, base)
                    .await;
            }
            MessageMediaType::Venue => {
                let v = self.venue.as_ref().ok_or(NO_CONTENT)?;
                let l = v.location.as_ref().ok_or(NO_CONTENT)?;
                let venue = VenueAttributes {
                    title: v.title.clone(),
                    address: v.address.clone(),
                    foursquare_id: v.foursquare_id.clone(),
                    foursquare_type: Some(v.foursquare_type.clone()),
                };
                return client
                    .send_venue(chat, l.latitude, l.longitude, venue, base)
                    .await;
            }
            MessageMediaType::Dice => {
                // Telegram rolls it again: only the emoji can be the same.
                let d = self.dice.as_ref().ok_or(NO_CONTENT)?;
                return client.send_dice(chat, &d.emoji, base).await;
            }
            MessageMediaType::Todo => {
                // What is kept from the list isn't parsed; the quote
                // follows parse_mode.
                let t = self.todo.as_ref().ok_or(NO_CONTENT)?;
                let entities = client.reachable_entities(&t.entities).await?;
                let mut tasks = Vec::with_capacity(t.tasks.len());
                for task in &t.tasks {
                    tasks.push(InputTodoTask {
                        title: task.title.clone(),
                        entities: Some(client.reachable_entities(&task.entities).await?),
                        id: None,
                    });
                }
                let send = SendTodoOptions {
                    entities: Some(entities),
                    can_append: t.can_append,
                    can_complete: t.can_complete,
                    parse_mode: Some(ParseMode::Disabled),
                    quote_parse_mode: Some(
                        options.parse_mode.unwrap_or(client.config().parse_mode),
                    ),
                    disable_notification: base.disable_notification,
                    message_thread_id: base.message_thread_id,
                    reply_to_message_id: base.reply_to_message_id,
                    reply_to_chat_id: base.reply_to_chat_id,
                    quote_text: base.quote_text,
                    quote_entities: base.quote_entities,
                    schedule_date: base.schedule_date,
                    protect_content: base.protect_content,
                    allow_paid_broadcast: base.allow_paid_broadcast,
                    reply_markup: base.reply_markup,
                    ..SendTodoOptions::default()
                };
                return client.send_todo(chat, &t.title, &tasks, send).await;
            }
            MessageMediaType::Poll
            | MessageMediaType::Game
            | MessageMediaType::WebPagePreview
            | MessageMediaType::Story => {
                return Err(ClientError::InvalidArgument(
                    "polls, games, link previews and stories cannot be copied yet",
                ))
            }
            _ => return Err(ClientError::InvalidArgument("unknown media type")),
        };
        let file_id = file_id.ok_or(NO_CONTENT)?;
        let media_options = SendMediaOptions {
            has_spoiler: options.has_spoiler.unwrap_or(self.has_media_spoiler),
            invert_media,
            ..base
        };
        // Stickers and video notes have no caption.
        if matches!(
            media,
            MessageMediaType::Sticker | MessageMediaType::VideoNote
        ) {
            return client.send_cached_media(chat, file_id, media_options).await;
        }
        let live_video = self
            .photo
            .as_ref()
            .and_then(|p| p.live_video.as_ref())
            .map(|v| crate::InputFile::FileId(v.info.file_id.clone()));
        let (caption, caption_entities, parse_mode) = match options.caption {
            Some(caption) => (caption, options.caption_entities, options.parse_mode),
            // The original caption isn't markup: its formatting comes from
            // the entities.
            None => (
                self.caption.clone().unwrap_or_default(),
                Some(self.entities.clone()),
                Some(ParseMode::Disabled),
            ),
        };
        let media_options = SendMediaOptions {
            caption: Some(caption),
            caption_entities,
            parse_mode,
            quote_parse_mode: Some(options.parse_mode.unwrap_or(client.config().parse_mode)),
            live_video,
            ..media_options
        };
        client.send_cached_media(chat, file_id, media_options).await
    }
}

impl Message {
    /// pyrofork `Message._copy_rich_message`: the rich message sent again
    /// with its blocks, media, mentions and buttons, and the reply markup,
    /// as TDLib copies it. If Telegram refuses what its blocks became, the
    /// message is copied on the server instead, as a forward without the
    /// author, which keeps the content but not its buttons: unless the
    /// caller gave the reply markup, which the forward would lose.
    async fn copy_rich_message(
        &self,
        client: &Client,
        chat: PeerRef,
        options: CopyOptions,
        reply_markup: Option<ReplyMarkup>,
        keeps_reply_markup: bool,
    ) -> Result<Message, ClientError> {
        let mut rich = self.rich_message.as_ref().and_then(|r| r.raw.clone());
        // Bots keep the buttons of the blocks of their own messages: those
        // of others act on behalf of another bot.
        let keeps_bot_buttons = is_bot(client) && self.sent_by_this_account(client);
        let send = SendRichMessageOptions {
            disable_notification: options.disable_notification,
            message_thread_id: options.message_thread_id,
            reply_to_message_id: options.reply_to_message_id,
            reply_to_chat_id: options.reply_to_chat_id.clone(),
            quote_text: options.quote_text.clone(),
            quote_entities: options.quote_entities.clone(),
            parse_mode: Some(options.parse_mode.unwrap_or(client.config().parse_mode)),
            schedule_date: options.schedule_date,
            protect_content: options.protect_content,
            allow_paid_broadcast: options.allow_paid_broadcast,
            reply_markup,
            ..SendRichMessageOptions::default()
        };
        for attempt in 0..2 {
            // The full message: only part of it came along, or the
            // references to its files are too old.
            if attempt > 0 || rich.as_ref().is_none_or(|r| r.part) {
                rich = self.read_rich_message(client).await?;
            }
            let Some(rich_message) = rich.as_deref() else {
                break;
            };
            let copy = RichMessageCopy {
                rich_message,
                keeps_bot_buttons,
            };
            match client
                .send_rich(chat.clone(), RichSource::Copy(copy), send.clone())
                .await
            {
                Ok(message) => return Ok(message),
                Err(e)
                    if e.rpc().is_some_and(|r| {
                        r.id == "FILE_REFERENCE_EXPIRED" || r.id == "FILE_REFERENCE_INVALID"
                    }) => {}
                Err(e) if e.rpc().is_some_and(|r| r.code == 400) => {
                    if !keeps_reply_markup {
                        return Err(e);
                    }
                    tracing::warn!(
                        error = %e,
                        message_id = self.id,
                        "the rich message can't be sent again: it's copied on the server, without its buttons"
                    );
                    break;
                }
                Err(e) => return Err(e),
            }
        }
        self.forward_rich_message(client, chat, &options).await
    }

    /// pyrofork `Message._read_rich_message`: the full rich message of this
    /// message as Telegram has it now, or `None` if it can't be read.
    async fn read_rich_message(
        &self,
        client: &Client,
    ) -> Result<Option<Box<types::RichMessage>>, ClientError> {
        let chat = self.chat.as_ref().ok_or(NO_CHAT)?;
        let request = async {
            let peer = client.resolve_peer(chat.id).await?;
            client
                .invoke(&functions::messages::GetRichMessage { peer, id: self.id })
                .await
        };
        let answer = match request.await {
            Ok(answer) => answer,
            Err(e) if e.rpc().is_some_and(|r| r.code == 400) => return Ok(None),
            Err(e) => return Err(e),
        };
        Ok(RawMessages::from(answer)
            .messages
            .into_iter()
            .find_map(|m| match m {
                enums::Message::Message(m) if m.id == self.id => {
                    m.rich_message.map(|enums::RichMessage::RichMessage(r)| r)
                }
                _ => None,
            }))
    }

    /// pyrofork `Message._forward_rich_message`: the rich message copied on
    /// the server, as a forward without the author.
    async fn forward_rich_message(
        &self,
        client: &Client,
        chat: PeerRef,
        options: &CopyOptions,
    ) -> Result<Message, ClientError> {
        let to_peer = client.resolve_peer(chat).await?;
        let reply_to = match options.reply_to_message_id.filter(|id| *id != 0) {
            Some(id) => {
                client
                    .reply_to(
                        &to_peer,
                        ReplyParams {
                            reply_to_message_id: Some(id),
                            message_thread_id: options.message_thread_id,
                            reply_to_chat_id: options.reply_to_chat_id.as_ref(),
                            quote_text: options.quote_text.as_deref(),
                            quote_entities: options.quote_entities.as_deref(),
                            parse_mode: options.parse_mode,
                            ..ReplyParams::default()
                        },
                    )
                    .await?
            }
            None => None,
        };
        let chat_id = self.chat.as_ref().ok_or(NO_CHAT)?.id;
        let request = functions::messages::ForwardMessages {
            silent: options.disable_notification,
            background: false,
            with_my_score: false,
            drop_author: true,
            drop_media_captions: false,
            noforwards: options.protect_content,
            allow_paid_floodskip: options.allow_paid_broadcast,
            from_ephemeral: false,
            from_peer: client.resolve_peer(chat_id).await?,
            id: vec![self.id],
            random_id: vec![random_id()],
            to_peer,
            top_msg_id: if reply_to.is_some() {
                None
            } else {
                options.message_thread_id
            },
            reply_to,
            schedule_date: options.schedule_date,
            schedule_repeat_period: None,
            send_as: None,
            quick_reply_shortcut: None,
            effect: None,
            video_timestamp: None,
            allow_paid_stars: None,
            suggested_post: None,
        };
        let answer = client.invoke(&request).await?;
        client
            .message_from_updates(&answer, false)
            .await?
            .ok_or(ClientError::UnexpectedAnswer("no message in the answer"))
    }
}

/// A message without its chat (not made by pyrorust's parser).
const NO_CHAT: ClientError = ClientError::InvalidArgument("the message has no chat");

/// The account is a bot (pyrofork `storage.is_bot()`; unknown is a user).
fn is_bot(client: &Client) -> bool {
    matches!(client.with_storage(|s| s.is_bot()), Ok(Ok(Some(true))))
}

/// A message whose media kind has no content (not made by pyrorust's
/// parser).
const NO_CONTENT: ClientError = ClientError::InvalidArgument("the message has no media content");
