//! Invoices and payment forms (pyrofork `types/payments/labeled_price.py`,
//! `invoice.py`, `payment_form.py`).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{Animation, ExtendedMediaPreview, Photo, User, Video};

/// A part of an invoice's price (pyrofork `LabeledPrice`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabeledPrice {
    /// What it is for.
    pub label: String,
    /// The price, in the smallest units of the currency (Stars for `XTR`;
    /// cents for US dollars).
    pub amount: i64,
}

impl LabeledPrice {
    /// A part of a price.
    pub fn new(label: impl Into<String>, amount: i64) -> LabeledPrice {
        LabeledPrice {
            label: label.into(),
            amount,
        }
    }

    pub(crate) fn to_raw(&self) -> enums::LabeledPrice {
        types::LabeledPrice {
            label: self.label.clone(),
            amount: self.amount,
        }
        .into()
    }
}

/// An invoice (pyrofork `Invoice`): what a message invoice or a payment
/// form asks to pay.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Invoice {
    /// The product's name.
    pub title: String,
    /// The product's description.
    pub description: String,
    /// The currency's code (`XTR`: Telegram Stars).
    pub currency: String,
    /// The total price, in the smallest units of the currency.
    pub total_amount: i64,
    /// The deep-link parameter of the invoice (empty in payment forms).
    pub start_parameter: String,
    /// The shipping address is asked for.
    pub shipping_address_requested: bool,
    /// A test invoice.
    pub test: bool,
    /// The message sent to the chat once the invoice is paid.
    pub receipt_message_id: Option<i32>,
}

impl Invoice {
    /// pyrofork `Invoice._parse` of a message invoice.
    pub fn from_raw(media: &types::MessageMediaInvoice) -> Invoice {
        Invoice {
            title: media.title.clone(),
            description: media.description.clone(),
            currency: media.currency.clone(),
            total_amount: media.total_amount,
            start_parameter: media.start_param.clone(),
            shipping_address_requested: media.shipping_address_requested,
            test: media.test,
            receipt_message_id: media.receipt_msg_id,
        }
    }

    /// The invoice of a payment form: the form's title and description,
    /// the raw invoice's currency and flags, the sum of its prices (D128).
    fn from_form(title: &str, description: &str, invoice: &enums::Invoice) -> Invoice {
        let enums::Invoice::Invoice(i) = invoice;
        Invoice {
            title: title.to_string(),
            description: description.to_string(),
            currency: i.currency.clone(),
            total_amount: i
                .prices
                .iter()
                .map(|enums::LabeledPrice::LabeledPrice(p)| p.amount)
                .fold(0i64, i64::wrapping_add),
            start_parameter: String::new(),
            shipping_address_requested: i.shipping_address_requested,
            test: i.test,
            receipt_message_id: None,
        }
    }
}

/// A payment form (pyrofork `PaymentForm`), of an invoice message or link.
#[derive(Debug, Clone, PartialEq)]
pub struct PaymentForm {
    /// The form's id, which paying names.
    pub id: i64,
    /// The bot that sent the invoice (none for gift forms, or when it did
    /// not come along).
    pub bot: Option<User>,
    /// The product's name.
    pub title: String,
    /// The product's description.
    pub description: String,
    /// What the form asks to pay.
    pub invoice: Invoice,
    /// The payment provider (forms paid with money).
    pub provider: Option<User>,
    /// The page that takes the payment (forms paid with money).
    pub url: Option<String>,
    /// The payment credentials can be saved.
    pub can_save_credentials: Option<bool>,
    /// Credentials could be saved after setting a 2FA password.
    pub is_password_missing: Option<bool>,
    /// The payment provider's name, for native payments.
    pub native_provider: Option<String>,
}

impl PaymentForm {
    /// pyrofork `PaymentForm._parse`.
    pub fn from_raw(form: &enums::payments::PaymentForm) -> PaymentForm {
        use enums::payments::PaymentForm as F;
        let user_map = |list: &[enums::User]| -> HashMap<i64, enums::User> {
            list.iter()
                .map(|u| match u {
                    enums::User::User(x) => (x.id, u.clone()),
                    enums::User::UserEmpty(x) => (x.id, u.clone()),
                })
                .collect()
        };
        let user =
            |users: &HashMap<i64, enums::User>, id: i64| users.get(&id).and_then(User::from_raw);
        match form {
            F::PaymentForm(f) => {
                let users = user_map(&f.users);
                PaymentForm {
                    id: f.form_id,
                    bot: user(&users, f.bot_id),
                    title: f.title.clone(),
                    description: f.description.clone(),
                    invoice: Invoice::from_form(&f.title, &f.description, &f.invoice),
                    provider: user(&users, f.provider_id),
                    url: Some(f.url.clone()),
                    can_save_credentials: Some(f.can_save_credentials),
                    is_password_missing: Some(f.password_missing),
                    native_provider: f.native_provider.clone(),
                }
            }
            F::PaymentFormStars(f) => {
                let users = user_map(&f.users);
                PaymentForm {
                    id: f.form_id,
                    bot: user(&users, f.bot_id),
                    title: f.title.clone(),
                    description: f.description.clone(),
                    invoice: Invoice::from_form(&f.title, &f.description, &f.invoice),
                    provider: None,
                    url: None,
                    can_save_credentials: None,
                    is_password_missing: None,
                    native_provider: None,
                }
            }
            F::PaymentFormStarGift(f) => PaymentForm {
                id: f.form_id,
                bot: None,
                title: String::new(),
                description: String::new(),
                invoice: Invoice::from_form("", "", &f.invoice),
                provider: None,
                url: None,
                can_save_credentials: None,
                is_password_missing: None,
                native_provider: None,
            },
        }
    }
}

/// A paid media: bought (pyrofork's photos, videos and animations of
/// `send_payment_form` and `PaidMedia`), or a preview of it.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ExtendedMedia {
    /// A photo (a live photo's video in `live_video`).
    Photo(Photo),
    /// A video (round videos included).
    Video(Video),
    /// An animation (in `PaidMedia`).
    Animation(Animation),
    /// A preview of a media not bought yet (in `PaidMedia`).
    Preview(ExtendedMediaPreview),
}

impl ExtendedMedia {
    /// The photo or video of a bought media, as `send_payment_form` reads
    /// it: a document without a video attribute or another media is
    /// `None` (pyrofork: KeyError, or nothing).
    pub(crate) fn from_bought(media: &enums::MessageMedia) -> Option<ExtendedMedia> {
        match media {
            enums::MessageMedia::MessageMediaPhoto(p) => {
                // pyrofork reads no self-destruct timer here.
                let mut photo = Photo::from_raw(p.photo.as_ref()?, None)?;
                if let Some(enums::Document::Document(video)) = &p.video {
                    photo.live_video = Some(Video::live_from_raw(video, None));
                }
                Some(ExtendedMedia::Photo(photo))
            }
            enums::MessageMedia::MessageMediaDocument(d) => {
                let Some(enums::Document::Document(doc)) = &d.document else {
                    return None;
                };
                doc.attributes
                    .iter()
                    .any(|a| matches!(a, enums::DocumentAttribute::DocumentAttributeVideo(_)))
                    .then(|| ExtendedMedia::Video(Video::live_from_raw(doc, None)))
            }
            _ => None,
        }
    }
}

/// The invoice a payment form is asked for (pyrofork's `chat_id` /
/// `message_id` / `invoice_link` arguments).
#[derive(Debug, Clone, PartialEq)]
pub enum InputInvoice {
    /// An invoice message.
    Message {
        /// Its chat.
        chat: crate::PeerRef,
        /// Its id.
        message_id: i32,
    },
    /// An invoice link (`https://t.me/$slug`), or its slug.
    Link(String),
}
