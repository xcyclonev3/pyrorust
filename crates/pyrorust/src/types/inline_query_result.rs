//! Answers to inline queries (pyrofork `types.InlineQueryResult*` and the
//! `types.Input*MessageContent` they send); written to raw results by
//! [`crate::Client::answer_inline_query`].

use crate::parser::ParseMode;
use crate::types::{InlineKeyboardMarkup, InputRichMessage, LabeledPrice, MessageEntity};

/// A text message (pyrofork `InputTextMessageContent`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputTextMessageContent {
    /// The text.
    pub message_text: String,
    /// Parse mode of the text (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities instead of parsing.
    pub entities: Option<Vec<MessageEntity>>,
    /// No link preview.
    pub disable_web_page_preview: bool,
}

impl InputTextMessageContent {
    /// A text, parsed with the client's parse mode.
    pub fn new(message_text: impl Into<String>) -> Self {
        InputTextMessageContent {
            message_text: message_text.into(),
            ..Self::default()
        }
    }
}

/// A point on the map (pyrofork `InputLocationMessageContent`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputLocationMessageContent {
    /// Latitude.
    pub latitude: f64,
    /// Longitude.
    pub longitude: f64,
    /// Accuracy radius in meters (0-1500).
    pub horizontal_accuracy: Option<f64>,
    /// For live locations: how long they are updated, in seconds.
    pub live_period: Option<i32>,
    /// For live locations: direction, 1-360.
    pub heading: Option<i32>,
    /// For live locations: proximity alert radius in meters.
    pub proximity_alert_radius: Option<i32>,
}

/// A venue (pyrofork `InputVenueMessageContent`, which sends no provider:
/// the Google place fields are kept but not sent, as pyrofork).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputVenueMessageContent {
    /// Latitude.
    pub latitude: f64,
    /// Longitude.
    pub longitude: f64,
    /// Name.
    pub title: String,
    /// Address.
    pub address: String,
    /// Foursquare id.
    pub foursquare_id: Option<String>,
    /// Foursquare type.
    pub foursquare_type: Option<String>,
    /// Google Places id (not sent).
    pub google_place_id: Option<String>,
    /// Google Places type (not sent).
    pub google_place_type: Option<String>,
}

/// A phone contact (pyrofork `InputContactMessageContent`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputContactMessageContent {
    /// Phone number.
    pub phone_number: String,
    /// First name.
    pub first_name: String,
    /// Last name.
    pub last_name: Option<String>,
    /// A vCard.
    pub vcard: Option<String>,
}

/// A rich message (pyrofork `InputRichMessageContent`); its media are
/// uploaded for the bot's own chat.
#[derive(Debug, Clone, PartialEq)]
pub struct InputRichMessageContent {
    /// The rich message.
    pub rich_message: InputRichMessage,
}

/// An invoice (pyrofork `InputInvoiceMessageContent`, D166).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputInvoiceMessageContent {
    /// The product's name.
    pub title: String,
    /// Its description.
    pub description: String,
    /// The bot's own payload, which the payment updates carry (pyrofork's
    /// `str` is its UTF-8 bytes).
    pub payload: Vec<u8>,
    /// The currency (`XTR` for Telegram Stars).
    pub currency: String,
    /// The parts of the price.
    pub prices: Vec<LabeledPrice>,
    /// The payment provider's token (sent empty when `None`; pyrofork
    /// needs one, an empty one for Telegram Stars).
    pub provider_token: Option<String>,
    /// The most a tip can be (not sent, as pyrofork's).
    pub max_tip_amount: Option<i64>,
    /// The tips suggested (not sent, as pyrofork's).
    pub suggested_tip_amounts: Option<Vec<i64>>,
    /// JSON data for the payment provider (`{}` when `None`).
    pub provider_data: Option<String>,
    /// A photo of the product, by URL: its size, width and height are
    /// needed with it.
    pub photo_url: Option<String>,
    /// The photo's size in bytes.
    pub photo_size: Option<i32>,
    /// The photo's width.
    pub photo_width: Option<i32>,
    /// The photo's height.
    pub photo_height: Option<i32>,
    /// Ask for the user's name.
    pub need_name: bool,
    /// Ask for their phone number.
    pub need_phone_number: bool,
    /// Ask for their email address.
    pub need_email: bool,
    /// Ask for their shipping address.
    pub need_shipping_address: bool,
    /// Give their phone number to the provider.
    pub send_phone_number_to_provider: bool,
    /// Give their email address to the provider.
    pub send_email_to_provider: bool,
    /// The price depends on the shipping method.
    pub is_flexible: bool,
}

impl InputInvoiceMessageContent {
    /// An invoice with pyrofork's defaults.
    pub fn new(
        title: impl Into<String>,
        description: impl Into<String>,
        payload: impl Into<Vec<u8>>,
        currency: impl Into<String>,
        prices: Vec<LabeledPrice>,
    ) -> Self {
        InputInvoiceMessageContent {
            title: title.into(),
            description: description.into(),
            payload: payload.into(),
            currency: currency.into(),
            prices,
            ..Self::default()
        }
    }
}

/// What a chosen result sends instead of its own media (pyrofork
/// `InputMessageContent`).
#[derive(Debug, Clone, PartialEq)]
pub enum InputMessageContent {
    /// A text message.
    Text(InputTextMessageContent),
    /// A location.
    Location(InputLocationMessageContent),
    /// A venue.
    Venue(InputVenueMessageContent),
    /// A contact.
    Contact(InputContactMessageContent),
    /// A rich message.
    Rich(InputRichMessageContent),
    /// An invoice (boxed: it is large).
    Invoice(Box<InputInvoiceMessageContent>),
}

macro_rules! content_from {
    ($($variant:ident($ty:ty)),*) => {$(
        impl From<$ty> for InputMessageContent {
            fn from(c: $ty) -> Self {
                InputMessageContent::$variant(c)
            }
        }
    )*};
}

content_from!(
    Text(InputTextMessageContent),
    Location(InputLocationMessageContent),
    Venue(InputVenueMessageContent),
    Contact(InputContactMessageContent),
    Rich(InputRichMessageContent)
);

impl From<InputInvoiceMessageContent> for InputMessageContent {
    fn from(c: InputInvoiceMessageContent) -> Self {
        InputMessageContent::Invoice(Box::new(c))
    }
}

/// A link to an article or web page (pyrofork `InlineQueryResultArticle`).
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(missing_docs)]
pub struct InlineQueryResultArticle {
    /// Unique id of the result (1-64 bytes); a random UUID when `None`.
    pub id: Option<String>,
    /// An inline keyboard of the sent message.
    pub reply_markup: Option<InlineKeyboardMarkup>,
    /// What to send instead of the result's own media.
    pub input_message_content: Option<InputMessageContent>,
    pub title: String,
    pub url: Option<String>,
    pub description: Option<String>,
    pub thumb_url: Option<String>,
    pub thumb_width: i32,
    pub thumb_height: i32,
}

/// A photo by URL (pyrofork `InlineQueryResultPhoto`).
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(missing_docs)]
pub struct InlineQueryResultPhoto {
    /// Unique id of the result (1-64 bytes); a random UUID when `None`.
    pub id: Option<String>,
    /// An inline keyboard of the sent message.
    pub reply_markup: Option<InlineKeyboardMarkup>,
    /// What to send instead of the result's own media.
    pub input_message_content: Option<InputMessageContent>,
    /// The caption.
    pub caption: String,
    /// Parse mode of the caption (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    pub photo_url: String,
    /// The photo itself when `None`.
    pub thumb_url: Option<String>,
    pub photo_width: i32,
    pub photo_height: i32,
    pub title: Option<String>,
    pub description: Option<String>,
}

/// A GIF or soundless MPEG-4 by URL (pyrofork `InlineQueryResultAnimation`).
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct InlineQueryResultAnimation {
    /// Unique id of the result (1-64 bytes); a random UUID when `None`.
    pub id: Option<String>,
    /// An inline keyboard of the sent message.
    pub reply_markup: Option<InlineKeyboardMarkup>,
    /// What to send instead of the result's own media.
    pub input_message_content: Option<InputMessageContent>,
    /// The caption.
    pub caption: String,
    /// Parse mode of the caption (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    pub animation_url: String,
    pub animation_width: i32,
    pub animation_height: i32,
    pub animation_duration: i32,
    /// The animation itself when `None`.
    pub thumb_url: Option<String>,
    /// pyrofork default "image/jpeg".
    pub thumb_mime_type: String,
    pub title: Option<String>,
    /// Kept, not sent (as pyrofork).
    pub description: Option<String>,
}

impl Default for InlineQueryResultAnimation {
    fn default() -> Self {
        InlineQueryResultAnimation {
            id: None,
            reply_markup: None,
            input_message_content: None,
            caption: String::new(),
            parse_mode: None,
            caption_entities: None,
            animation_url: String::new(),
            animation_width: 0,
            animation_height: 0,
            animation_duration: 0,
            thumb_url: None,
            thumb_mime_type: "image/jpeg".into(),
            title: None,
            description: None,
        }
    }
}

/// An MP3 by URL (pyrofork `InlineQueryResultAudio`).
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(missing_docs)]
pub struct InlineQueryResultAudio {
    /// Unique id of the result (1-64 bytes); a random UUID when `None`.
    pub id: Option<String>,
    /// An inline keyboard of the sent message.
    pub reply_markup: Option<InlineKeyboardMarkup>,
    /// What to send instead of the result's own media.
    pub input_message_content: Option<InputMessageContent>,
    /// The caption.
    pub caption: String,
    /// Parse mode of the caption (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    pub audio_url: String,
    pub title: String,
    pub performer: String,
    pub audio_duration: i32,
    pub description: Option<String>,
    pub thumb_url: Option<String>,
}

/// A file by URL: a PDF or a ZIP (pyrofork `InlineQueryResultDocument`).
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct InlineQueryResultDocument {
    /// Unique id of the result (1-64 bytes); a random UUID when `None`.
    pub id: Option<String>,
    /// An inline keyboard of the sent message.
    pub reply_markup: Option<InlineKeyboardMarkup>,
    /// What to send instead of the result's own media.
    pub input_message_content: Option<InputMessageContent>,
    /// The caption.
    pub caption: String,
    /// Parse mode of the caption (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    pub document_url: String,
    pub title: String,
    /// pyrofork default "application/zip".
    pub mime_type: String,
    pub description: String,
    pub thumb_url: Option<String>,
    pub thumb_width: i32,
    pub thumb_height: i32,
}

impl Default for InlineQueryResultDocument {
    fn default() -> Self {
        InlineQueryResultDocument {
            id: None,
            reply_markup: None,
            input_message_content: None,
            caption: String::new(),
            parse_mode: None,
            caption_entities: None,
            document_url: String::new(),
            title: String::new(),
            mime_type: "application/zip".into(),
            description: String::new(),
            thumb_url: None,
            thumb_width: 0,
            thumb_height: 0,
        }
    }
}

/// A video page or MPEG-4 by URL (pyrofork `InlineQueryResultVideo`).
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct InlineQueryResultVideo {
    /// Unique id of the result (1-64 bytes); a random UUID when `None`.
    pub id: Option<String>,
    /// An inline keyboard of the sent message.
    pub reply_markup: Option<InlineKeyboardMarkup>,
    /// What to send instead of the result's own media.
    pub input_message_content: Option<InputMessageContent>,
    /// The caption.
    pub caption: String,
    /// Parse mode of the caption (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    pub video_url: String,
    pub thumb_url: String,
    pub title: String,
    /// pyrofork default "video/mp4".
    pub mime_type: String,
    pub video_width: i32,
    pub video_height: i32,
    pub video_duration: i32,
    pub description: Option<String>,
}

impl Default for InlineQueryResultVideo {
    fn default() -> Self {
        InlineQueryResultVideo {
            id: None,
            reply_markup: None,
            input_message_content: None,
            caption: String::new(),
            parse_mode: None,
            caption_entities: None,
            video_url: String::new(),
            thumb_url: String::new(),
            title: String::new(),
            mime_type: "video/mp4".into(),
            video_width: 0,
            video_height: 0,
            video_duration: 0,
            description: None,
        }
    }
}

/// A voice recording by URL (pyrofork `InlineQueryResultVoice`).
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(missing_docs)]
pub struct InlineQueryResultVoice {
    /// Unique id of the result (1-64 bytes); a random UUID when `None`.
    pub id: Option<String>,
    /// An inline keyboard of the sent message.
    pub reply_markup: Option<InlineKeyboardMarkup>,
    /// What to send instead of the result's own media.
    pub input_message_content: Option<InputMessageContent>,
    /// The caption.
    pub caption: String,
    /// Parse mode of the caption (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    pub voice_url: String,
    pub title: String,
    pub voice_duration: i32,
}

/// A contact (pyrofork `InlineQueryResultContact`).
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(missing_docs)]
pub struct InlineQueryResultContact {
    /// Unique id of the result (1-64 bytes); a random UUID when `None`.
    pub id: Option<String>,
    /// An inline keyboard of the sent message.
    pub reply_markup: Option<InlineKeyboardMarkup>,
    /// What to send instead of the result's own media.
    pub input_message_content: Option<InputMessageContent>,
    pub phone_number: String,
    pub first_name: String,
    pub last_name: String,
    pub vcard: String,
    pub thumb_url: Option<String>,
    pub thumb_width: i32,
    pub thumb_height: i32,
}

/// A location (pyrofork `InlineQueryResultLocation`).
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(missing_docs)]
pub struct InlineQueryResultLocation {
    /// Unique id of the result (1-64 bytes); a random UUID when `None`.
    pub id: Option<String>,
    /// An inline keyboard of the sent message.
    pub reply_markup: Option<InlineKeyboardMarkup>,
    /// What to send instead of the result's own media.
    pub input_message_content: Option<InputMessageContent>,
    pub title: String,
    pub latitude: f64,
    pub longitude: f64,
    pub horizontal_accuracy: Option<f64>,
    pub live_period: Option<i32>,
    pub heading: Option<i32>,
    pub proximity_alert_radius: Option<i32>,
    /// Kept, not sent (as pyrofork).
    pub thumb_url: Option<String>,
    pub thumb_width: i32,
    pub thumb_height: i32,
}

/// A venue (pyrofork `InlineQueryResultVenue`).
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(missing_docs)]
pub struct InlineQueryResultVenue {
    /// Unique id of the result (1-64 bytes); a random UUID when `None`.
    pub id: Option<String>,
    /// An inline keyboard of the sent message.
    pub reply_markup: Option<InlineKeyboardMarkup>,
    /// What to send instead of the result's own media.
    pub input_message_content: Option<InputMessageContent>,
    pub title: String,
    pub address: String,
    pub latitude: f64,
    pub longitude: f64,
    pub foursquare_id: Option<String>,
    pub foursquare_type: Option<String>,
    pub google_place_id: Option<String>,
    pub google_place_type: Option<String>,
    /// Kept, not sent (as pyrofork).
    pub thumb_url: Option<String>,
    pub thumb_width: i32,
    pub thumb_height: i32,
}

/// A photo on Telegram, by file id (pyrofork `InlineQueryResultCachedPhoto`).
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(missing_docs)]
pub struct InlineQueryResultCachedPhoto {
    /// Unique id of the result (1-64 bytes); a random UUID when `None`.
    pub id: Option<String>,
    /// An inline keyboard of the sent message.
    pub reply_markup: Option<InlineKeyboardMarkup>,
    /// What to send instead of the result's own media.
    pub input_message_content: Option<InputMessageContent>,
    /// The caption.
    pub caption: String,
    /// Parse mode of the caption (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    pub photo_file_id: String,
    /// Kept, not sent (as pyrofork).
    pub title: Option<String>,
    /// Kept, not sent (as pyrofork).
    pub description: Option<String>,
}

/// A file on Telegram, by file id: the cached animation, audio, document,
/// sticker, video and voice results of pyrofork share it.
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(missing_docs)]
pub struct InlineQueryResultCachedFile {
    /// Unique id of the result (1-64 bytes); a random UUID when `None`.
    pub id: Option<String>,
    /// An inline keyboard of the sent message.
    pub reply_markup: Option<InlineKeyboardMarkup>,
    /// What to send instead of the result's own media.
    pub input_message_content: Option<InputMessageContent>,
    /// The caption (stickers are sent without one, as pyrofork).
    pub caption: String,
    /// Parse mode of the caption (the client's when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    pub file_id: String,
    /// Sent by animations, documents, videos and voices.
    pub title: Option<String>,
    /// Sent by documents and videos.
    pub description: Option<String>,
}

/// A result of an inline query (pyrofork `InlineQueryResult`).
#[derive(Debug, Clone, PartialEq)]
pub enum InlineQueryResult {
    /// pyrofork `InlineQueryResultArticle` ("article").
    Article(InlineQueryResultArticle),
    /// pyrofork `InlineQueryResultPhoto` ("photo").
    Photo(InlineQueryResultPhoto),
    /// pyrofork `InlineQueryResultAnimation` ("gif").
    Animation(InlineQueryResultAnimation),
    /// pyrofork `InlineQueryResultAudio` ("audio").
    Audio(InlineQueryResultAudio),
    /// pyrofork `InlineQueryResultDocument` ("file").
    Document(InlineQueryResultDocument),
    /// pyrofork `InlineQueryResultVideo` ("video").
    Video(InlineQueryResultVideo),
    /// pyrofork `InlineQueryResultVoice` ("voice").
    Voice(InlineQueryResultVoice),
    /// pyrofork `InlineQueryResultContact` ("contact").
    Contact(InlineQueryResultContact),
    /// pyrofork `InlineQueryResultLocation` ("location").
    Location(InlineQueryResultLocation),
    /// pyrofork `InlineQueryResultVenue` ("venue").
    Venue(InlineQueryResultVenue),
    /// pyrofork `InlineQueryResultCachedPhoto` ("photo").
    CachedPhoto(InlineQueryResultCachedPhoto),
    /// pyrofork `InlineQueryResultCachedAnimation` ("gif").
    CachedAnimation(InlineQueryResultCachedFile),
    /// pyrofork `InlineQueryResultCachedAudio` ("audio"; no title).
    CachedAudio(InlineQueryResultCachedFile),
    /// pyrofork `InlineQueryResultCachedDocument` ("file").
    CachedDocument(InlineQueryResultCachedFile),
    /// pyrofork `InlineQueryResultCachedSticker` ("sticker"; no caption).
    CachedSticker(InlineQueryResultCachedFile),
    /// pyrofork `InlineQueryResultCachedVideo` ("video").
    CachedVideo(InlineQueryResultCachedFile),
    /// pyrofork `InlineQueryResultCachedVoice` ("voice").
    CachedVoice(InlineQueryResultCachedFile),
}

macro_rules! result_from {
    ($($variant:ident($ty:ty)),*) => {$(
        impl From<$ty> for InlineQueryResult {
            fn from(r: $ty) -> Self {
                InlineQueryResult::$variant(r)
            }
        }
    )*};
}

result_from!(
    Article(InlineQueryResultArticle),
    Photo(InlineQueryResultPhoto),
    Animation(InlineQueryResultAnimation),
    Audio(InlineQueryResultAudio),
    Document(InlineQueryResultDocument),
    Video(InlineQueryResultVideo),
    Voice(InlineQueryResultVoice),
    Contact(InlineQueryResultContact),
    Location(InlineQueryResultLocation),
    Venue(InlineQueryResultVenue),
    CachedPhoto(InlineQueryResultCachedPhoto)
);

impl InlineQueryResult {
    /// The result's `type` (pyrofork's).
    pub fn kind(&self) -> &'static str {
        use InlineQueryResult as R;
        match self {
            R::Article(_) => "article",
            R::Photo(_) | R::CachedPhoto(_) => "photo",
            R::Animation(_) | R::CachedAnimation(_) => "gif",
            R::Audio(_) | R::CachedAudio(_) => "audio",
            R::Document(_) | R::CachedDocument(_) => "file",
            R::Video(_) | R::CachedVideo(_) => "video",
            R::Voice(_) | R::CachedVoice(_) => "voice",
            R::Contact(_) => "contact",
            R::Location(_) => "location",
            R::Venue(_) => "venue",
            R::CachedSticker(_) => "sticker",
        }
    }
}
