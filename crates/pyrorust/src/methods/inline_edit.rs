//! Edits of messages sent via the bot in inline mode (port of pyrofork
//! `edit_inline_text`, `edit_inline_caption`, `edit_inline_reply_markup`,
//! `edit_inline_media`, and of `edit_message_live_location` and
//! `stop_message_live_location` with an inline message id). They run on the
//! data center of the inline message.

use std::time::Duration;

use pyrorust_errors::RpcErrorKind;
use pyrorust_session::InvocationError;
use pyrorust_tl::{enums, functions, RemoteCall};

use crate::methods::input_media::Target;
use crate::methods::message_edits::{
    live_location_media, stopped_live_location, EditLiveLocationOptions,
};
use crate::types::{unpack_inline_message_id, InlineKeyboardMarkup, InputMedia, ReplyMarkup};
use crate::{Client, ClientError, SendOptions};

/// pyrofork `edit_inline_media`'s tries: a media just uploaded can be
/// MEDIA_EMPTY on the inline message's data center for a moment.
const MEDIA_TRIES: usize = 3;
const MEDIA_EMPTY_WAIT: Duration = Duration::from_secs(1);

/// The id of an inline message, or `InvalidArgument`.
pub(crate) fn unpack(
    inline_message_id: &str,
) -> Result<enums::InputBotInlineMessageID, ClientError> {
    unpack_inline_message_id(inline_message_id)
        .ok_or(ClientError::InvalidArgument("invalid inline message id"))
}

pub(crate) fn dc_id(id: &enums::InputBotInlineMessageID) -> i32 {
    match id {
        enums::InputBotInlineMessageID::InputBotInlineMessageID(i) => i.dc_id,
        enums::InputBotInlineMessageID::InputBotInlineMessageID64(i) => i.dc_id,
    }
}

impl Client {
    /// Runs `request` on `dc_id` (pyrofork `get_session(client, dc_id)`):
    /// with the client's session on its own data center.
    pub(crate) async fn invoke_on_dc<R: RemoteCall>(
        &self,
        dc_id: i32,
        request: &R,
    ) -> Result<R::Return, ClientError> {
        match self.dc_session(dc_id).await? {
            None => self.invoke(request).await,
            Some(session) => Ok(session.invoke(request).await?),
        }
    }

    /// Edits the text of an inline message (pyrofork `edit_inline_text`):
    /// `parse_mode` / `entities`, `disable_web_page_preview`, `invert_media`
    /// and an inline `reply_markup` of `options` are used.
    pub async fn edit_inline_text(
        &self,
        inline_message_id: &str,
        text: &str,
        options: SendOptions,
    ) -> Result<bool, ClientError> {
        let id = unpack(inline_message_id)?;
        let (message, entities) = self.parse_text(text, &options)?;
        let request = functions::messages::EditInlineBotMessage {
            no_webpage: options.disable_web_page_preview,
            invert_media: options.invert_media,
            id: id.clone(),
            message: Some(message),
            media: None,
            reply_markup: self
                .reply_markup_to_raw(options.reply_markup.as_ref())
                .await?,
            entities,
            rich_message: None,
        };
        self.invoke_on_dc(dc_id(&id), &request).await
    }

    /// Edits the caption of an inline message (pyrofork
    /// `edit_inline_caption`: [`Client::edit_inline_text`]).
    pub async fn edit_inline_caption(
        &self,
        inline_message_id: &str,
        caption: &str,
        options: SendOptions,
    ) -> Result<bool, ClientError> {
        self.edit_inline_text(inline_message_id, caption, options)
            .await
    }

    /// Replaces (or with `None` removes) the inline keyboard of an inline
    /// message (pyrofork `edit_inline_reply_markup`).
    pub async fn edit_inline_reply_markup(
        &self,
        inline_message_id: &str,
        reply_markup: Option<InlineKeyboardMarkup>,
    ) -> Result<bool, ClientError> {
        let id = unpack(inline_message_id)?;
        let markup = reply_markup.map(ReplyMarkup::InlineKeyboard);
        let request = functions::messages::EditInlineBotMessage {
            no_webpage: false,
            invert_media: false,
            id: id.clone(),
            message: None,
            media: None,
            reply_markup: self.reply_markup_to_raw(markup.as_ref()).await?,
            entities: None,
            rich_message: None,
        };
        self.invoke_on_dc(dc_id(&id), &request).await
    }

    /// Replaces an inline message with a rich message (pyrofork
    /// `edit_inline_rich_message`); its media are uploaded for the account
    /// itself.
    pub async fn edit_inline_rich_message(
        &self,
        inline_message_id: &str,
        rich_message: &crate::types::InputRichMessage,
        reply_markup: Option<InlineKeyboardMarkup>,
    ) -> Result<bool, ClientError> {
        let id = unpack(inline_message_id)?;
        let markup = reply_markup.map(ReplyMarkup::InlineKeyboard);
        let reply_markup = self.reply_markup_to_raw(markup.as_ref()).await?;
        let rich = rich_message.write(self, None, None).await?;
        let request = functions::messages::EditInlineBotMessage {
            no_webpage: false,
            invert_media: false,
            id: id.clone(),
            message: None,
            media: None,
            reply_markup,
            entities: None,
            rich_message: Some(rich),
        };
        self.invoke_on_dc(dc_id(&id), &request).await
    }

    /// Replaces the media of an inline message (pyrofork `edit_inline_media`).
    /// Uploads go through messages.uploadMedia for the account itself; a
    /// caption of `None` keeps the current one. MEDIA_EMPTY is tried again
    /// after a second, up to 3 times.
    pub async fn edit_inline_media(
        &self,
        inline_message_id: &str,
        media: impl Into<InputMedia>,
        reply_markup: Option<InlineKeyboardMarkup>,
    ) -> Result<bool, ClientError> {
        let media = media.into();
        let id = unpack(inline_message_id)?;
        let (caption, parse_mode, entities) = media.caption();
        let (message, entities) = match caption {
            Some(c) => {
                let (m, e) = self.parse_caption(c, parse_mode, entities)?;
                (Some(m), e)
            }
            None => (None, None),
        };
        let raw = self
            .raw_input_media(
                &enums::InputPeer::InputPeerSelf,
                &media,
                Target::Inline,
                None,
                None,
                None,
            )
            .await?;
        let markup = reply_markup.map(ReplyMarkup::InlineKeyboard);
        let request = functions::messages::EditInlineBotMessage {
            no_webpage: false,
            invert_media: false,
            id: id.clone(),
            message,
            media: Some(raw),
            reply_markup: self.reply_markup_to_raw(markup.as_ref()).await?,
            entities,
            rich_message: None,
        };
        let mut tries = 0;
        loop {
            tries += 1;
            match self.invoke_on_dc(dc_id(&id), &request).await {
                Err(ClientError::Invocation(InvocationError::Rpc(e)))
                    if e.is(RpcErrorKind::MediaEmpty) && tries < MEDIA_TRIES =>
                {
                    tokio::time::sleep(MEDIA_EMPTY_WAIT).await;
                }
                other => return other,
            }
        }
    }

    /// pyrofork `edit_raw_media` for an inline message: on its data center.
    async fn edit_inline_raw_media(
        &self,
        inline_message_id: &str,
        media: enums::InputMedia,
        reply_markup: Option<InlineKeyboardMarkup>,
    ) -> Result<bool, ClientError> {
        let id = unpack(inline_message_id)?;
        let markup = reply_markup.map(ReplyMarkup::InlineKeyboard);
        let request = functions::messages::EditInlineBotMessage {
            no_webpage: false,
            invert_media: false,
            id: id.clone(),
            message: None,
            media: Some(media),
            reply_markup: self.reply_markup_to_raw(markup.as_ref()).await?,
            entities: None,
            rich_message: None,
        };
        self.invoke_on_dc(dc_id(&id), &request).await
    }

    /// Moves the live location of an inline message (pyrofork
    /// `edit_message_live_location` with `inline_message_id`; a business
    /// connection is `InvalidArgument`, as pyrofork's ValueError).
    pub async fn edit_inline_live_location(
        &self,
        inline_message_id: &str,
        latitude: f64,
        longitude: f64,
        options: EditLiveLocationOptions,
    ) -> Result<bool, ClientError> {
        if options.business_connection_id.is_some() {
            return Err(ClientError::InvalidArgument(
                "Inline messages can't be edited on behalf of a business connection",
            ));
        }
        let media = live_location_media(latitude, longitude, &options);
        self.edit_inline_raw_media(inline_message_id, media, options.reply_markup)
            .await
    }

    /// Stops the live location of an inline message (pyrofork
    /// `stop_message_live_location` with `inline_message_id`).
    pub async fn stop_inline_live_location(
        &self,
        inline_message_id: &str,
        reply_markup: Option<InlineKeyboardMarkup>,
    ) -> Result<bool, ClientError> {
        self.edit_inline_raw_media(inline_message_id, stopped_live_location(), reply_markup)
            .await
    }
}
