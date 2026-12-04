//! Contacts, locations, venues and dice (port of pyrofork `send_contact`,
//! `send_location`, `send_venue` and `send_dice`).

use pyrorust_tl::{enums, types};

use crate::methods::media::SendMediaOptions;
use crate::types::Message;
use crate::{Client, ClientError, PeerRef};

/// The emoji of [`Client::send_dice`] by default (pyrofork's).
pub const DEFAULT_DICE_EMOJI: &str = "\u{1F3B2}";

/// The largest accuracy radius Telegram keeps, in meters.
const MAX_ACCURACY_RADIUS: f64 = 1500.0;

/// What a contact is besides its phone number and first name (pyrofork
/// `send_contact`'s own parameters).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ContactAttributes {
    /// Last name.
    pub last_name: Option<String>,
    /// vCard data.
    pub vcard: Option<String>,
}

/// What a location is besides its coordinates (pyrofork `send_location`'s
/// own parameters).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LocationAttributes {
    /// The radius of uncertainty, in meters (0–1500).
    pub horizontal_accuracy: Option<f64>,
}

/// A venue besides its coordinates (pyrofork `send_venue`'s own parameters).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VenueAttributes {
    /// Name.
    pub title: String,
    /// Address.
    pub address: String,
    /// Foursquare identifier.
    pub foursquare_id: Option<String>,
    /// Foursquare type ("arts_entertainment/aquarium", ...).
    pub foursquare_type: Option<String>,
}

/// pyrofork `utils.get_accuracy_radius`: whole meters, at most 1500; none for
/// a radius that isn't positive.
pub fn accuracy_radius(horizontal_accuracy: Option<f64>) -> Option<i32> {
    let a = horizontal_accuracy?;
    if a.is_nan() || a <= 0.0 {
        return None;
    }
    // In 1..=1500 after ceil and min, so the conversion is exact.
    Some(a.ceil().min(MAX_ACCURACY_RADIUS) as i32)
}

/// The options pyrofork passes for a media without caption: the caption,
/// its entities, spoilers, timers and upload settings are not sent.
fn without_content(options: SendMediaOptions) -> SendMediaOptions {
    SendMediaOptions {
        caption: None,
        caption_entities: None,
        invert_media: false,
        has_spoiler: false,
        ttl_seconds: None,
        view_once: false,
        start_timestamp: None,
        cover: None,
        file_name: None,
        mime_type: None,
        thumb: None,
        progress: None,
        live_video: None,
        ..options
    }
}

impl Client {
    /// Sends a phone contact (pyrofork `send_contact`).
    pub async fn send_contact(
        &self,
        chat: impl Into<PeerRef>,
        phone_number: &str,
        first_name: &str,
        attributes: ContactAttributes,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let media = types::InputMediaContact {
            phone_number: phone_number.to_string(),
            first_name: first_name.to_string(),
            last_name: attributes.last_name.unwrap_or_default(),
            vcard: attributes.vcard.unwrap_or_default(),
        };
        self.send_plain_media(chat, media.into(), options).await
    }

    /// Sends a point on the map (pyrofork `send_location`).
    pub async fn send_location(
        &self,
        chat: impl Into<PeerRef>,
        latitude: f64,
        longitude: f64,
        attributes: LocationAttributes,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let media = types::InputMediaGeoPoint {
            geo_point: types::InputGeoPoint {
                lat: latitude,
                long: longitude,
                accuracy_radius: accuracy_radius(attributes.horizontal_accuracy),
            }
            .into(),
        };
        self.send_plain_media(chat, media.into(), options).await
    }

    /// Sends a venue (pyrofork `send_venue`).
    pub async fn send_venue(
        &self,
        chat: impl Into<PeerRef>,
        latitude: f64,
        longitude: f64,
        venue: VenueAttributes,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let media = types::InputMediaVenue {
            geo_point: types::InputGeoPoint {
                lat: latitude,
                long: longitude,
                accuracy_radius: None,
            }
            .into(),
            title: venue.title,
            address: venue.address,
            provider: String::new(),
            venue_id: venue.foursquare_id.unwrap_or_default(),
            venue_type: venue.foursquare_type.unwrap_or_default(),
        };
        self.send_plain_media(chat, media.into(), options).await
    }

    /// Sends an animated emoji with a random value (pyrofork `send_dice`;
    /// [`DEFAULT_DICE_EMOJI`] by default there).
    pub async fn send_dice(
        &self,
        chat: impl Into<PeerRef>,
        emoji: &str,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let media = types::InputMediaDice {
            emoticon: emoji.to_string(),
        };
        self.send_plain_media(chat, media.into(), options).await
    }

    async fn send_plain_media(
        &self,
        chat: impl Into<PeerRef>,
        media: enums::InputMedia,
        options: SendMediaOptions,
    ) -> Result<Message, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        self.send_media_request(peer, media, None, &without_content(options))
            .await
    }
}
