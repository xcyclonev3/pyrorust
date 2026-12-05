//! Link previews sent as media (pyrofork
//! `methods/messages/send_web_page.py`).

use pyrorust_tl::{enums, functions, types};

use crate::client::{minimal_chat, random_id};
use crate::parser::ParseMode;
use crate::types::{Message, MessageEntity, ReplyMarkup};
use crate::utils::{get_first_url, input_peer_id};
use crate::{Client, ClientError, PeerRef, SendOptions};

/// Options of [`Client::send_web_page`] (pyrofork's keyword arguments).
#[derive(Debug, Clone, Default)]
pub struct SendWebPageOptions {
    /// Parse mode of the text (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the text instead of parsing.
    pub entities: Option<Vec<MessageEntity>>,
    /// A large preview (`Some(true)`), a small one (`Some(false)`) or
    /// Telegram's choice (`None`).
    pub large_media: Option<bool>,
    /// Show the preview above the text.
    pub invert_media: bool,
    /// Send silently.
    pub disable_notification: bool,
    /// Send in this forum topic / thread.
    pub message_thread_id: Option<i32>,
    /// Send on behalf of the business account of this connection (bots).
    pub business_connection_id: Option<String>,
    /// Reply to this message.
    pub reply_to_message_id: Option<i32>,
    /// Reply to this story of the chat.
    pub reply_to_story_id: Option<i32>,
    /// The chat of the replied message, when it is another chat.
    pub reply_to_chat_id: Option<PeerRef>,
    /// The monoforum topic to reply in.
    pub reply_to_monoforum_id: Option<PeerRef>,
    /// Quote this part of the replied message.
    pub quote_text: Option<String>,
    /// Entities of the quote instead of parsing.
    pub quote_entities: Option<Vec<MessageEntity>>,
    /// Schedule for this unix time.
    pub schedule_date: Option<i32>,
    /// Protect from forwarding and saving.
    pub protect_content: bool,
    /// Pay for sending above the free broadcast limit (bots).
    pub allow_paid_broadcast: bool,
    /// A message effect (private chats).
    pub message_effect_id: Option<i64>,
    /// A keyboard.
    pub reply_markup: Option<ReplyMarkup>,
    /// Parse mode of the quote (`parse_mode` when `None`).
    pub quote_parse_mode: Option<ParseMode>,
}

impl SendWebPageOptions {
    /// The text and reply fields, as send_message's.
    fn send_options(&self) -> SendOptions {
        SendOptions {
            parse_mode: self.parse_mode,
            entities: self.entities.clone(),
            message_thread_id: self.message_thread_id,
            reply_to_message_id: self.reply_to_message_id,
            reply_to_story_id: self.reply_to_story_id,
            reply_to_chat_id: self.reply_to_chat_id.clone(),
            reply_to_monoforum_id: self.reply_to_monoforum_id.clone(),
            quote_text: self.quote_text.clone(),
            quote_entities: self.quote_entities.clone(),
            quote_parse_mode: self.quote_parse_mode,
            ..SendOptions::default()
        }
    }
}

impl Client {
    /// Sends the preview of a link, with a text or alone (pyrofork
    /// `send_web_page`). Without `url`, the address is the text's first
    /// text link, else its first http(s) address; with none, it is
    /// `InvalidArgument`. A text is sent without the preview when Telegram
    /// can't make one. The message is read as pyrofork's, `None` when the
    /// answer has none.
    pub async fn send_web_page(
        &self,
        chat: impl Into<PeerRef>,
        url: Option<&str>,
        text: &str,
        o: SendWebPageOptions,
    ) -> Result<Option<Message>, ClientError> {
        let options = o.send_options();
        let (message, entities) = self.parse_text(text, &options)?;
        let url = match url.filter(|u| !u.is_empty()) {
            Some(url) => Some(url.to_owned()),
            None => entities
                .iter()
                .flatten()
                .find_map(|e| match e {
                    enums::MessageEntity::MessageEntityTextUrl(e) => Some(e.url.clone()),
                    _ => None,
                })
                .filter(|u| !u.is_empty())
                .or_else(|| get_first_url(&message)),
        }
        .ok_or(ClientError::InvalidArgument("URL not specified"))?;
        let peer = self.resolve_peer(chat).await?;
        let reply_to = self.reply_to(&peer, (&options).into()).await?;
        let request = functions::messages::SendMedia {
            silent: o.disable_notification,
            background: false,
            clear_draft: false,
            noforwards: o.protect_content,
            update_stickersets_order: false,
            invert_media: o.invert_media,
            allow_paid_floodskip: o.allow_paid_broadcast,
            peer: peer.clone(),
            reply_to,
            media: types::InputMediaWebPage {
                force_large_media: o.large_media == Some(true),
                force_small_media: o.large_media == Some(false),
                optional: !message.is_empty(),
                url,
            }
            .into(),
            message: message.clone(),
            random_id: random_id(),
            reply_markup: self.reply_markup_to_raw(o.reply_markup.as_ref()).await?,
            entities: entities.clone(),
            schedule_date: o.schedule_date,
            schedule_repeat_period: None,
            send_as: None,
            quick_reply_shortcut: None,
            effect: o.message_effect_id,
            allow_paid_stars: None,
            suggested_post: None,
        };
        let business = o.business_connection_id.as_deref();
        let updates = self.invoke_through(business, &request, None).await?;
        if let enums::Updates::UpdateShortSentMessage(u) = &updates {
            // Only the id and date come back: the rest is what was sent.
            let chat_id = match &peer {
                enums::InputPeer::InputPeerSelf => self.me().map(|m| m.id),
                other => input_peer_id(other),
            };
            return Ok(Some(Message {
                id: u.id,
                chat: chat_id.map(minimal_chat).map(Box::new),
                date: u.date,
                text: Some(message).filter(|t| !t.is_empty()),
                entities: entities
                    .iter()
                    .flatten()
                    .map(MessageEntity::from_raw)
                    .collect(),
                outgoing: u.out,
                reply_markup: o.reply_markup,
                ..Message::default()
            }));
        }
        let mut message = self.message_from_updates(&updates, false).await?;
        if let Some(m) = &mut message {
            m.business_connection_id = m.business_connection_id.take().or(o.business_connection_id);
        }
        Ok(message)
    }
}
