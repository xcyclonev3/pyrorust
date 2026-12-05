//! Bot methods (port of pyrogram/methods/bots): answering callback and
//! inline queries, bot commands, the bot's info, menu button and default
//! administrator rights, bot usernames, verifications and emoji statuses,
//! the bots a user manages, answers to web app, guest and join request
//! queries, callback answers, inline bot results, games, chats and users
//! shared with bots, collectibles.

use pyrorust_tl::{enums, functions, types};

use crate::client::random_id;
use crate::file_id::{FileId, FileLocation};
use crate::methods::media_misc::accuracy_radius;
use crate::methods::messages::{GetMessagesOptions, MessageIds};
use crate::parser::ParseMode;
use crate::reply::ReplyParams;
use crate::types::{
    pack_inline_message_id, BotAccessSettings, BotCommand, BotCommandScope, BotInfo,
    ChatJoinResultType, ChatPrivileges, CollectibleItemInfo, GameHighScore, InlineButtonAction,
    InlineKeyboardMarkup, InlineQueryResult, InputMessageContent, KeyboardButton, LoginUrlInfo,
    MenuButton, Message, MessageEntity, PreparedInlineMessage, ReplyMarkup, SentWebAppMessage,
    User,
};
use crate::utils::input_user;
use crate::{Client, ClientError, PeerRef, SendOptions};
use pyrorust_errors::RpcErrorKind;

/// Options of [`Client::send_inline_bot_result`], as pyrofork's keyword
/// arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SendInlineBotResultOptions {
    /// Send silently.
    pub disable_notification: bool,
    /// Send in this forum topic / thread.
    pub message_thread_id: Option<i32>,
    /// Reply to this message.
    pub reply_to_message_id: Option<i32>,
    /// The chat of the replied message, when it is another chat.
    pub reply_to_chat_id: Option<PeerRef>,
    /// Reply to this story of the chat.
    pub reply_to_story_id: Option<i32>,
    /// The quoted part of the replied message.
    pub quote_text: Option<String>,
    /// How to parse the quote (the client's default without one).
    pub parse_mode: Option<ParseMode>,
    /// The entities of the quote, instead of parsing it.
    pub quote_entities: Option<Vec<MessageEntity>>,
    /// Where the quote starts in the replied message (UTF-16 units).
    pub quote_offset: Option<i32>,
    /// Schedule the message (unix time).
    pub schedule_date: Option<i32>,
}

/// Options of [`Client::send_game`], as pyrofork's keyword arguments.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SendGameOptions {
    /// Send silently.
    pub disable_notification: bool,
    /// Send in this forum topic / thread.
    pub message_thread_id: Option<i32>,
    /// Send through this business connection.
    pub business_connection_id: Option<String>,
    /// Reply to this message.
    pub reply_to_message_id: Option<i32>,
    /// Protect the message from forwarding and saving.
    pub protect_content: bool,
    /// Pay to go past the broadcast limits.
    pub allow_paid_broadcast: bool,
    /// The effect of the message (private chats).
    pub message_effect_id: Option<i64>,
    /// A keyboard (an inline keyboard's first button plays the game).
    pub reply_markup: Option<ReplyMarkup>,
    /// The chat of the replied message, when it is another chat.
    pub reply_to_chat_id: Option<PeerRef>,
    /// The quoted part of the replied message.
    pub quote_text: Option<String>,
    /// The entities of the quote, instead of parsing it.
    pub quote_entities: Option<Vec<MessageEntity>>,
    /// How to parse the quote (the client's default without one).
    pub parse_mode: Option<ParseMode>,
    /// Schedule the message (unix time).
    pub schedule_date: Option<i32>,
}

/// What [`Client::set_bot_info`] changes, as pyrofork's keyword
/// arguments: what is `None` stays.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetBotInfoOptions {
    /// A bot the user owns, instead of this bot.
    pub bot: Option<PeerRef>,
    /// The name.
    pub name: Option<String>,
    /// The short description, on the bot's profile.
    pub about: Option<String>,
    /// The description, in empty chats with the bot.
    pub description: Option<String>,
}

/// The settings [`Client::set_my_settings`] changes, as pyrofork's keyword
/// arguments: what is `None` stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetMySettingsOptions {
    /// Enables or disables inline mode.
    pub supports_inline_queries: Option<bool>,
    /// The placeholder of inline queries, after the bot's username in the
    /// input field (empty for the default one).
    pub inline_query_placeholder: Option<String>,
    /// Asks for the user's location with every inline query, or stops.
    pub needs_inline_query_location: Option<bool>,
    /// The bot receives 1 out of this many chosen inline results: 1, 10,
    /// 100 or 1000, or 0 to stop receiving them.
    pub inline_feedback_share_denominator: Option<i32>,
    /// Allows or disallows adding the bot to groups.
    pub can_join_groups: Option<bool>,
    /// Disables (true) or enables (false) privacy mode.
    pub can_read_all_group_messages: Option<bool>,
    /// Allows or disallows connecting the bot to user accounts.
    pub can_connect_to_business: Option<bool>,
    /// Allows or disallows creating bots controlled by the bot.
    pub can_manage_bots: Option<bool>,
    /// Allows or disallows guest queries from chats the bot isn't in.
    pub supports_guest_queries: Option<bool>,
    /// Allows or disallows assigning the bot to join request queries.
    pub supports_join_request_queries: Option<bool>,
    /// Enables or disables forum topics in private chats with the bot.
    pub has_topics_enabled: Option<bool>,
    /// Allows or disallows users to create and delete those topics.
    pub allows_users_to_create_topics: Option<bool>,
    /// Shows those topics in a sidebar, or stops.
    pub has_topic_sidebar: Option<bool>,
    /// Allows or disallows the bot to communicate with other bots.
    pub can_communicate_with_bots: Option<bool>,
    /// How the bot receives callback queries of buttons of its messages:
    /// "default", "auto" or "inline".
    pub callback_query_mode: Option<String>,
    /// A bot the user owns, instead of this bot.
    pub bot: Option<PeerRef>,
}

/// What [`Client::verify_chat`] and [`Client::verify_user`] say of the
/// verification, as pyrofork's keyword arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VerifyOptions {
    /// Why it's verified (text links only: the other entities are left
    /// out); the bot's default description without one.
    pub custom_description: Option<String>,
    /// How to parse the description (the client's default without one).
    pub parse_mode: Option<ParseMode>,
    /// The entities of the description, instead of parsing it.
    pub custom_description_entities: Option<Vec<MessageEntity>>,
}

/// The bot of `bot` as an InputUser (pyrofork sends `resolve_peer`'s
/// InputPeer).
async fn input_bot(client: &Client, bot: PeerRef) -> Result<enums::InputUser, ClientError> {
    let peer = client.resolve_peer(bot).await?;
    input_user(&peer).ok_or(ClientError::InvalidArgument(
        "the bot id must belong to a bot",
    ))
}

/// Options of [`Client::answer_callback_query`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AnswerCallbackOptions {
    /// A notification text (0-200 characters).
    pub text: Option<String>,
    /// An alert instead of a notification at the top of the chat.
    pub show_alert: bool,
    /// A URL to open (game URLs, or t.me/your_bot?start=...).
    pub url: Option<String>,
    /// Seconds clients may cache the answer (pyrofork default 0).
    pub cache_time: i32,
}

impl Client {
    /// Answers a callback query (pyrofork `answer_callback_query`); the
    /// button stops showing progress.
    pub async fn answer_callback_query(
        &self,
        query_id: i64,
        options: AnswerCallbackOptions,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::messages::SetBotCallbackAnswer {
            alert: options.show_alert,
            query_id,
            message: options.text,
            url: options.url,
            cache_time: options.cache_time,
        })
        .await
    }
}

/// Options of [`Client::answer_inline_query`] (pyrofork's defaults).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerInlineQueryOptions {
    /// Seconds Telegram may cache the results (pyrofork default 300).
    pub cache_time: i32,
    /// Show the results as a gallery (media results).
    pub is_gallery: bool,
    /// Cache the results for this user only.
    pub is_personal: bool,
    /// The offset the next query for more results will carry; empty when
    /// there are no more.
    pub next_offset: String,
    /// A button above the results that opens a private chat with the bot.
    pub switch_pm_text: String,
    /// The /start parameter of that chat.
    pub switch_pm_parameter: String,
}

impl Default for AnswerInlineQueryOptions {
    fn default() -> Self {
        AnswerInlineQueryOptions {
            cache_time: 300,
            is_gallery: false,
            is_personal: false,
            next_offset: String::new(),
            switch_pm_text: String::new(),
            switch_pm_parameter: String::new(),
        }
    }
}

/// A random UUID (pyrofork's `str(uuid4())`, the id of results without one).
fn uuid4() -> String {
    let mut b = [0u8; 16];
    let _ = pyrorust_mtproto::encryption::random_bytes(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

/// pyrofork's `InputWebDocument` of a URL (size 0).
fn web_document(
    url: &str,
    mime_type: &str,
    attributes: Vec<enums::DocumentAttribute>,
) -> enums::InputWebDocument {
    types::InputWebDocument {
        url: url.to_string(),
        size: 0,
        mime_type: mime_type.to_string(),
        attributes,
    }
    .into()
}

fn image_size(w: i32, h: i32) -> enums::DocumentAttribute {
    types::DocumentAttributeImageSize { w, h }.into()
}

/// The thumbnail of a URL with its size, when there is one.
fn sized_thumb(
    url: Option<&str>,
    mime_type: &str,
    w: i32,
    h: i32,
) -> Option<enums::InputWebDocument> {
    url.map(|u| web_document(u, mime_type, vec![image_size(w, h)]))
}

/// What a result sends by itself (pyrofork's `send_message` default).
enum OwnMessage<'a> {
    /// `inputBotInlineMessageMediaAuto` with a caption.
    Caption(&'a str, Option<ParseMode>, Option<&'a [MessageEntity]>),
    /// `inputBotInlineMessageMediaAuto` with no caption (stickers).
    Empty,
    /// The message of a contact, location or venue result.
    Content(InputMessageContent),
}

/// The raw document of a file id (pyrofork: `FileId.decode(...)`'s media id,
/// access hash and file reference).
fn file_id_parts(file_id: &str) -> Result<(i64, i64, Vec<u8>), ClientError> {
    let decoded =
        FileId::decode(file_id).map_err(|_| ClientError::InvalidArgument("invalid file id"))?;
    match decoded.location {
        FileLocation::Document {
            media_id,
            access_hash,
        }
        | FileLocation::Photo {
            media_id,
            access_hash,
            ..
        } => Ok((media_id, access_hash, decoded.file_reference)),
        FileLocation::Web { .. } => {
            Err(ClientError::InvalidArgument("a web file id can't be sent"))
        }
    }
}

impl Client {
    /// Answers an inline query (pyrofork `answer_inline_query`).
    pub async fn answer_inline_query(
        &self,
        inline_query_id: i64,
        results: Vec<InlineQueryResult>,
        options: AnswerInlineQueryOptions,
    ) -> Result<bool, ClientError> {
        let mut raw_results = Vec::with_capacity(results.len());
        for result in &results {
            raw_results.push(self.inline_result_to_raw(result).await?);
        }
        let switch_pm = (!options.switch_pm_text.is_empty()).then(|| {
            types::InlineBotSwitchPM {
                text: options.switch_pm_text.clone(),
                start_param: options.switch_pm_parameter.clone(),
            }
            .into()
        });
        self.invoke(&functions::messages::SetInlineBotResults {
            gallery: options.is_gallery,
            private: options.is_personal,
            query_id: inline_query_id,
            results: raw_results,
            cache_time: options.cache_time,
            next_offset: Some(options.next_offset).filter(|o| !o.is_empty()),
            switch_pm,
            switch_webview: None,
        })
        .await
    }

    async fn inline_markup(
        &self,
        markup: Option<&InlineKeyboardMarkup>,
    ) -> Result<Option<enums::ReplyMarkup>, ClientError> {
        let markup = markup.cloned().map(ReplyMarkup::InlineKeyboard);
        self.reply_markup_to_raw(markup.as_ref()).await
    }

    /// pyrofork `InputMessageContent.write(client, reply_markup)`.
    async fn message_content_to_raw(
        &self,
        content: &InputMessageContent,
        markup: Option<&InlineKeyboardMarkup>,
    ) -> Result<enums::InputBotInlineMessage, ClientError> {
        // A rich message's media are uploaded before its keyboard is written.
        let reply_markup = match content {
            InputMessageContent::Rich(_) => None,
            _ => self.inline_markup(markup).await?,
        };
        Ok(match content {
            InputMessageContent::Text(t) => {
                let (message, entities) =
                    self.parse_caption(&t.message_text, t.parse_mode, t.entities.as_deref())?;
                types::InputBotInlineMessageText {
                    no_webpage: t.disable_web_page_preview,
                    invert_media: false,
                    message,
                    entities,
                    reply_markup,
                }
                .into()
            }
            InputMessageContent::Location(l) => types::InputBotInlineMessageMediaGeo {
                geo_point: types::InputGeoPoint {
                    lat: l.latitude,
                    long: l.longitude,
                    accuracy_radius: accuracy_radius(l.horizontal_accuracy),
                }
                .into(),
                heading: l.heading,
                period: l.live_period,
                proximity_notification_radius: l.proximity_alert_radius,
                reply_markup,
            }
            .into(),
            InputMessageContent::Venue(v) => types::InputBotInlineMessageMediaVenue {
                geo_point: types::InputGeoPoint {
                    lat: v.latitude,
                    long: v.longitude,
                    accuracy_radius: None,
                }
                .into(),
                title: v.title.clone(),
                address: v.address.clone(),
                provider: String::new(),
                venue_id: v.foursquare_id.clone().unwrap_or_default(),
                venue_type: v.foursquare_type.clone().unwrap_or_default(),
                reply_markup,
            }
            .into(),
            InputMessageContent::Contact(c) => types::InputBotInlineMessageMediaContact {
                phone_number: c.phone_number.clone(),
                first_name: c.first_name.clone(),
                last_name: c.last_name.clone().unwrap_or_default(),
                vcard: c.vcard.clone().unwrap_or_default(),
                reply_markup,
            }
            .into(),
            InputMessageContent::Invoice(i) => {
                let photo = match &i.photo_url {
                    None => None,
                    Some(url) => {
                        // pyrofork fails without them.
                        let (Some(size), Some(w), Some(h)) =
                            (i.photo_size, i.photo_width, i.photo_height)
                        else {
                            return Err(ClientError::InvalidArgument(
                                "an invoice photo needs its size, width and height",
                            ));
                        };
                        Some(
                            types::InputWebDocument {
                                url: url.clone(),
                                size,
                                mime_type: "image/jpg".into(),
                                attributes: vec![types::DocumentAttributeImageSize { w, h }.into()],
                            }
                            .into(),
                        )
                    }
                };
                types::InputBotInlineMessageMediaInvoice {
                    title: i.title.clone(),
                    description: i.description.clone(),
                    photo,
                    invoice: types::Invoice {
                        test: self.inner.config.test_mode,
                        name_requested: i.need_name,
                        phone_requested: i.need_phone_number,
                        email_requested: i.need_email,
                        shipping_address_requested: i.need_shipping_address,
                        flexible: i.is_flexible,
                        phone_to_provider: i.send_phone_number_to_provider,
                        email_to_provider: i.send_email_to_provider,
                        recurring: false,
                        currency: i.currency.clone(),
                        prices: i
                            .prices
                            .iter()
                            .map(crate::types::LabeledPrice::to_raw)
                            .collect(),
                        // pyrofork doesn't send the tips.
                        max_tip_amount: None,
                        suggested_tip_amounts: None,
                        terms_url: None,
                        subscription_period: None,
                    }
                    .into(),
                    payload: i.payload.clone(),
                    provider: i.provider_token.clone().unwrap_or_default(),
                    provider_data: crate::methods::payments::data_json(i.provider_data.clone()),
                    reply_markup,
                }
                .into()
            }
            InputMessageContent::Rich(r) => {
                let rich_message = r.rich_message.write(self, None, None).await?;
                types::InputBotInlineMessageRichMessage {
                    reply_markup: self.inline_markup(markup).await?,
                    rich_message,
                }
                .into()
            }
        })
    }

    /// The message a result sends: its `input_message_content`, else its own.
    async fn result_message(
        &self,
        content: Option<&InputMessageContent>,
        markup: Option<&InlineKeyboardMarkup>,
        own: OwnMessage<'_>,
    ) -> Result<enums::InputBotInlineMessage, ClientError> {
        if let Some(content) = content {
            return self.message_content_to_raw(content, markup).await;
        }
        match own {
            OwnMessage::Content(content) => self.message_content_to_raw(&content, markup).await,
            OwnMessage::Caption(caption, parse_mode, entities) => {
                let (message, entities) = self.parse_caption(caption, parse_mode, entities)?;
                Ok(types::InputBotInlineMessageMediaAuto {
                    invert_media: false,
                    message,
                    entities,
                    reply_markup: self.inline_markup(markup).await?,
                }
                .into())
            }
            OwnMessage::Empty => Ok(types::InputBotInlineMessageMediaAuto {
                invert_media: false,
                message: String::new(),
                entities: None,
                reply_markup: self.inline_markup(markup).await?,
            }
            .into()),
        }
    }

    /// pyrofork `InlineQueryResult*.write(client)`.
    async fn inline_result_to_raw(
        &self,
        result: &InlineQueryResult,
    ) -> Result<enums::InputBotInlineResult, ClientError> {
        use InlineQueryResult as R;
        let kind = result.kind().to_string();
        let new_id = |id: &Option<String>| id.clone().unwrap_or_else(uuid4);
        macro_rules! caption {
            ($r:expr) => {
                OwnMessage::Caption(&$r.caption, $r.parse_mode, $r.caption_entities.as_deref())
            };
        }
        macro_rules! message {
            ($r:expr, $own:expr) => {
                self.result_message(
                    $r.input_message_content.as_ref(),
                    $r.reply_markup.as_ref(),
                    $own,
                )
                .await?
            };
        }
        let plain = |id: String,
                     title: Option<String>,
                     description: Option<String>,
                     url: Option<String>,
                     thumb: Option<enums::InputWebDocument>,
                     content: Option<enums::InputWebDocument>,
                     send_message: enums::InputBotInlineMessage| {
            enums::InputBotInlineResult::from(types::InputBotInlineResult {
                id,
                r#type: kind.clone(),
                title,
                description,
                url,
                thumb,
                content,
                send_message,
            })
        };
        Ok(match result {
            R::Article(r) => {
                let send_message = match &r.input_message_content {
                    Some(c) => {
                        self.message_content_to_raw(c, r.reply_markup.as_ref())
                            .await?
                    }
                    // pyrofork writes None's (missing) content.
                    None => {
                        return Err(ClientError::InvalidArgument(
                            "an article needs input_message_content",
                        ))
                    }
                };
                let thumb = sized_thumb(
                    r.thumb_url.as_deref(),
                    "image/jpeg",
                    r.thumb_width,
                    r.thumb_height,
                );
                plain(
                    new_id(&r.id),
                    Some(r.title.clone()),
                    r.description.clone(),
                    r.url.clone(),
                    thumb,
                    None,
                    send_message,
                )
            }
            R::Photo(r) => {
                let photo = web_document(
                    &r.photo_url,
                    "image/jpeg",
                    vec![image_size(r.photo_width, r.photo_height)],
                );
                let thumb = match &r.thumb_url {
                    None => photo.clone(),
                    Some(u) => web_document(u, "image/jpeg", vec![]),
                };
                plain(
                    new_id(&r.id),
                    r.title.clone(),
                    r.description.clone(),
                    None,
                    Some(thumb),
                    Some(photo),
                    message!(r, caption!(r)),
                )
            }
            R::Animation(r) => {
                let animation = web_document(
                    &r.animation_url,
                    "image/gif",
                    vec![video_attribute(
                        r.animation_duration,
                        r.animation_width,
                        r.animation_height,
                    )],
                );
                let thumb = match &r.thumb_url {
                    None => animation.clone(),
                    Some(u) => web_document(u, &r.thumb_mime_type, vec![]),
                };
                plain(
                    new_id(&r.id),
                    r.title.clone(),
                    None,
                    None,
                    Some(thumb),
                    Some(animation),
                    message!(r, caption!(r)),
                )
            }
            R::Audio(r) => {
                let audio = web_document(
                    &r.audio_url,
                    "audio/mpeg",
                    vec![audio_attribute(
                        r.audio_duration,
                        Some(&r.title),
                        Some(&r.performer),
                    )],
                );
                let thumb = r
                    .thumb_url
                    .as_deref()
                    .map(|u| web_document(u, "image/jpeg", vec![]));
                plain(
                    new_id(&r.id),
                    Some(r.title.clone()),
                    r.description.clone(),
                    None,
                    thumb,
                    Some(audio),
                    message!(r, caption!(r)),
                )
            }
            R::Document(r) => {
                let document = web_document(&r.document_url, &r.mime_type, vec![]);
                let thumb = sized_thumb(
                    r.thumb_url.as_deref(),
                    "image/jpeg",
                    r.thumb_width,
                    r.thumb_height,
                );
                plain(
                    new_id(&r.id),
                    Some(r.title.clone()),
                    Some(r.description.clone()),
                    None,
                    thumb,
                    Some(document),
                    message!(r, caption!(r)),
                )
            }
            R::Video(r) => {
                let video = web_document(
                    &r.video_url,
                    &r.mime_type,
                    vec![video_attribute(
                        r.video_duration,
                        r.video_width,
                        r.video_height,
                    )],
                );
                let thumb = web_document(&r.thumb_url, "image/jpeg", vec![]);
                plain(
                    new_id(&r.id),
                    Some(r.title.clone()),
                    r.description.clone(),
                    None,
                    Some(thumb),
                    Some(video),
                    message!(r, caption!(r)),
                )
            }
            R::Voice(r) => {
                let voice = web_document(
                    &r.voice_url,
                    "audio/mpeg",
                    vec![audio_attribute(r.voice_duration, Some(&r.title), None)],
                );
                plain(
                    new_id(&r.id),
                    Some(r.title.clone()),
                    None,
                    None,
                    None,
                    Some(voice),
                    message!(r, caption!(r)),
                )
            }
            R::Contact(r) => {
                let own = OwnMessage::Content(InputMessageContent::Contact(
                    crate::types::InputContactMessageContent {
                        phone_number: r.phone_number.clone(),
                        first_name: r.first_name.clone(),
                        last_name: Some(r.last_name.clone()),
                        vcard: Some(r.vcard.clone()),
                    },
                ));
                let thumb = sized_thumb(
                    r.thumb_url.as_deref(),
                    "image/jpg",
                    r.thumb_width,
                    r.thumb_height,
                );
                plain(
                    new_id(&r.id),
                    Some(r.first_name.clone()),
                    None,
                    None,
                    thumb,
                    None,
                    message!(r, own),
                )
            }
            R::Location(r) => {
                let own = OwnMessage::Content(InputMessageContent::Location(
                    crate::types::InputLocationMessageContent {
                        latitude: r.latitude,
                        longitude: r.longitude,
                        horizontal_accuracy: r.horizontal_accuracy,
                        live_period: r.live_period,
                        heading: r.heading,
                        proximity_alert_radius: r.proximity_alert_radius,
                    },
                ));
                plain(
                    new_id(&r.id),
                    Some(r.title.clone()),
                    None,
                    None,
                    None,
                    None,
                    message!(r, own),
                )
            }
            R::Venue(r) => {
                let send_message = match &r.input_message_content {
                    Some(c) => {
                        self.message_content_to_raw(c, r.reply_markup.as_ref())
                            .await?
                    }
                    None => {
                        // The venue result names its provider, its content doesn't (pyrofork).
                        let foursquare = r.foursquare_id.is_some() || r.foursquare_type.is_some();
                        let google = r.google_place_id.is_some() || r.google_place_type.is_some();
                        let provider = if foursquare {
                            "foursquare"
                        } else if google {
                            "google"
                        } else {
                            ""
                        };
                        let pick = |a: &Option<String>, b: &Option<String>| {
                            a.clone()
                                .filter(|s| !s.is_empty())
                                .or_else(|| b.clone().filter(|s| !s.is_empty()))
                                .unwrap_or_default()
                        };
                        types::InputBotInlineMessageMediaVenue {
                            geo_point: types::InputGeoPoint {
                                lat: r.latitude,
                                long: r.longitude,
                                accuracy_radius: None,
                            }
                            .into(),
                            title: r.title.clone(),
                            address: r.address.clone(),
                            provider: provider.to_string(),
                            venue_id: pick(&r.foursquare_id, &r.google_place_id),
                            venue_type: pick(&r.foursquare_type, &r.google_place_type),
                            reply_markup: self.inline_markup(r.reply_markup.as_ref()).await?,
                        }
                        .into()
                    }
                };
                plain(
                    new_id(&r.id),
                    Some(r.title.clone()),
                    None,
                    None,
                    None,
                    None,
                    send_message,
                )
            }
            R::CachedPhoto(r) => {
                let (id, access_hash, file_reference) = file_id_parts(&r.photo_file_id)?;
                types::InputBotInlineResultPhoto {
                    id: new_id(&r.id),
                    r#type: kind,
                    photo: types::InputPhoto {
                        id,
                        access_hash,
                        file_reference,
                    }
                    .into(),
                    send_message: message!(r, caption!(r)),
                }
                .into()
            }
            R::CachedAnimation(r)
            | R::CachedAudio(r)
            | R::CachedDocument(r)
            | R::CachedSticker(r)
            | R::CachedVideo(r)
            | R::CachedVoice(r) => {
                let (id, access_hash, file_reference) = file_id_parts(&r.file_id)?;
                let (title, description, own) = match result {
                    R::CachedAudio(_) => (None, None, caption!(r)),
                    R::CachedSticker(_) => (None, None, OwnMessage::Empty),
                    R::CachedDocument(_) | R::CachedVideo(_) => {
                        (r.title.clone(), r.description.clone(), caption!(r))
                    }
                    _ => (r.title.clone(), None, caption!(r)),
                };
                types::InputBotInlineResultDocument {
                    id: new_id(&r.id),
                    r#type: kind,
                    title,
                    description,
                    document: types::InputDocument {
                        id,
                        access_hash,
                        file_reference,
                    }
                    .into(),
                    send_message: message!(r, own),
                }
                .into()
            }
        })
    }
}

/// pyrofork's `DocumentAttributeVideo(duration, w, h)` of web videos.
fn video_attribute(duration: i32, w: i32, h: i32) -> enums::DocumentAttribute {
    types::DocumentAttributeVideo {
        round_message: false,
        supports_streaming: false,
        nosound: false,
        duration: f64::from(duration),
        w,
        h,
        preload_prefix_size: None,
        video_start_ts: None,
        video_codec: None,
    }
    .into()
}

/// pyrofork's `DocumentAttributeAudio(duration, title, performer)`.
fn audio_attribute(
    duration: i32,
    title: Option<&str>,
    performer: Option<&str>,
) -> enums::DocumentAttribute {
    types::DocumentAttributeAudio {
        voice: false,
        duration,
        title: title.map(str::to_string),
        performer: performer.map(str::to_string),
        waveform: None,
    }
    .into()
}

impl Client {
    /// pyrofork `BotCommandScope.write`: the raw scope, its chats resolved.
    async fn raw_bot_command_scope(
        &self,
        scope: &BotCommandScope,
    ) -> Result<enums::BotCommandScope, ClientError> {
        Ok(match scope {
            BotCommandScope::Default => enums::BotCommandScope::BotCommandScopeDefault,
            BotCommandScope::AllPrivateChats => enums::BotCommandScope::BotCommandScopeUsers,
            BotCommandScope::AllGroupChats => enums::BotCommandScope::BotCommandScopeChats,
            BotCommandScope::AllChatAdministrators => {
                enums::BotCommandScope::BotCommandScopeChatAdmins
            }
            BotCommandScope::Chat { chat_id } => types::BotCommandScopePeer {
                peer: self.resolve_peer(chat_id.clone()).await?,
            }
            .into(),
            BotCommandScope::ChatAdministrators { chat_id } => types::BotCommandScopePeerAdmins {
                peer: self.resolve_peer(chat_id.clone()).await?,
            }
            .into(),
            BotCommandScope::ChatMember { chat_id, user_id } => {
                let peer = self.resolve_peer(chat_id.clone()).await?;
                let user = self.resolve_peer(user_id.clone()).await?;
                types::BotCommandScopePeerUser {
                    peer,
                    user_id: input_user(&user).ok_or(ClientError::InvalidArgument(
                        "the user id must belong to a user",
                    ))?,
                }
                .into()
            }
        })
    }

    /// Sets the commands of the bot for a scope and a language (pyrofork
    /// `set_bot_commands`; `BotCommandScope::Default` and `""` for every
    /// language by default there).
    pub async fn set_bot_commands(
        &self,
        commands: &[BotCommand],
        scope: &BotCommandScope,
        language_code: &str,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::bots::SetBotCommands {
            scope: self.raw_bot_command_scope(scope).await?,
            lang_code: language_code.to_string(),
            commands: commands.iter().map(BotCommand::to_raw).collect(),
        })
        .await
    }

    /// The commands of the bot for a scope and a language (pyrofork
    /// `get_bot_commands`).
    pub async fn get_bot_commands(
        &self,
        scope: &BotCommandScope,
        language_code: &str,
    ) -> Result<Vec<BotCommand>, ClientError> {
        let commands = self
            .invoke(&functions::bots::GetBotCommands {
                scope: self.raw_bot_command_scope(scope).await?,
                lang_code: language_code.to_string(),
            })
            .await?;
        Ok(commands.iter().map(BotCommand::from_raw).collect())
    }

    /// Deletes the commands of the bot for a scope and a language, back to
    /// those of wider scopes (pyrofork `delete_bot_commands`).
    pub async fn delete_bot_commands(
        &self,
        scope: &BotCommandScope,
        language_code: &str,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::bots::ResetBotCommands {
            scope: self.raw_bot_command_scope(scope).await?,
            lang_code: language_code.to_string(),
        })
        .await
    }

    /// The name and descriptions of this bot, or of a bot the user owns, in
    /// a language (pyrofork `get_bot_info`).
    pub async fn get_bot_info(
        &self,
        lang_code: &str,
        bot: Option<PeerRef>,
    ) -> Result<BotInfo, ClientError> {
        let bot = match bot {
            Some(bot) => Some(input_bot(self, bot).await?),
            None => None,
        };
        let info = self
            .invoke(&functions::bots::GetBotInfo {
                bot,
                lang_code: lang_code.to_string(),
            })
            .await?;
        Ok(BotInfo::from_raw(&info))
    }

    /// Changes the name and descriptions of this bot, or of a bot the user
    /// owns, in a language (pyrofork `set_bot_info`).
    pub async fn set_bot_info(
        &self,
        lang_code: &str,
        options: SetBotInfoOptions,
    ) -> Result<bool, ClientError> {
        let bot = match options.bot {
            Some(bot) => Some(input_bot(self, bot).await?),
            None => None,
        };
        self.invoke(&functions::bots::SetBotInfo {
            bot,
            lang_code: lang_code.to_string(),
            name: options.name,
            about: options.about,
            description: options.description,
        })
        .await
    }

    /// The administrator rights the bot asks for when added to groups, or
    /// with `for_channels` to channels; `None` when it asks for none
    /// (pyrofork `get_bot_default_privileges`).
    pub async fn get_bot_default_privileges(
        &self,
        for_channels: bool,
    ) -> Result<Option<ChatPrivileges>, ClientError> {
        let full = self
            .invoke(&functions::users::GetFullUser {
                id: enums::InputUser::InputUserSelf,
            })
            .await?;
        let enums::users::UserFull::UserFull(r) = &full;
        let enums::UserFull::UserFull(f) = &r.full_user;
        let rights = if for_channels {
            &f.bot_broadcast_admin_rights
        } else {
            &f.bot_group_admin_rights
        };
        Ok(rights.as_ref().map(ChatPrivileges::from_raw))
    }

    /// Sets the administrator rights the bot asks for when added to groups,
    /// or with `for_channels` to channels; `None` for none (pyrofork
    /// `set_bot_default_privileges`, which leaves out the rights of topics
    /// and stories).
    pub async fn set_bot_default_privileges(
        &self,
        privileges: Option<&ChatPrivileges>,
        for_channels: bool,
    ) -> Result<bool, ClientError> {
        // None: no rights at all.
        let has = |right: fn(&ChatPrivileges) -> bool| privileges.is_some_and(right);
        let admin_rights: enums::ChatAdminRights = types::ChatAdminRights {
            change_info: has(|p| p.can_change_info),
            post_messages: has(|p| p.can_post_messages),
            edit_messages: has(|p| p.can_edit_messages),
            delete_messages: has(|p| p.can_delete_messages),
            ban_users: has(|p| p.can_restrict_members),
            invite_users: has(|p| p.can_invite_users),
            pin_messages: has(|p| p.can_pin_messages),
            add_admins: has(|p| p.can_promote_members),
            anonymous: has(|p| p.is_anonymous),
            manage_call: has(|p| p.can_manage_video_chats),
            other: has(|p| p.can_manage_chat),
            manage_topics: false,
            post_stories: false,
            edit_stories: false,
            delete_stories: false,
            manage_direct_messages: has(|p| p.can_manage_direct_messages),
            manage_ranks: has(|p| p.can_manage_tags),
            manage_welcome_messages: has(|p| p.can_send_welcome_messages),
            manage_linked_peers: has(|p| p.can_edit_chat_list),
        }
        .into();
        if for_channels {
            self.invoke(&functions::bots::SetBotBroadcastDefaultAdminRights { admin_rights })
                .await
        } else {
            self.invoke(&functions::bots::SetBotGroupDefaultAdminRights { admin_rights })
                .await
        }
    }

    /// The menu button of the bot in a private chat, or by default with
    /// `None` (pyrofork `get_chat_menu_button`); `None` when Telegram gives
    /// none.
    pub async fn get_chat_menu_button(
        &self,
        chat: Option<PeerRef>,
    ) -> Result<Option<MenuButton>, ClientError> {
        let button = match chat {
            Some(chat) => {
                let peer = self.resolve_peer(chat).await?;
                let user_id = input_user(&peer).ok_or(ClientError::InvalidArgument(
                    "the chat id must belong to a user",
                ))?;
                Some(
                    self.invoke(&functions::bots::GetBotMenuButton { user_id })
                        .await?,
                )
            }
            None => {
                let full = self
                    .invoke(&functions::users::GetFullUser {
                        id: enums::InputUser::InputUserSelf,
                    })
                    .await?;
                let enums::users::UserFull::UserFull(r) = full;
                let enums::UserFull::UserFull(f) = r.full_user;
                f.bot_info
                    .and_then(|enums::BotInfo::BotInfo(i)| i.menu_button)
            }
        };
        Ok(button.as_ref().map(MenuButton::from_raw))
    }

    /// Sets the menu button of the bot in a private chat, or by default with
    /// `None`; `MenuButton::Default` without a button (pyrofork
    /// `set_chat_menu_button`, which returns True whatever Telegram says).
    pub async fn set_chat_menu_button(
        &self,
        chat: Option<PeerRef>,
        menu_button: Option<&MenuButton>,
    ) -> Result<bool, ClientError> {
        let peer = self
            .resolve_peer(chat.unwrap_or_else(|| PeerRef::from("me")))
            .await?;
        let user_id = input_user(&peer).ok_or(ClientError::InvalidArgument(
            "the chat id must belong to a user",
        ))?;
        self.invoke(&functions::bots::SetBotMenuButton {
            user_id,
            button: menu_button.unwrap_or(&MenuButton::Default).to_raw(),
        })
        .await?;
        Ok(true)
    }

    /// Adds a username to a bot the user owns (pyrofork
    /// `add_bot_secondary_username`).
    pub async fn add_bot_secondary_username(
        &self,
        bot_id: impl Into<PeerRef>,
        username: &str,
    ) -> Result<bool, ClientError> {
        let bot = input_bot(self, bot_id.into()).await?;
        self.invoke(&functions::bots::AddUsername {
            bot,
            username: username.to_string(),
        })
        .await
    }

    /// Deletes the username Telegram marks as deletable from a bot the user
    /// owns; True when it has none (pyrofork `delete_bot_secondary_username`).
    pub async fn delete_bot_secondary_username(
        &self,
        bot_id: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        let bot = input_bot(self, bot_id.into()).await?;
        let users = self
            .invoke(&functions::users::GetUsers {
                id: vec![bot.clone()],
            })
            .await?;
        let deletable = match users.first() {
            Some(enums::User::User(u)) => u.usernames.iter().flatten().find_map(|n| {
                let enums::Username::Username(n) = n;
                n.deletable.then(|| n.username.clone())
            }),
            _ => None,
        };
        let Some(username) = deletable else {
            return Ok(true);
        };
        self.invoke(&functions::bots::RemoveUsername { bot, username })
            .await
    }

    /// Shows or hides a username of a bot the user owns (pyrofork
    /// `toggle_bot_username_is_active`).
    pub async fn toggle_bot_username_is_active(
        &self,
        bot_id: impl Into<PeerRef>,
        username: &str,
        is_active: bool,
    ) -> Result<bool, ClientError> {
        let bot = input_bot(self, bot_id.into()).await?;
        self.invoke(&functions::bots::ToggleUsername {
            bot,
            username: username.to_string(),
            active: is_active,
        })
        .await
    }

    /// Whether a username is free for a new bot, or with `is_secondary` as
    /// another username of a bot; an occupied username or one for sale is
    /// False, as TDLib and pyrofork (`check_bot_username`).
    pub async fn check_bot_username(
        &self,
        username: &str,
        is_secondary: bool,
    ) -> Result<bool, ClientError> {
        match self
            .invoke(&functions::bots::CheckUsername {
                additional: is_secondary,
                username: username.to_string(),
            })
            .await
        {
            Err(e)
                if e.rpc().is_some_and(|r| {
                    r.is(RpcErrorKind::UsernameOccupied)
                        || r.is(RpcErrorKind::UsernamePurchaseAvailable)
                }) =>
            {
                Ok(false)
            }
            other => other,
        }
    }

    /// pyrofork `set_custom_verification`: verifies a chat or user on behalf
    /// of the bot, or removes the verification.
    async fn set_custom_verification(
        &self,
        peer: PeerRef,
        is_verified: bool,
        options: VerifyOptions,
    ) -> Result<bool, ClientError> {
        let mut custom_description = None;
        // An empty description parses to an empty text: none, as pyrofork.
        if let Some(description) = options.custom_description {
            let parse = SendOptions {
                parse_mode: options.parse_mode,
                entities: options.custom_description_entities,
                ..SendOptions::default()
            };
            let (text, entities) = self.parse_text(&description, &parse)?;
            if !text.is_empty() {
                // Only text links are taken.
                let entities = entities
                    .into_iter()
                    .flatten()
                    .filter(|e| matches!(e, enums::MessageEntity::MessageEntityTextUrl(_)))
                    .collect();
                custom_description = Some(types::TextWithEntities { text, entities }.into());
            }
        }
        self.invoke(&functions::bots::SetCustomVerification {
            enabled: is_verified,
            bot: None,
            peer: self.resolve_peer(peer).await?,
            custom_description,
        })
        .await
    }

    /// Verifies a chat on behalf of the bot (pyrofork `verify_chat`).
    pub async fn verify_chat(
        &self,
        chat_id: impl Into<PeerRef>,
        options: VerifyOptions,
    ) -> Result<bool, ClientError> {
        self.set_custom_verification(chat_id.into(), true, options)
            .await
    }

    /// Verifies a user on behalf of the bot (pyrofork `verify_user`).
    pub async fn verify_user(
        &self,
        user_id: impl Into<PeerRef>,
        options: VerifyOptions,
    ) -> Result<bool, ClientError> {
        self.set_custom_verification(user_id.into(), true, options)
            .await
    }

    /// Removes the bot's verification of a chat (pyrofork
    /// `remove_chat_verification`).
    pub async fn remove_chat_verification(
        &self,
        chat_id: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        self.set_custom_verification(chat_id.into(), false, VerifyOptions::default())
            .await
    }

    /// Removes the bot's verification of a user (pyrofork
    /// `remove_user_verification`).
    pub async fn remove_user_verification(
        &self,
        user_id: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        self.set_custom_verification(user_id.into(), false, VerifyOptions::default())
            .await
    }

    /// Sets the emoji status of a user who allowed the bot to, until a time
    /// (unix time) if given; no emoji clears it (pyrofork
    /// `set_user_emoji_status`). An expiration without an emoji is
    /// `InvalidArgument`, as pyrofork's ValueError.
    pub async fn set_user_emoji_status(
        &self,
        user_id: impl Into<PeerRef>,
        emoji_status_custom_emoji_id: Option<i64>,
        emoji_status_expiration_date: Option<i32>,
    ) -> Result<bool, ClientError> {
        let emoji_status = match (
            emoji_status_custom_emoji_id.filter(|&id| id != 0),
            emoji_status_expiration_date,
        ) {
            (Some(document_id), until) => types::EmojiStatus { document_id, until }.into(),
            (None, Some(_)) => {
                return Err(ClientError::InvalidArgument(
                    "Pass emoji_status_custom_emoji_id with emoji_status_expiration_date",
                ))
            }
            (None, None) => enums::EmojiStatus::EmojiStatusEmpty,
        };
        let peer = self.resolve_peer(user_id).await?;
        self.invoke(&functions::bots::UpdateUserEmojiStatus {
            user_id: input_user(&peer).ok_or(ClientError::InvalidArgument(
                "the user id must belong to a user",
            ))?,
            emoji_status,
        })
        .await
    }

    /// The bots the user owns (pyrofork `get_owned_bots`; deleted ones are
    /// left out).
    pub async fn get_owned_bots(&self) -> Result<Vec<User>, ClientError> {
        let bots = self.invoke(&functions::bots::GetAdminedBots {}).await?;
        Ok(bots.iter().filter_map(User::from_raw).collect())
    }

    /// The bots Telegram recommends with a bot (pyrofork `get_similar_bots`;
    /// deleted ones are left out).
    pub async fn get_similar_bots(
        &self,
        bot: impl Into<PeerRef>,
    ) -> Result<Vec<User>, ClientError> {
        let bot = input_bot(self, bot.into()).await?;
        let users = match self
            .invoke(&functions::bots::GetBotRecommendations { bot })
            .await?
        {
            enums::users::Users::Users(u) => u.users,
            enums::users::Users::UsersSlice(u) => u.users,
        };
        Ok(users.iter().filter_map(User::from_raw).collect())
    }

    /// The token of a bot the user manages, a new one with `revoke`
    /// (pyrofork `get_managed_bot_token`).
    pub async fn get_managed_bot_token(
        &self,
        bot_id: impl Into<PeerRef>,
        revoke: bool,
    ) -> Result<String, ClientError> {
        let bot = input_bot(self, bot_id.into()).await?;
        let enums::bots::ExportedBotToken::ExportedBotToken(r) = self
            .invoke(&functions::bots::ExportBotToken { bot, revoke })
            .await?;
        Ok(r.token)
    }

    /// Who may use a bot the user manages (pyrofork
    /// `get_managed_bot_access_settings`).
    pub async fn get_managed_bot_access_settings(
        &self,
        bot_id: impl Into<PeerRef>,
    ) -> Result<BotAccessSettings, ClientError> {
        let bot = input_bot(self, bot_id.into()).await?;
        let settings = self
            .invoke(&functions::bots::GetAccessSettings { bot })
            .await?;
        Ok(BotAccessSettings::from_raw(&settings))
    }

    /// Sets who may use a bot the user manages: with `is_restricted`, only
    /// the users added (pyrofork `set_managed_bot_access_settings`).
    pub async fn set_managed_bot_access_settings<P: Into<PeerRef>>(
        &self,
        bot_id: impl Into<PeerRef>,
        is_restricted: bool,
        added_user_ids: impl IntoIterator<Item = P>,
    ) -> Result<bool, ClientError> {
        let bot = input_bot(self, bot_id.into()).await?;
        let mut add_users = Vec::new();
        for user in added_user_ids {
            add_users.push(input_bot(self, user.into()).await?);
        }
        self.invoke(&functions::bots::EditAccessSettings {
            restricted: is_restricted,
            bot,
            add_users: (!add_users.is_empty()).then_some(add_users),
        })
        .await
    }

    /// Creates a bot managed by another bot, which the user owns (pyrofork
    /// `create_bot`); the new bot is cached, to be used right away. `None`
    /// for a deleted user.
    pub async fn create_bot(
        &self,
        manager_bot_id: impl Into<PeerRef>,
        name: &str,
        username: &str,
        via_link: bool,
    ) -> Result<Option<User>, ClientError> {
        let manager_id = input_bot(self, manager_bot_id.into()).await?;
        let user = self
            .invoke(&functions::bots::CreateBot {
                via_deeplink: via_link,
                name: name.to_string(),
                username: username.to_string(),
                manager_id,
            })
            .await?;
        self.fetch_peers([&user], [])?;
        Ok(User::from_raw(&user))
    }

    /// Invites users to a bot (pyrofork `invite_users_to_bot`).
    pub async fn invite_users_to_bot<P: Into<PeerRef>>(
        &self,
        bot_id: impl Into<PeerRef>,
        user_ids: impl IntoIterator<Item = P>,
    ) -> Result<bool, ClientError> {
        let bot = input_bot(self, bot_id.into()).await?;
        let mut users = Vec::new();
        for user in user_ids {
            users.push(input_bot(self, user.into()).await?);
        }
        self.invoke(&functions::messages::InviteUsersToBot { bot, users })
            .await
    }

    /// Answers a web app query with a message the app's user sends (pyrofork
    /// `answer_web_app_query`).
    pub async fn answer_web_app_query(
        &self,
        web_app_query_id: &str,
        result: &InlineQueryResult,
    ) -> Result<SentWebAppMessage, ClientError> {
        let result = self.inline_result_to_raw(result).await?;
        let sent = self
            .invoke(&functions::messages::SendWebViewResultMessage {
                bot_query_id: web_app_query_id.to_string(),
                result,
            })
            .await?;
        Ok(SentWebAppMessage::from_raw(&sent))
    }

    /// Answers a guest query with a message; the id of the inline message
    /// sent (pyrofork `answer_guest_query`).
    pub async fn answer_guest_query(
        &self,
        guest_query_id: i64,
        result: &InlineQueryResult,
    ) -> Result<String, ClientError> {
        let result = self.inline_result_to_raw(result).await?;
        let id = self
            .invoke(&functions::messages::SetBotGuestChatResult {
                query_id: guest_query_id,
                result,
            })
            .await?;
        Ok(pack_inline_message_id(&id))
    }

    /// Answers a request to join a chat the bot guards (pyrofork
    /// `answer_chat_join_request_query`): a web app needs its URL, the
    /// other answers take none (`InvalidArgument`, as pyrofork's
    /// ValueError).
    pub async fn answer_chat_join_request_query(
        &self,
        query_id: i64,
        result: ChatJoinResultType,
        url: Option<&str>,
    ) -> Result<bool, ClientError> {
        let result = match (result, url) {
            (ChatJoinResultType::WebApp, Some(url)) if !url.is_empty() => {
                types::JoinChatBotResultWebView {
                    url: url.to_string(),
                }
                .into()
            }
            (ChatJoinResultType::WebApp, _) => {
                return Err(ClientError::InvalidArgument(
                    "A Web App URL is required to answer with ChatJoinResultType.WEB_APP",
                ))
            }
            (_, Some(_)) => {
                return Err(ClientError::InvalidArgument(
                    "A URL can only be passed with ChatJoinResultType.WEB_APP",
                ))
            }
            (ChatJoinResultType::Approved, None) => {
                enums::JoinChatBotResult::JoinChatBotResultApproved
            }
            (ChatJoinResultType::Declined, None) => {
                enums::JoinChatBotResult::JoinChatBotResultDeclined
            }
            (ChatJoinResultType::Queued, None) => enums::JoinChatBotResult::JoinChatBotResultQueued,
        };
        self.invoke(&functions::bots::SetJoinChatResults { query_id, result })
            .await
    }

    /// Presses an inline button of a bot's message: the bot's answer, as
    /// pyrofork returns it (`request_callback_answer`); a button asking for
    /// the two-step verification password gets its SRP proof. Sent once,
    /// waiting at most `timeout` ([`REQUEST_CALLBACK_ANSWER_TIMEOUT`] in
    /// pyrofork).
    pub async fn request_callback_answer(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        callback_data: impl Into<Vec<u8>>,
        password: Option<&str>,
        timeout: std::time::Duration,
    ) -> Result<enums::messages::BotCallbackAnswer, ClientError> {
        let password = match password.filter(|p| !p.is_empty()) {
            Some(password) => Some(self.password_check(password).await?),
            None => None,
        };
        let peer = self.resolve_peer(chat).await?;
        self.invoke_once(
            &functions::messages::GetBotCallbackAnswer {
                game: false,
                peer,
                msg_id: message_id,
                data: Some(callback_data.into()),
                password,
            },
            timeout,
        )
        .await
    }

    /// The results of an inline bot for a query, as Telegram gives them
    /// (pyrofork `get_inline_bot_results`, which returns the raw type too);
    /// the location only with both coordinates. A bot that doesn't answer
    /// in time is the RPC error Timeout (-503), retried as a 503 first, as
    /// pyrofork (its TimeoutError for it is never raised).
    pub async fn get_inline_bot_results(
        &self,
        bot: impl Into<PeerRef>,
        query: &str,
        offset: &str,
        latitude: Option<f64>,
        longitude: Option<f64>,
    ) -> Result<enums::messages::BotResults, ClientError> {
        let bot = input_bot(self, bot.into()).await?;
        let geo_point = match (latitude, longitude) {
            (Some(lat), Some(long)) => Some(
                types::InputGeoPoint {
                    lat,
                    long,
                    accuracy_radius: None,
                }
                .into(),
            ),
            _ => None,
        };
        self.invoke(&functions::messages::GetInlineBotResults {
            bot,
            peer: enums::InputPeer::InputPeerSelf,
            geo_point,
            query: query.to_string(),
            offset: offset.to_string(),
        })
        .await
    }

    /// Sends a result of an inline bot's answer as a message (pyrofork
    /// `send_inline_bot_result`): the message sent, `None` when the answer
    /// has none.
    pub async fn send_inline_bot_result(
        &self,
        chat: impl Into<PeerRef>,
        query_id: i64,
        result_id: &str,
        options: SendInlineBotResultOptions,
    ) -> Result<Option<Message>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let params = ReplyParams {
            reply_to_message_id: options.reply_to_message_id,
            message_thread_id: options.message_thread_id,
            reply_to_story_id: options.reply_to_story_id,
            reply_to_chat_id: options.reply_to_chat_id.as_ref(),
            quote_text: options.quote_text.as_deref(),
            quote_entities: options.quote_entities.as_deref(),
            quote_offset: options.quote_offset,
            parse_mode: options.parse_mode,
            ..ReplyParams::default()
        };
        let reply_to = self.reply_to(&peer, params).await?;
        let answer = self
            .invoke(&functions::messages::SendInlineBotResult {
                silent: options.disable_notification,
                background: false,
                clear_draft: false,
                hide_via: false,
                peer,
                reply_to,
                random_id: random_id(),
                query_id,
                id: result_id.to_string(),
                schedule_date: options.schedule_date,
                send_as: None,
                quick_reply_shortcut: None,
                allow_paid_stars: None,
            })
            .await?;
        Ok(self.new_messages(&answer, false).await.into_iter().next())
    }

    /// Sends a game of the bot (pyrofork `send_game`): the message sent,
    /// `None` when the answer has none.
    pub async fn send_game(
        &self,
        chat: impl Into<PeerRef>,
        game_short_name: &str,
        options: SendGameOptions,
    ) -> Result<Option<Message>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let params = ReplyParams {
            reply_to_message_id: options.reply_to_message_id,
            message_thread_id: options.message_thread_id,
            reply_to_chat_id: options.reply_to_chat_id.as_ref(),
            quote_text: options.quote_text.as_deref(),
            quote_entities: options.quote_entities.as_deref(),
            parse_mode: options.parse_mode,
            ..ReplyParams::default()
        };
        let reply_to = self.reply_to(&peer, params).await?;
        let request = functions::messages::SendMedia {
            silent: options.disable_notification,
            background: false,
            clear_draft: false,
            noforwards: options.protect_content,
            update_stickersets_order: false,
            invert_media: false,
            allow_paid_floodskip: options.allow_paid_broadcast,
            peer,
            reply_to,
            media: types::InputMediaGame {
                id: types::InputGameShortName {
                    bot_id: enums::InputUser::InputUserSelf,
                    short_name: game_short_name.to_string(),
                }
                .into(),
            }
            .into(),
            message: String::new(),
            random_id: random_id(),
            reply_markup: self
                .reply_markup_to_raw(options.reply_markup.as_ref())
                .await?,
            entities: None,
            schedule_date: options.schedule_date,
            schedule_repeat_period: None,
            send_as: None,
            quick_reply_shortcut: None,
            effect: options.message_effect_id,
            allow_paid_stars: None,
            suggested_post: None,
        };
        let business = options.business_connection_id.as_deref();
        let answer = self.invoke_through(business, &request, None).await?;
        let message = self.message_from_updates(&answer, false).await?;
        Ok(message.map(|mut m| {
            m.business_connection_id = m
                .business_connection_id
                .or_else(|| business.map(str::to_string));
            m
        }))
    }

    /// Sets the score of a user in a game message (pyrofork
    /// `set_game_score`): the edited message, or `None` (pyrofork: True)
    /// when it isn't edited. `force` lowers a score; `disable_edit_message`
    /// leaves the message as it is.
    pub async fn set_game_score(
        &self,
        user_id: impl Into<PeerRef>,
        score: i32,
        force: bool,
        disable_edit_message: bool,
        chat_id: impl Into<PeerRef>,
        message_id: i32,
    ) -> Result<Option<Message>, ClientError> {
        let peer = self.resolve_peer(chat_id).await?;
        let user = input_bot(self, user_id.into()).await?;
        let answer = self
            .invoke(&functions::messages::SetGameScore {
                edit_message: !disable_edit_message,
                force,
                peer,
                id: message_id,
                user_id: user,
                score,
            })
            .await?;
        self.message_from_updates(&answer, true).await
    }

    /// The high scores of a game message around a user (pyrofork
    /// `get_game_high_scores`).
    pub async fn get_game_high_scores(
        &self,
        user_id: impl Into<PeerRef>,
        chat_id: impl Into<PeerRef>,
        message_id: i32,
    ) -> Result<Vec<GameHighScore>, ClientError> {
        let peer = self.resolve_peer(chat_id).await?;
        let user = input_bot(self, user_id.into()).await?;
        let enums::messages::HighScores::HighScores(r) = self
            .invoke(&functions::messages::GetGameHighScores {
                peer,
                id: message_id,
                user_id: user,
            })
            .await?;
        let users = crate::methods::chat_members::users_by_id(r.users);
        Ok(r.scores
            .iter()
            .map(|s| GameHighScore::from_raw(s, &users))
            .collect())
    }

    /// pyrofork `send_bot_requested_peers`: shares peers with a bot through
    /// a button of a bot's message, or one the bot prepared for a Mini App.
    async fn send_bot_requested_peers(
        &self,
        chat: PeerRef,
        button_id: i32,
        peers: Vec<PeerRef>,
        message_id: Option<i32>,
        prepared_button_id: Option<&str>,
    ) -> Result<bool, ClientError> {
        if message_id.is_none() == prepared_button_id.is_none() {
            return Err(ClientError::InvalidArgument(
                "Pass either message_id or prepared_button_id",
            ));
        }
        let peer = self.resolve_peer(chat).await?;
        let mut requested_peers = Vec::with_capacity(peers.len());
        for p in peers {
            requested_peers.push(self.resolve_peer(p).await?);
        }
        self.invoke(&functions::messages::SendBotRequestedPeer {
            peer,
            msg_id: message_id,
            webapp_req_id: prepared_button_id.map(str::to_string),
            button_id,
            requested_peers,
        })
        .await?;
        Ok(true)
    }

    /// Shares a chat with a bot through a button asking for one, of a bot's
    /// message (`message_id`) or prepared by the bot for a Mini App
    /// (`prepared_button_id`): exactly one of them (pyrofork
    /// `share_chat_with_bot`).
    pub async fn share_chat_with_bot(
        &self,
        chat: impl Into<PeerRef>,
        button_id: i32,
        shared_chat: impl Into<PeerRef>,
        message_id: Option<i32>,
        prepared_button_id: Option<&str>,
    ) -> Result<bool, ClientError> {
        self.send_bot_requested_peers(
            chat.into(),
            button_id,
            vec![shared_chat.into()],
            message_id,
            prepared_button_id,
        )
        .await
    }

    /// Shares users with a bot through a button asking for them, as
    /// [`Client::share_chat_with_bot`] (pyrofork `share_users_with_bot`).
    pub async fn share_users_with_bot<P: Into<PeerRef>>(
        &self,
        chat: impl Into<PeerRef>,
        button_id: i32,
        user_ids: impl IntoIterator<Item = P>,
        message_id: Option<i32>,
        prepared_button_id: Option<&str>,
    ) -> Result<bool, ClientError> {
        let users = user_ids.into_iter().map(Into::into).collect();
        self.send_bot_requested_peers(
            chat.into(),
            button_id,
            users,
            message_id,
            prepared_button_id,
        )
        .await
    }

    /// What a collectible username, or else phone number, was bought for
    /// (pyrofork `get_collectible_item_info`); neither is
    /// `InvalidArgument`, as pyrofork's ValueError.
    pub async fn get_collectible_item_info(
        &self,
        username: Option<&str>,
        phone_number: Option<&str>,
    ) -> Result<CollectibleItemInfo, ClientError> {
        let collectible = match (
            username.filter(|v| !v.is_empty()),
            phone_number.filter(|v| !v.is_empty()),
        ) {
            (Some(username), _) => types::InputCollectibleUsername {
                username: username.to_string(),
            }
            .into(),
            (None, Some(phone)) => types::InputCollectiblePhone {
                phone: phone.to_string(),
            }
            .into(),
            (None, None) => {
                return Err(ClientError::InvalidArgument(
                    "No argument supplied. Either pass username OR phone_number",
                ))
            }
        };
        let info = self
            .invoke(&functions::fragment::GetCollectibleInfo { collectible })
            .await?;
        Ok(CollectibleItemInfo::from_raw(&info))
    }

    /// pyrofork `get_login_button_url`: the URL of the login button
    /// `button_id` of a message (read without replies), which is opened as
    /// an ordinary link when the user can't be logged in with it.
    async fn login_button_url(
        &self,
        chat: PeerRef,
        message_id: i32,
        button_id: i32,
    ) -> Result<String, ClientError> {
        let messages = self
            .get_messages(
                chat,
                MessageIds::Ids(vec![message_id]),
                GetMessagesOptions {
                    replies: 0,
                    ..GetMessagesOptions::default()
                },
            )
            .await?;
        let Some(ReplyMarkup::InlineKeyboard(markup)) =
            messages.into_iter().next().and_then(|m| m.reply_markup)
        else {
            return Err(ClientError::InvalidArgument(
                "The message has no inline keyboard.",
            ));
        };
        markup
            .inline_keyboard
            .into_iter()
            .flatten()
            .find_map(|button| match button.action {
                InlineButtonAction::LoginUrl(login) if login.button_id == Some(button_id) => {
                    Some(login.url)
                }
                _ => None,
            })
            .ok_or(ClientError::InvalidArgument(
                "The message has no login button with the given button_id.",
            ))
    }

    /// What to do with the login button `button_id` of a message the user
    /// pressed (pyrofork `get_login_url_info`): a confirmation to ask for,
    /// then [`Client::get_login_url`], or a URL to open. A button that
    /// can't log the user in is an ordinary link to open, as in the
    /// official apps; `URL_EXPIRED` and `URL_INVALID` are errors.
    pub async fn get_login_url_info(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        button_id: i32,
    ) -> Result<LoginUrlInfo, ClientError> {
        let chat = chat.into();
        let url = self
            .login_button_url(chat.clone(), message_id, button_id)
            .await?;
        let peer = self.resolve_peer(chat).await?;
        let request = functions::messages::RequestUrlAuth {
            peer: Some(peer),
            msg_id: Some(message_id),
            button_id: Some(button_id),
            url: None,
            in_app_origin: None,
        };
        url_auth_info(self.invoke(&request).await, url)
    }

    /// The URL that logs the user in on the website of the login button
    /// `button_id` of a message, `None` when only a notification about the
    /// login has to be shown (pyrofork `get_login_url`; see
    /// [`Client::get_login_url_info`] first). On an error the button is
    /// an ordinary link.
    pub async fn get_login_url(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        button_id: i32,
        allow_write_access: bool,
        allow_phone_number_access: bool,
    ) -> Result<Option<String>, ClientError> {
        let chat = chat.into();
        let url = self
            .login_button_url(chat.clone(), message_id, button_id)
            .await?;
        let peer = self.resolve_peer(chat).await?;
        let result = self
            .invoke(&functions::messages::AcceptUrlAuth {
                write_allowed: allow_write_access,
                share_phone_number: allow_phone_number_access,
                peer: Some(peer),
                msg_id: Some(message_id),
                button_id: Some(button_id),
                url: None,
                match_code: None,
                tonconnect_session: None,
            })
            .await?;
        accepted_url(result, url)
    }

    /// Saves an inline message for a Mini App of the bot to send for
    /// `user`, to chats of the allowed types: at least one, else
    /// `InvalidArgument` (pyrofork `save_prepared_inline_message`).
    pub async fn save_prepared_inline_message(
        &self,
        user: impl Into<PeerRef>,
        result: &InlineQueryResult,
        allow_user_chats: bool,
        allow_bot_chats: bool,
        allow_group_chats: bool,
        allow_channel_chats: bool,
    ) -> Result<PreparedInlineMessage, ClientError> {
        let mut peer_types: Vec<enums::InlineQueryPeerType> = Vec::new();
        if allow_user_chats {
            peer_types.push(enums::InlineQueryPeerType::InlineQueryPeerTypePM);
        }
        if allow_bot_chats {
            peer_types.push(enums::InlineQueryPeerType::InlineQueryPeerTypeBotPM);
        }
        if allow_group_chats {
            peer_types.push(enums::InlineQueryPeerType::InlineQueryPeerTypeChat);
            peer_types.push(enums::InlineQueryPeerType::InlineQueryPeerTypeMegagroup);
        }
        if allow_channel_chats {
            peer_types.push(enums::InlineQueryPeerType::InlineQueryPeerTypeBroadcast);
        }
        if peer_types.is_empty() {
            return Err(ClientError::InvalidArgument(
                "At least one type of chat must be allowed",
            ));
        }
        let every = allow_user_chats && allow_bot_chats && allow_group_chats && allow_channel_chats;
        let result = self.inline_result_to_raw(result).await?;
        let user_id = input_bot(self, user.into()).await?;
        let prepared = self
            .invoke(&functions::messages::SavePreparedInlineMessage {
                result,
                user_id,
                peer_types: (!every).then_some(peer_types),
            })
            .await?;
        Ok(PreparedInlineMessage::from_raw(&prepared))
    }

    /// Saves a keyboard button for a Mini App of the bot to show `user`;
    /// its id, for the Mini App (pyrofork `save_prepared_keyboard_button`).
    pub async fn save_prepared_keyboard_button(
        &self,
        user: impl Into<PeerRef>,
        button: &KeyboardButton,
    ) -> Result<String, ClientError> {
        let user_id = input_bot(self, user.into()).await?;
        let enums::bots::RequestedButton::RequestedButton(r) = self
            .invoke(&functions::bots::RequestWebViewButton {
                user_id,
                button: button.to_raw(),
            })
            .await?;
        Ok(r.webapp_req_id)
    }

    /// The keyboard button a bot prepared with
    /// [`Client::save_prepared_keyboard_button`] (pyrofork
    /// `get_prepared_keyboard_button`).
    pub async fn get_prepared_keyboard_button(
        &self,
        bot: impl Into<PeerRef>,
        prepared_button_id: &str,
    ) -> Result<KeyboardButton, ClientError> {
        let bot = input_bot(self, bot.into()).await?;
        let button = self
            .invoke(&functions::bots::GetRequestedWebViewButton {
                bot,
                webapp_req_id: prepared_button_id.to_string(),
            })
            .await?;
        Ok(KeyboardButton::from_raw(&button))
    }

    /// Changes the settings of this bot, or of a bot the user owns; what
    /// isn't given stays (pyrofork `set_my_settings`). An unknown
    /// denominator or callback query mode is `InvalidArgument`; with
    /// nothing to change no request is made. The bot comes along in the
    /// answer: it's cached, and is the new [`Client::me`] when it's this
    /// account.
    pub async fn set_my_settings(
        &self,
        options: SetMySettingsOptions,
    ) -> Result<bool, ClientError> {
        let o = options;
        if o.inline_feedback_share_denominator
            .is_some_and(|d| ![0, 1, 10, 100, 1000].contains(&d))
        {
            return Err(ClientError::InvalidArgument(
                "inline_feedback_share_denominator must be one of 0, 1, 10, 100 or 1000",
            ));
        }
        let callback_mode = match o.callback_query_mode.as_deref() {
            None => None,
            Some("default") => Some(String::new()),
            Some(mode @ ("auto" | "inline")) => Some(mode.to_string()),
            Some(_) => {
                return Err(ClientError::InvalidArgument(
                    "callback_query_mode must be one of \"default\", \"auto\" or \"inline\"",
                ))
            }
        };
        let mut request = functions::bots::SetBotSettings {
            bot: None,
            inline_mode: o.supports_inline_queries,
            inline_placeholder: o.inline_query_placeholder,
            inline_geo: o.needs_inline_query_location,
            inline_feedback: o.inline_feedback_share_denominator,
            nochats: o.can_join_groups.map(|can| !can),
            chat_history: o.can_read_all_group_messages,
            business: o.can_connect_to_business,
            can_manage_bots: o.can_manage_bots,
            guestchat: o.supports_guest_queries,
            guard: o.supports_join_request_queries,
            forum_view: o.has_topics_enabled,
            forum_can_manage_topics: o.allows_users_to_create_topics,
            forum_sidebar: o.has_topic_sidebar,
            bot_to_bot_communication_mode: o.can_communicate_with_bots,
            callback_mode,
        };
        if request
            == (functions::bots::SetBotSettings {
                bot: None,
                inline_mode: None,
                inline_placeholder: None,
                inline_geo: None,
                inline_feedback: None,
                nochats: None,
                chat_history: None,
                business: None,
                can_manage_bots: None,
                guestchat: None,
                guard: None,
                forum_view: None,
                forum_can_manage_topics: None,
                forum_sidebar: None,
                bot_to_bot_communication_mode: None,
                callback_mode: None,
            })
        {
            return Ok(true);
        }
        let own = o.bot.is_none();
        if let Some(bot) = o.bot {
            request.bot = Some(input_bot(self, bot).await?);
        }
        let user = self.invoke(&request).await?;
        self.fetch_peers([&user], [])?;
        if let enums::User::User(u) = &user {
            if own && u.is_self {
                self.set_me(User::from_raw(&user));
            }
        }
        Ok(true)
    }
}

/// pyrofork's default `timeout` of `request_callback_answer`.
pub const REQUEST_CALLBACK_ANSWER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// pyrofork's `messages.requestUrlAuth` answer of `get_login_url_info` and
/// `get_external_link_info`: a URL Telegram can't log the user in with
/// (another bad request or forbidden) is opened as an ordinary link.
pub(crate) fn url_auth_info(
    result: Result<enums::UrlAuthResult, ClientError>,
    url: String,
) -> Result<LoginUrlInfo, ClientError> {
    match result {
        Ok(result) => Ok(LoginUrlInfo::from_raw(&result, &url)),
        Err(e)
            if e.rpc()
                .is_some_and(|r| r.id == "URL_EXPIRED" || r.id == "URL_INVALID") =>
        {
            Err(e)
        }
        Err(e) if e.rpc().is_some_and(|r| r.code == 400 || r.code == 403) => {
            Ok(LoginUrlInfo::Open {
                url: Some(url),
                skip_confirmation: false,
            })
        }
        Err(e) => Err(e),
    }
}

/// pyrofork `LoginUrlInfo._parse_url`: the URL to open after
/// `messages.acceptUrlAuth`, as TDLib gives it.
pub(crate) fn accepted_url(
    result: enums::UrlAuthResult,
    url: String,
) -> Result<Option<String>, ClientError> {
    match result {
        enums::UrlAuthResult::UrlAuthResultAccepted(a) => Ok(a.url),
        enums::UrlAuthResult::UrlAuthResultDefault => Ok(Some(url)),
        enums::UrlAuthResult::UrlAuthResultRequest(_) => Err(ClientError::UnexpectedAnswer(
            "Unexpected authorization request received while accepting the authorization",
        )),
    }
}
