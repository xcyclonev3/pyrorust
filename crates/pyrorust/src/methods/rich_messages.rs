//! Sending, editing and reading rich messages (pyrofork
//! `methods/messages/send_rich_message.py`, `edit_message_rich_message.py`
//! and `get_full_rich_message.py`; `edit_inline_rich_message` is with the
//! other inline edits).

use pyrorust_tl::{enums, functions, types};

use super::messages::{MessageIds, RawMessages};
use crate::client::random_id;
use crate::parser::ParseMode;
use crate::reply::ReplyParams;
use crate::types::{
    Chat, ChatType, InlineKeyboardMarkup, InputRichMessage, Message, MessageEntity, ReplyMarkup,
    RichMessage, RichMessageCopy,
};
use crate::utils::input_peer_id;
use crate::{Client, ClientError, PeerRef};

/// What [`Client::send_rich_message`] takes besides the message (the
/// arguments of pyrofork's `send_rich_message`).
#[derive(Debug, Clone, Default)]
pub struct SendRichMessageOptions {
    /// Send silently.
    pub disable_notification: bool,
    /// The forum topic to send to.
    pub message_thread_id: Option<i32>,
    /// The business connection to send through.
    pub business_connection_id: Option<String>,
    /// The message to reply to.
    pub reply_to_message_id: Option<i32>,
    /// The story to reply to.
    pub reply_to_story_id: Option<i32>,
    /// The chat of the message replied to, when it is another chat.
    pub reply_to_chat_id: Option<PeerRef>,
    /// The monoforum topic to reply in.
    pub reply_to_monoforum_id: Option<PeerRef>,
    /// The part of the replied message to quote.
    pub quote_text: Option<String>,
    /// The entities of the quote, instead of parsing it.
    pub quote_entities: Option<Vec<MessageEntity>>,
    /// How the quote is parsed (the client's default if `None`).
    pub parse_mode: Option<ParseMode>,
    /// When to send it (unix time).
    pub schedule_date: Option<i32>,
    /// Protect it from forwarding and saving.
    pub protect_content: bool,
    /// Pay to send it past the broadcast limits.
    pub allow_paid_broadcast: bool,
    /// The effect shown when it is sent.
    pub message_effect_id: Option<i64>,
    /// Clear the draft of the chat.
    pub clear_draft: bool,
    /// The keyboard.
    pub reply_markup: Option<ReplyMarkup>,
}

/// What [`Client::send_rich`] writes: a rich message to send, or a received
/// one copied (pyrofork's `InputRichMessage` or `RichMessageCopy`).
pub(crate) enum RichSource<'a> {
    Input(&'a InputRichMessage),
    Copy(RichMessageCopy<'a>),
}

impl Client {
    /// Sends a rich message (pyrofork `send_rich_message`).
    pub async fn send_rich_message(
        &self,
        chat: impl Into<PeerRef>,
        rich_message: &InputRichMessage,
        options: SendRichMessageOptions,
    ) -> Result<Message, ClientError> {
        self.send_rich(chat.into(), RichSource::Input(rich_message), options)
            .await
    }

    /// pyrofork `send_rich_message` with a rich message to send or a copy.
    pub(crate) async fn send_rich(
        &self,
        chat: PeerRef,
        rich_message: RichSource<'_>,
        options: SendRichMessageOptions,
    ) -> Result<Message, ClientError> {
        let peer = self.resolve_peer(chat.clone()).await?;
        let reply_to = self
            .reply_to(
                &peer,
                ReplyParams {
                    reply_to_message_id: options.reply_to_message_id,
                    message_thread_id: options.message_thread_id,
                    reply_to_story_id: options.reply_to_story_id,
                    reply_to_chat_id: options.reply_to_chat_id.as_ref(),
                    reply_to_monoforum_id: options.reply_to_monoforum_id.as_ref(),
                    quote_text: options.quote_text.as_deref(),
                    quote_entities: options.quote_entities.as_deref(),
                    parse_mode: options.parse_mode,
                    ..ReplyParams::default()
                },
            )
            .await?;
        let random_id = random_id();
        let reply_markup = self
            .reply_markup_to_raw(options.reply_markup.as_ref())
            .await?;
        let rich = match rich_message {
            RichSource::Input(r) => {
                r.write(
                    self,
                    Some(chat.clone()),
                    options.business_connection_id.clone(),
                )
                .await?
            }
            RichSource::Copy(c) => c.write(self).await?,
        };
        let request = functions::messages::SendMessage {
            no_webpage: false,
            silent: options.disable_notification,
            background: false,
            clear_draft: options.clear_draft,
            noforwards: options.protect_content,
            update_stickersets_order: false,
            invert_media: false,
            allow_paid_floodskip: options.allow_paid_broadcast,
            peer: peer.clone(),
            reply_to,
            message: String::new(),
            random_id,
            reply_markup,
            entities: None,
            schedule_date: options.schedule_date,
            schedule_repeat_period: None,
            send_as: None,
            quick_reply_shortcut: None,
            effect: options.message_effect_id,
            allow_paid_stars: None,
            suggested_post: None,
            rich_message: Some(rich),
        };
        let business = options.business_connection_id.as_deref();
        let result = self.invoke_through(business, &request, None).await?;
        if let enums::Updates::UpdateShortSentMessage(u) = &result {
            // Only the id comes back: the message is read for its rich
            // message, unless it can't be.
            let peer_id = match &peer {
                enums::InputPeer::InputPeerSelf => self.me().map(|m| m.id),
                other => input_peer_id(other),
            };
            if business.is_none() && options.schedule_date.is_none() {
                if let Some(id) = peer_id {
                    if let Some(message) = self
                        .read_related_message(id, MessageIds::Ids(vec![u.id]), 1)
                        .await
                        .filter(|m| !m.empty)
                    {
                        return Ok(message);
                    }
                }
            }
            return Ok(Message {
                id: u.id,
                chat: peer_id
                    .map(|id| {
                        let kind = if id < 0 {
                            ChatType::Group
                        } else {
                            ChatType::Private
                        };
                        Chat::new(id, kind)
                    })
                    .map(Box::new),
                date: u.date,
                outgoing: u.out,
                reply_markup: options.reply_markup,
                ..Message::default()
            });
        }
        let mut message = self
            .message_from_updates(&result, false)
            .await?
            .ok_or(ClientError::UnexpectedAnswer("no message in the answer"))?;
        message.business_connection_id = message
            .business_connection_id
            .or(options.business_connection_id);
        Ok(message)
    }

    /// Replaces a message with a rich message (pyrofork
    /// `edit_message_rich_message`).
    pub async fn edit_message_rich_message(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        rich_message: &InputRichMessage,
        reply_markup: Option<InlineKeyboardMarkup>,
        business_connection_id: Option<String>,
    ) -> Result<Message, ClientError> {
        let chat = chat.into();
        let peer = self.resolve_peer(chat.clone()).await?;
        let markup = reply_markup.map(ReplyMarkup::InlineKeyboard);
        let reply_markup = self.reply_markup_to_raw(markup.as_ref()).await?;
        let rich = rich_message
            .write(self, Some(chat), business_connection_id.clone())
            .await?;
        let request = functions::messages::EditMessage {
            no_webpage: false,
            invert_media: false,
            peer,
            id: message_id,
            message: None,
            media: None,
            reply_markup,
            entities: None,
            schedule_date: None,
            schedule_repeat_period: None,
            quick_reply_shortcut_id: None,
            rich_message: Some(rich),
        };
        let result = self
            .invoke_through(business_connection_id.as_deref(), &request, None)
            .await?;
        self.message_from_updates(&result, true)
            .await?
            .ok_or(ClientError::UnexpectedAnswer(
                "no edited message in the answer",
            ))
    }

    /// The whole rich message of a message whose rich message isn't full
    /// (pyrofork `get_full_rich_message`); `None` without one.
    pub async fn get_full_rich_message(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
    ) -> Result<Option<RichMessage>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let answer = self
            .invoke(&functions::messages::GetRichMessage {
                peer,
                id: message_id,
            })
            .await?;
        Ok(RawMessages::from(answer)
            .messages
            .iter()
            .find_map(|m| match m {
                enums::Message::Message(m) => m.rich_message.as_ref(),
                _ => None,
            })
            .map(RichMessage::from_raw))
    }
}

/// What [`Client::send_rich_message_draft`] takes besides the draft
/// (pyrofork's optional arguments).
#[derive(Debug, Clone, Default)]
pub struct SendRichMessageDraftOptions {
    /// The forum topic in which the message will be sent.
    pub message_thread_id: Option<i32>,
    /// Show the user a button to stop further drafts.
    pub can_stop: bool,
    /// Keep the current draft when the user stops further generation.
    pub keep_on_stop: bool,
}

/// pyrofork `get_translation_tone`: none for the neutral tone.
fn translation_tone(tone: Option<&str>) -> Result<Option<String>, ClientError> {
    match tone {
        None | Some("" | "neutral") => Ok(None),
        Some(t @ ("formal" | "casual")) => Ok(Some(t.to_owned())),
        Some(_) => Err(ClientError::InvalidArgument(
            "Invalid tone: must be formal, neutral or casual",
        )),
    }
}

impl Client {
    /// Sends a draft of a rich message being generated, shown to the user as
    /// a pending message (pyrofork `send_rich_message_draft`). Drafts with
    /// the same `draft_id` update the pending message.
    pub async fn send_rich_message_draft(
        &self,
        chat: impl Into<PeerRef>,
        draft_id: i64,
        rich_message: &InputRichMessage,
        options: SendRichMessageDraftOptions,
    ) -> Result<bool, ClientError> {
        let chat = chat.into();
        let peer = self.resolve_peer(chat.clone()).await?;
        let rich_message = rich_message.write(self, Some(chat), None).await?;
        self.invoke(&functions::messages::SetTyping {
            peer,
            top_msg_id: options.message_thread_id,
            action: types::InputSendMessageRichMessageDraftAction {
                can_stop: options.can_stop,
                keep_on_stop: options.keep_on_stop,
                random_id: draft_id,
                rich_message,
            }
            .into(),
        })
        .await
    }

    /// Translates a rich message (pyrofork `translate_rich_message`); the
    /// tone is "formal", "neutral" (the default) or "casual". `None` if
    /// Telegram gives no translation.
    pub async fn translate_rich_message(
        &self,
        rich_message: &InputRichMessage,
        to_language_code: &str,
        tone: Option<&str>,
    ) -> Result<Option<RichMessage>, ClientError> {
        let text = rich_message.write(self, None, None).await?;
        self.translate_rich_messages(functions::messages::TranslateRichMessage {
            peer: None,
            id: None,
            text: Some(vec![text]),
            to_lang: to_language_code.to_owned(),
            tone: translation_tone(tone)?,
        })
        .await
    }

    /// Translates the rich message of a message (pyrofork
    /// `translate_message_rich_message`).
    pub async fn translate_message_rich_message(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        to_language_code: &str,
        tone: Option<&str>,
    ) -> Result<Option<RichMessage>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        self.translate_rich_messages(functions::messages::TranslateRichMessage {
            peer: Some(peer),
            id: Some(vec![message_id]),
            text: None,
            to_lang: to_language_code.to_owned(),
            tone: translation_tone(tone)?,
        })
        .await
    }

    /// pyrofork `translate_rich_messages`: an empty rich message for an
    /// empty text.
    async fn translate_rich_messages(
        &self,
        request: functions::messages::TranslateRichMessage,
    ) -> Result<Option<RichMessage>, ClientError> {
        match self.invoke(&request).await {
            Ok(enums::messages::TranslatedRichMessage::TranslatedRichMessage(r)) => {
                Ok(r.result.first().map(RichMessage::from_raw))
            }
            Err(e) if e.rpc().is_some_and(|r| r.id == "INPUT_TEXT_EMPTY") => {
                Ok(Some(RichMessage::empty()))
            }
            Err(e) => Err(e),
        }
    }

    /// Writes a rich message from a prompt with AI (pyrofork
    /// `create_rich_message_with_ai`), in `language_code` if given.
    pub async fn create_rich_message_with_ai(
        &self,
        prompt: &str,
        language_code: Option<&str>,
        add_emojis: bool,
    ) -> Result<RichMessage, ClientError> {
        self.compose_rich_message(functions::messages::ComposeRichMessageWithAI {
            proofread: false,
            emojify: add_emojis,
            text: None,
            translate_to_lang: language_code.filter(|l| !l.is_empty()).map(str::to_owned),
            tone: Some(
                types::InputAiComposeToneSingleUse {
                    custom_prompt: prompt.to_owned(),
                }
                .into(),
            ),
        })
        .await
    }

    /// Fixes the spelling and grammar of a rich message with AI (pyrofork
    /// `fix_rich_message_with_ai`).
    pub async fn fix_rich_message_with_ai(
        &self,
        rich_message: &InputRichMessage,
    ) -> Result<RichMessage, ClientError> {
        let text = rich_message.write(self, None, None).await?;
        self.compose_rich_message(functions::messages::ComposeRichMessageWithAI {
            proofread: true,
            emojify: false,
            text: Some(text),
            translate_to_lang: None,
            tone: None,
        })
        .await
    }

    /// pyrofork `compose_rich_message`.
    async fn compose_rich_message(
        &self,
        request: functions::messages::ComposeRichMessageWithAI,
    ) -> Result<RichMessage, ClientError> {
        let enums::messages::ComposedRichMessageWithAI::ComposedRichMessageWithAI(r) =
            self.invoke(&request).await?;
        Ok(RichMessage::from_raw(&r.result))
    }
}
