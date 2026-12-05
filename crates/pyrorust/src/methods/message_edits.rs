//! Edits of a message's keyboard and live location (pyrofork
//! `methods/messages/edit_message_reply_markup.py`,
//! `edit_message_live_location.py`, `stop_message_live_location.py` and
//! `raw_media_edit.py`). The inline messages' ones are in `inline_edit`.

use pyrorust_tl::{enums, functions, types};

use crate::methods::media_misc::accuracy_radius;
use crate::types::{InlineKeyboardMarkup, Message, ReplyMarkup};
use crate::{Client, ClientError, PeerRef};

/// Options of [`Client::edit_message_live_location`] and
/// [`Client::edit_inline_live_location`], as pyrofork's keyword arguments.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EditLiveLocationOptions {
    /// A new period of the live location in seconds (0 or none: unchanged).
    pub live_period: Option<i32>,
    /// The radius of uncertainty of the location in meters (rounded up to
    /// whole meters, at most 1500; none unless positive).
    pub horizontal_accuracy: Option<f64>,
    /// The direction the user moves in, 1-360 degrees (0 or none: none).
    pub heading: Option<i32>,
    /// The distance for proximity alerts, in meters.
    pub proximity_alert_radius: Option<i32>,
    /// The new inline keyboard.
    pub reply_markup: Option<InlineKeyboardMarkup>,
    /// Edits on behalf of a business connection (not inline messages).
    pub business_connection_id: Option<String>,
}

/// pyrofork `edit_message_live_location`'s media.
pub(crate) fn live_location_media(
    latitude: f64,
    longitude: f64,
    options: &EditLiveLocationOptions,
) -> enums::InputMedia {
    types::InputMediaGeoLive {
        stopped: false,
        geo_point: types::InputGeoPoint {
            lat: latitude,
            long: longitude,
            accuracy_radius: accuracy_radius(options.horizontal_accuracy),
        }
        .into(),
        heading: options.heading.filter(|h| *h != 0),
        period: options.live_period.filter(|p| *p != 0),
        proximity_notification_radius: options.proximity_alert_radius,
    }
    .into()
}

/// pyrofork `stop_message_live_location`'s media: stopped, with no
/// location, as TDLib and the official apps.
pub(crate) fn stopped_live_location() -> enums::InputMedia {
    types::InputMediaGeoLive {
        stopped: true,
        geo_point: enums::InputGeoPoint::InputGeoPointEmpty,
        heading: None,
        period: None,
        proximity_notification_radius: None,
    }
    .into()
}

impl Client {
    /// Replaces the inline keyboard of a message, `None` removing it
    /// (pyrofork `edit_message_reply_markup`): the edited message, `None`
    /// when the answer has none.
    pub async fn edit_message_reply_markup(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        reply_markup: Option<InlineKeyboardMarkup>,
        business_connection_id: Option<&str>,
    ) -> Result<Option<Message>, ClientError> {
        let markup = reply_markup.map(ReplyMarkup::InlineKeyboard);
        let request = functions::messages::EditMessage {
            no_webpage: false,
            invert_media: false,
            peer: self.resolve_peer(chat).await?,
            id: message_id,
            message: None,
            media: None,
            reply_markup: self.reply_markup_to_raw(markup.as_ref()).await?,
            entities: None,
            schedule_date: None,
            schedule_repeat_period: None,
            quick_reply_shortcut_id: None,
            rich_message: None,
        };
        let result = self
            .invoke_through(business_connection_id, &request, None)
            .await?;
        self.message_from_updates(&result, true).await
    }

    /// pyrofork `edit_raw_media` for a message of a chat: the edited
    /// message, `None` when the answer has none.
    pub(crate) async fn edit_raw_media(
        &self,
        chat: PeerRef,
        message_id: i32,
        media: enums::InputMedia,
        reply_markup: Option<InlineKeyboardMarkup>,
        business_connection_id: Option<&str>,
    ) -> Result<Option<Message>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let markup = reply_markup.map(ReplyMarkup::InlineKeyboard);
        let request = functions::messages::EditMessage {
            no_webpage: false,
            invert_media: false,
            peer,
            id: message_id,
            message: None,
            media: Some(media),
            reply_markup: self.reply_markup_to_raw(markup.as_ref()).await?,
            entities: None,
            schedule_date: None,
            schedule_repeat_period: None,
            quick_reply_shortcut_id: None,
            rich_message: None,
        };
        let result = self
            .invoke_through(business_connection_id, &request, None)
            .await?;
        self.message_from_updates(&result, true).await
    }

    /// Moves the live location of a message (pyrofork
    /// `edit_message_live_location` with a chat and message): the edited
    /// message, `None` when the answer has none.
    pub async fn edit_message_live_location(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        latitude: f64,
        longitude: f64,
        options: EditLiveLocationOptions,
    ) -> Result<Option<Message>, ClientError> {
        let media = live_location_media(latitude, longitude, &options);
        self.edit_raw_media(
            chat.into(),
            message_id,
            media,
            options.reply_markup,
            options.business_connection_id.as_deref(),
        )
        .await
    }

    /// Stops the live location of a message (pyrofork
    /// `stop_message_live_location` with a chat and message): the edited
    /// message, `None` when the answer has none.
    pub async fn stop_message_live_location(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        reply_markup: Option<InlineKeyboardMarkup>,
        business_connection_id: Option<&str>,
    ) -> Result<Option<Message>, ClientError> {
        self.edit_raw_media(
            chat.into(),
            message_id,
            stopped_live_location(),
            reply_markup,
            business_connection_id,
        )
        .await
    }
}
