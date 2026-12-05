//! Paid media and the payment service messages (pyrofork
//! `types/payments/paid_media.py`, `extended_media_preview.py`,
//! `successful_payment.py`, `payment_info.py`, `shipping_address.py`,
//! `payment_refunded.py`, `paid_message_price_changed.py`).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{Animation, ExtendedMedia, Photo, User, Video};
use crate::utils::raw_peer_id;

/// A paid media not bought yet: what is shown of it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ExtendedMediaPreview {
    /// The media's width.
    pub width: Option<i32>,
    /// The media's height.
    pub height: Option<i32>,
    /// The bytes of its stripped (blurred) thumbnail (pyrofork
    /// `StrippedThumbnail.data`).
    pub thumb: Option<Vec<u8>>,
    /// The video's duration, for videos.
    pub video_duration: Option<i32>,
}

impl ExtendedMediaPreview {
    /// pyrofork `ExtendedMediaPreview._parse`; a thumbnail that is not a
    /// stripped one is `None` (pyrofork reads its `bytes` and fails).
    pub fn from_raw(m: &types::MessageExtendedMediaPreview) -> ExtendedMediaPreview {
        ExtendedMediaPreview {
            width: m.w,
            height: m.h,
            thumb: match &m.thumb {
                Some(enums::PhotoSize::PhotoStrippedSize(t)) => Some(t.bytes.clone()),
                _ => None,
            },
            video_duration: m.video_duration,
        }
    }
}

/// The paid media of a message: its price and its media, bought or
/// previewed.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PaidMedia {
    /// The price, in Stars.
    pub stars_amount: i64,
    /// Previews, or photos, videos and animations once bought.
    pub extended_media: Vec<ExtendedMedia>,
}

impl PaidMedia {
    /// pyrofork `PaidMedia._parse`. What pyrofork can't read is left out:
    /// an empty photo (pyrofork: `None` in the list) and a document neither
    /// animated nor with a video attribute (pyrofork: KeyError).
    pub fn from_raw(media: &types::MessageMediaPaidMedia) -> PaidMedia {
        use enums::DocumentAttribute as D;
        let extended_media = media
            .extended_media
            .iter()
            .filter_map(|m| match m {
                enums::MessageExtendedMedia::MessageExtendedMediaPreview(p) => {
                    Some(ExtendedMedia::Preview(ExtendedMediaPreview::from_raw(p)))
                }
                enums::MessageExtendedMedia::MessageExtendedMedia(m) => match &m.media {
                    enums::MessageMedia::MessageMediaPhoto(p) => {
                        let mut photo = Photo::from_raw(p.photo.as_ref()?, p.ttl_seconds)?;
                        if let Some(enums::Document::Document(video)) = &p.video {
                            photo.live_video = Some(Video::live_from_raw(video, p.ttl_seconds));
                        }
                        Some(ExtendedMedia::Photo(photo))
                    }
                    enums::MessageMedia::MessageMediaDocument(d) => {
                        let Some(enums::Document::Document(doc)) = &d.document else {
                            return None;
                        };
                        // pyrofork keeps the last attribute of each type.
                        let file_name = super::media::document_file_name(doc);
                        let video = doc.attributes.iter().rev().find_map(|a| match a {
                            D::DocumentAttributeVideo(v) => Some(v.as_ref()),
                            _ => None,
                        });
                        if doc
                            .attributes
                            .iter()
                            .any(|a| matches!(a, D::DocumentAttributeAnimated))
                        {
                            return Some(ExtendedMedia::Animation(Animation::from_document(
                                doc, video, file_name,
                            )));
                        }
                        Some(ExtendedMedia::Video(Video::from_document(
                            doc,
                            video?,
                            file_name,
                            d.ttl_seconds,
                        )))
                    }
                    _ => None,
                },
            })
            .collect();
        PaidMedia {
            stars_amount: media.stars_amount,
            extended_media,
        }
    }
}

/// A shipping address.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ShippingAddress {
    /// The first line of the street address.
    pub street_line1: String,
    /// The second line of the street address.
    pub street_line2: String,
    /// The city.
    pub city: String,
    /// The state, if any.
    pub state: String,
    /// The post code.
    pub post_code: String,
    /// The two-letter ISO 3166-1 alpha-2 country code.
    pub country_code: String,
}

/// What the user gave with a payment.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PaymentInfo {
    /// The user's name.
    pub name: Option<String>,
    /// The user's phone number.
    pub phone_number: Option<String>,
    /// The user's email.
    pub email: Option<String>,
    /// The user's shipping address.
    pub shipping_address: Option<ShippingAddress>,
}

impl ShippingAddress {
    /// pyrofork `ShippingAddress._parse` (its country is `country_iso2`:
    /// pyrofork reads a `country_code` Telegram doesn't send and fails).
    pub fn from_raw(address: &enums::PostAddress) -> ShippingAddress {
        let enums::PostAddress::PostAddress(a) = address;
        ShippingAddress {
            street_line1: a.street_line1.clone(),
            street_line2: a.street_line2.clone(),
            city: a.city.clone(),
            state: a.state.clone(),
            post_code: a.post_code.clone(),
            country_code: a.country_iso2.clone(),
        }
    }
}

impl PaymentInfo {
    /// pyrofork's `PaymentInfo` of a payment or a pre-checkout query.
    pub fn from_raw(info: &enums::PaymentRequestedInfo) -> PaymentInfo {
        let enums::PaymentRequestedInfo::PaymentRequestedInfo(i) = info;
        PaymentInfo {
            name: i.name.clone(),
            phone_number: i.phone.clone(),
            email: i.email.clone(),
            shipping_address: i.shipping_address.as_ref().map(ShippingAddress::from_raw),
        }
    }
}

/// A successful payment (the service message of a payment).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SuccessfulPayment {
    /// The three-letter ISO 4217 currency code, or `XTR` for Stars.
    pub currency: String,
    /// The price, in the smallest units of the currency.
    pub total_amount: i64,
    /// The bot's invoice payload, for the bot paid (pyrofork decodes it to
    /// a string when it is UTF-8, else keeps the bytes).
    pub payload: Option<Vec<u8>>,
    /// Telegram's payment id, for the bot paid.
    pub telegram_payment_charge_id: Option<String>,
    /// The provider's payment id, for the bot paid.
    pub provider_payment_charge_id: Option<String>,
    /// The shipping option chosen, for the bot paid.
    pub shipping_option_id: Option<String>,
    /// What the user gave, for the bot paid.
    pub payment_info: Option<PaymentInfo>,
}

impl SuccessfulPayment {
    /// pyrofork `SuccessfulPayment._parse` of the payer's action: the
    /// currency and amount only.
    pub fn from_sent(action: &types::MessageActionPaymentSent) -> SuccessfulPayment {
        SuccessfulPayment {
            currency: action.currency.clone(),
            total_amount: action.total_amount,
            ..SuccessfulPayment::default()
        }
    }

    /// pyrofork `SuccessfulPayment._parse` of the bot's action. Info
    /// without an address has no `shipping_address` (pyrofork reads the
    /// address and fails).
    pub fn from_sent_me(action: &types::MessageActionPaymentSentMe) -> SuccessfulPayment {
        let enums::PaymentCharge::PaymentCharge(charge) = &action.charge;
        SuccessfulPayment {
            currency: action.currency.clone(),
            total_amount: action.total_amount,
            payload: Some(action.payload.clone()),
            telegram_payment_charge_id: Some(charge.id.clone()),
            provider_payment_charge_id: Some(charge.provider_charge_id.clone()),
            shipping_option_id: action.shipping_option_id.clone(),
            payment_info: action.info.as_ref().map(PaymentInfo::from_raw),
        }
    }
}

/// A refunded payment (its service message).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PaymentRefunded {
    /// The user refunded.
    pub user: Option<Box<User>>,
    /// The three-letter ISO 4217 currency code, or `XTR` for Stars.
    pub currency: String,
    /// The price, in the smallest units of the currency.
    pub total_amount: i64,
    /// Telegram's payment id.
    pub telegram_payment_charge_id: Option<String>,
    /// The provider's payment id.
    pub provider_payment_charge_id: Option<String>,
    /// The bot's invoice payload (pyrofork decodes it to a string when it
    /// is UTF-8, else keeps the bytes).
    pub payload: Option<Vec<u8>>,
}

impl PaymentRefunded {
    /// pyrofork `PaymentRefunded._parse`. The user is read from the
    /// message's users (pyrofork asks Telegram with `get_users`); an empty
    /// charge id is `None`.
    pub fn from_raw(
        action: &types::MessageActionPaymentRefunded,
        users: &HashMap<i64, enums::User>,
    ) -> PaymentRefunded {
        let enums::PaymentCharge::PaymentCharge(charge) = &action.charge;
        let user = match &action.peer {
            enums::Peer::PeerUser(_) => users.get(&raw_peer_id(&action.peer)),
            _ => None,
        };
        PaymentRefunded {
            user: user.and_then(User::from_raw).map(Box::new),
            currency: action.currency.clone(),
            total_amount: action.total_amount,
            telegram_payment_charge_id: Some(charge.id.clone()).filter(|c| !c.is_empty()),
            provider_payment_charge_id: Some(charge.provider_charge_id.clone())
                .filter(|c| !c.is_empty()),
            payload: action.payload.clone(),
        }
    }
}

/// A new price of the messages to a chat (its service message).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PaidMessagePriceChanged {
    /// The Stars a message now costs.
    pub stars_amount: i64,
}
