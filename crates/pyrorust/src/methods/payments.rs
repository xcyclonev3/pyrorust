//! Telegram Stars, paid reactions, currency rates, boosts, invoices and
//! payment forms (pyrofork `methods/payments`).

use std::sync::LazyLock;

use pyrorust_tl::{enums, functions, types};
use regex::Regex;

use crate::client::random_id;
use crate::file_id::FileType;
use crate::methods::chat_members::{chats_by_id, users_by_id};
use crate::methods::input_media::Target;
use crate::methods::media::{input_media_from_file_id, InputFile};
use crate::parser::ParseMode;
use crate::reply::ReplyParams;
use crate::types::rich_messages::input_user;
use crate::types::{
    ChatBoost, CurrencyExchangeRate, ExtendedMedia, InlineButtonAction, InlineKeyboardButton,
    InlineKeyboardMarkup, InputInvoice, InputMedia, InputStarsTransaction, LabeledPrice, Message,
    MessageEntity, MessageReactions, PaymentForm, ReplyMarkup, StarsStatus,
};
use crate::{Client, ClientError, PeerRef};

/// Options of [`Client::get_stars_transactions`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GetStarsTransactionsOptions {
    /// At most this many (0: Telegram's default).
    pub limit: i32,
    /// The `next_offset` of the page before.
    pub offset: String,
    /// Incoming transactions only.
    pub is_inbound: bool,
    /// Outgoing transactions only.
    pub is_outbound: bool,
    /// Oldest first.
    pub is_ascending: bool,
}

impl Client {
    /// The Stars balance of the account, or of a chat or bot it manages
    /// (pyrofork `get_stars_balance`).
    pub async fn get_stars_balance(&self, chat: Option<PeerRef>) -> Result<i64, ClientError> {
        let peer = match chat {
            None => enums::InputPeer::InputPeerSelf,
            Some(chat) => self.resolve_peer(chat).await?,
        };
        let enums::payments::StarsStatus::StarsStatus(r) = self
            .invoke(&functions::payments::GetStarsStatus { ton: false, peer })
            .await?;
        Ok(crate::types::StarsAmount::from_raw(&r.balance).amount())
    }

    /// The Stars and transactions of the account (`PeerRef::Me`), or of a
    /// chat or bot it manages (pyrofork `get_stars_transactions`).
    pub async fn get_stars_transactions(
        &self,
        chat: impl Into<PeerRef>,
        options: GetStarsTransactionsOptions,
    ) -> Result<StarsStatus, ClientError> {
        let answer = self
            .invoke(&functions::payments::GetStarsTransactions {
                inbound: options.is_inbound,
                outbound: options.is_outbound,
                ascending: options.is_ascending,
                ton: false,
                subscription_id: None,
                peer: self.resolve_peer(chat).await?,
                offset: options.offset,
                limit: options.limit,
            })
            .await?;
        Ok(StarsStatus::from_raw(&answer))
    }

    /// Transactions by id (pyrofork `get_stars_transactions_by_id`).
    pub async fn get_stars_transactions_by_id(
        &self,
        transactions: &[InputStarsTransaction],
        chat: impl Into<PeerRef>,
    ) -> Result<StarsStatus, ClientError> {
        let answer = self
            .invoke(&functions::payments::GetStarsTransactionsByID {
                ton: false,
                peer: self.resolve_peer(chat).await?,
                id: transactions
                    .iter()
                    .map(InputStarsTransaction::to_raw)
                    .collect(),
            })
            .await?;
        Ok(StarsStatus::from_raw(&answer))
    }

    /// Refunds a Stars payment to a user (bots; pyrofork
    /// `refund_star_payment`): `true`.
    pub async fn refund_star_payment(
        &self,
        user: impl Into<PeerRef>,
        telegram_payment_charge_id: &str,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::payments::RefundStarsCharge {
            user_id: input_user(self.resolve_peer(user).await?)?,
            charge_id: telegram_payment_charge_id.to_string(),
        })
        .await?;
        Ok(true)
    }

    /// Cancels, or restores, a user's Stars subscription to the bot
    /// (pyrofork `edit_user_star_subscription`).
    pub async fn edit_user_star_subscription(
        &self,
        user: impl Into<PeerRef>,
        telegram_payment_charge_id: &str,
        is_canceled: bool,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::payments::BotCancelStarsSubscription {
            restore: !is_canceled,
            user_id: input_user(self.resolve_peer(user).await?)?,
            charge_id: telegram_payment_charge_id.to_string(),
        })
        .await
    }

    /// Sends Stars to a message as a paid reaction (pyrofork
    /// `send_paid_reaction`): the message's reactions from the answer's
    /// updateMessageReactions, `None` without one. `anonymous`: `Some(true)`
    /// hides the sender, `Some(false)` shows it, `None` keeps the default.
    pub async fn send_paid_reaction(
        &self,
        chat: impl Into<PeerRef>,
        message_id: i32,
        amount: i32,
        anonymous: Option<bool>,
    ) -> Result<Option<MessageReactions>, ClientError> {
        let answer = self
            .invoke(&functions::messages::SendPaidReaction {
                peer: self.resolve_peer(chat).await?,
                msg_id: message_id,
                count: amount,
                random_id: random_id(),
                private: anonymous.map(|anonymous| {
                    if anonymous {
                        enums::PaidReactionPrivacy::PaidReactionPrivacyAnonymous
                    } else {
                        enums::PaidReactionPrivacy::PaidReactionPrivacyDefault
                    }
                }),
            })
            .await?;
        let (updates, users, chats) = match answer {
            enums::Updates::Updates(u) => (u.updates, u.users, u.chats),
            enums::Updates::UpdatesCombined(u) => (u.updates, u.users, u.chats),
            _ => (Vec::new(), Vec::new(), Vec::new()),
        };
        let (users, chats) = (users_by_id(users), chats_by_id(chats));
        Ok(updates.iter().find_map(|u| match u {
            enums::Update::UpdateMessageReactions(u) => {
                Some(MessageReactions::from_raw(&u.reactions, &users, &chats))
            }
            _ => None,
        }))
    }

    /// The exchange rates of the currencies Telegram knows (pyrofork
    /// `get_currency_exchange_rates`).
    pub async fn get_currency_exchange_rates(
        &self,
    ) -> Result<Vec<CurrencyExchangeRate>, ClientError> {
        let enums::payments::CurrencyRates::CurrencyRates(r) = self
            .invoke(&functions::payments::GetCurrencyRates {})
            .await?;
        Ok(r.rates.iter().map(CurrencyExchangeRate::from_raw).collect())
    }

    /// The boosts a user gave a chat (pyrofork `get_user_chat_boosts`).
    pub async fn get_user_chat_boosts(
        &self,
        chat: impl Into<PeerRef>,
        user: impl Into<PeerRef>,
    ) -> Result<Vec<ChatBoost>, ClientError> {
        let enums::premium::BoostsList::BoostsList(r) = self
            .invoke(&functions::premium::GetUserBoosts {
                peer: self.resolve_peer(chat).await?,
                user_id: input_user(self.resolve_peer(user).await?)?,
            })
            .await?;
        let users = users_by_id(r.users);
        Ok(r.boosts
            .iter()
            .filter_map(|b| ChatBoost::from_raw(b, &users))
            .collect())
    }
}

/// Options of [`Client::send_paid_media`], as pyrofork's keyword arguments.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SendPaidMediaOptions {
    /// Send on behalf of the business account of this connection (bots).
    pub business_connection_id: Option<String>,
    /// The caption.
    pub caption: String,
    /// Entities of the caption instead of parsing.
    pub caption_entities: Option<Vec<MessageEntity>>,
    /// How the caption is parsed (the client's default when `None`).
    pub parse_mode: Option<ParseMode>,
    /// Send silently.
    pub disable_notification: bool,
    /// Schedule for this unix time.
    pub schedule_date: Option<i32>,
    /// Protect from forwarding and saving.
    pub protect_content: bool,
    /// Show the caption above the media.
    pub invert_media: bool,
    /// The bot's payload, not shown to the user.
    pub payload: Option<String>,
}

/// Options of [`Client::send_invoice`], as pyrofork's keyword arguments.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SendInvoiceOptions {
    /// The payment provider's token (none for Telegram Stars).
    pub provider: Option<String>,
    /// JSON data for the payment provider (`{}` when `None`).
    pub provider_data: Option<String>,
    /// The bot's own payload, which the payment updates carry (the title
    /// when `None`).
    pub payload: Option<Vec<u8>>,
    /// A photo of the product, by URL.
    pub photo_url: Option<String>,
    /// The photo's size in bytes (0 when `None`).
    pub photo_size: Option<i32>,
    /// The photo's MIME type (`image/jpeg` when `None`).
    pub photo_mime_type: Option<String>,
    /// The deep-link parameter of the invoice.
    pub start_parameter: Option<String>,
    /// Reply to this message.
    pub reply_to_message_id: Option<i32>,
    /// Send in this forum topic / thread.
    pub message_thread_id: Option<i32>,
    /// The quoted part of the replied message.
    pub quote_text: Option<String>,
    /// The entities of the quote, instead of parsing it.
    pub quote_entities: Option<Vec<crate::types::MessageEntity>>,
    /// Pay to go past the broadcast limits.
    pub allow_paid_broadcast: bool,
    /// The effect of the message (private chats).
    pub message_effect_id: Option<i64>,
    /// A keyboard; without a Buy button, a first row with one is added
    /// ("Pay", or "Pay ⭐️" and the total for Stars).
    pub reply_markup: Option<InlineKeyboardMarkup>,
}

/// Options of [`Client::create_invoice_link`], as pyrofork's keyword
/// arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CreateInvoiceLinkOptions {
    /// The payment provider's token (none for Telegram Stars).
    pub provider_token: Option<String>,
    /// The deep-link parameter of the invoice.
    pub start_parameter: Option<String>,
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
    /// Ask for the buyer's name.
    pub need_name: bool,
    /// Ask for the buyer's phone number.
    pub need_phone_number: bool,
    /// Ask for the buyer's email.
    pub need_email: bool,
    /// Ask for a shipping address.
    pub need_shipping_address: bool,
    /// Give the phone number to the provider.
    pub send_phone_number_to_provider: bool,
    /// Give the email to the provider.
    pub send_email_to_provider: bool,
    /// The price depends on the shipping method.
    pub is_flexible: bool,
}

/// pyrofork's invoice link: `t.me/$slug` and its variants (Python's `$`
/// also matches before a last newline).
static INVOICE_LINK: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used)] // a constant pattern
    Regex::new(r"^(?:https?://)?(?:www\.)?(?:t(?:elegram)?\.(?:org|me|dog)/\$)([\w-]+)\n?\z")
        .unwrap()
});

/// The raw invoice of a payment form.
async fn input_invoice(
    client: &Client,
    invoice: InputInvoice,
) -> Result<enums::InputInvoice, ClientError> {
    let empty = match &invoice {
        InputInvoice::Message { message_id, .. } => *message_id == 0,
        InputInvoice::Link(link) => link.is_empty(),
    };
    if empty {
        // pyrofork: a falsy message id or link is none.
        return Err(ClientError::InvalidArgument(
            "You should pass at least one parameter to this method.",
        ));
    }
    Ok(match invoice {
        InputInvoice::Message { chat, message_id } => types::InputInvoiceMessage {
            peer: client.resolve_peer(chat).await?,
            msg_id: message_id,
        }
        .into(),
        InputInvoice::Link(link) => {
            let slug = match INVOICE_LINK.captures(&link) {
                Some(c) => c[1].to_string(),
                None => link,
            };
            types::InputInvoiceSlug { slug }.into()
        }
    })
}

fn raw_invoice(currency: &str, prices: &[LabeledPrice]) -> types::Invoice {
    types::Invoice {
        test: false,
        name_requested: false,
        phone_requested: false,
        email_requested: false,
        shipping_address_requested: false,
        flexible: false,
        phone_to_provider: false,
        email_to_provider: false,
        recurring: false,
        currency: currency.to_string(),
        prices: prices.iter().map(LabeledPrice::to_raw).collect(),
        max_tip_amount: None,
        suggested_tip_amounts: None,
        terms_url: None,
        subscription_period: None,
    }
}

impl Client {
    /// Sends an invoice (bots; pyrofork `send_invoice`): `None` when the
    /// answer carries no message.
    pub async fn send_invoice(
        &self,
        chat: impl Into<PeerRef>,
        title: &str,
        description: &str,
        currency: &str,
        prices: &[LabeledPrice],
        options: SendInvoiceOptions,
    ) -> Result<Option<Message>, ClientError> {
        let mut markup = options.reply_markup;
        if let Some(m) = &mut markup {
            let has_buy = m
                .inline_keyboard
                .iter()
                .flatten()
                .any(|b| b.action == InlineButtonAction::Buy);
            if !has_buy {
                let text = if currency == "XTR" {
                    let total = prices.iter().fold(0i64, |t, p| t.wrapping_add(p.amount));
                    format!("Pay ⭐️{total}")
                } else {
                    "Pay".to_string()
                };
                m.inline_keyboard.insert(
                    0,
                    vec![InlineKeyboardButton::new(text, InlineButtonAction::Buy)],
                );
            }
        }
        let chat = chat.into();
        let peer = self.resolve_peer(chat).await?;
        let params = ReplyParams {
            reply_to_message_id: options.reply_to_message_id,
            message_thread_id: options.message_thread_id,
            quote_text: options.quote_text.as_deref(),
            quote_entities: options.quote_entities.as_deref(),
            ..ReplyParams::default()
        };
        let reply_to = self.reply_to(&peer, params).await?;
        let photo = options.photo_url.map(|url| {
            types::InputWebDocument {
                url,
                size: options.photo_size.unwrap_or(0),
                mime_type: options
                    .photo_mime_type
                    .unwrap_or_else(|| "image/jpeg".into()),
                attributes: Vec::new(),
            }
            .into()
        });
        let media = types::InputMediaInvoice {
            title: title.to_string(),
            description: description.to_string(),
            photo,
            invoice: raw_invoice(currency, prices).into(),
            payload: options.payload.unwrap_or_else(|| title.as_bytes().to_vec()),
            provider: options.provider,
            provider_data: data_json(options.provider_data),
            start_param: options.start_parameter,
            extended_media: None,
        };
        let request = functions::messages::SendMedia {
            silent: false,
            background: false,
            clear_draft: false,
            noforwards: false,
            update_stickersets_order: false,
            invert_media: false,
            allow_paid_floodskip: options.allow_paid_broadcast,
            peer,
            reply_to,
            media: media.into(),
            message: String::new(),
            random_id: random_id(),
            reply_markup: self
                .reply_markup_to_raw(markup.map(ReplyMarkup::InlineKeyboard).as_ref())
                .await?,
            entities: None,
            schedule_date: None,
            schedule_repeat_period: None,
            send_as: None,
            quick_reply_shortcut: None,
            effect: options.message_effect_id,
            allow_paid_stars: None,
            suggested_post: None,
        };
        let answer = self.invoke(&request).await?;
        self.message_from_updates(&answer, false).await
    }

    /// A link to an invoice (bots; pyrofork `create_invoice_link`). A photo
    /// without its size, width and height is
    /// [`ClientError::InvalidArgument`] (pyrofork can't write it).
    pub async fn create_invoice_link(
        &self,
        title: &str,
        description: &str,
        payload: impl Into<Vec<u8>>,
        currency: &str,
        prices: &[LabeledPrice],
        options: CreateInvoiceLinkOptions,
    ) -> Result<String, ClientError> {
        let photo = match options.photo_url {
            None => None,
            Some(url) => {
                let (Some(size), Some(w), Some(h)) = (
                    options.photo_size,
                    options.photo_width,
                    options.photo_height,
                ) else {
                    return Err(ClientError::InvalidArgument(
                        "an invoice photo needs its size, width and height",
                    ));
                };
                Some(
                    types::InputWebDocument {
                        url,
                        size,
                        mime_type: "image/jpg".into(),
                        attributes: vec![types::DocumentAttributeImageSize { w, h }.into()],
                    }
                    .into(),
                )
            }
        };
        let invoice = types::Invoice {
            test: self.inner.config.test_mode,
            name_requested: options.need_name,
            phone_requested: options.need_phone_number,
            email_requested: options.need_email,
            shipping_address_requested: options.need_shipping_address,
            flexible: options.is_flexible,
            phone_to_provider: options.send_phone_number_to_provider,
            email_to_provider: options.send_email_to_provider,
            ..raw_invoice(currency, prices)
        };
        let media = types::InputMediaInvoice {
            title: title.to_string(),
            description: description.to_string(),
            photo,
            invoice: invoice.into(),
            payload: payload.into(),
            provider: options.provider_token,
            provider_data: data_json(options.provider_data),
            start_param: options.start_parameter,
            extended_media: None,
        };
        let enums::payments::ExportedInvoice::ExportedInvoice(r) = self
            .invoke(&functions::payments::ExportInvoice {
                invoice_media: media.into(),
            })
            .await?;
        Ok(r.url)
    }

    /// The payment form of an invoice message or link (pyrofork
    /// `get_payment_form`).
    pub async fn get_payment_form(
        &self,
        invoice: InputInvoice,
    ) -> Result<PaymentForm, ClientError> {
        let invoice = input_invoice(self, invoice).await?;
        let form = self
            .invoke(&functions::payments::GetPaymentForm {
                invoice,
                theme_params: None,
            })
            .await?;
        Ok(PaymentForm::from_raw(&form))
    }

    /// Pays an invoice with Stars (pyrofork `send_payment_form`): its
    /// form is read first. The photos and videos the payment unlocked,
    /// from the first update that carries them; `None` without one, or
    /// when the payment needs a verification.
    pub async fn send_payment_form(
        &self,
        invoice: InputInvoice,
    ) -> Result<Option<Vec<ExtendedMedia>>, ClientError> {
        let raw = input_invoice(self, invoice.clone()).await?;
        let form = self.get_payment_form(invoice).await?;
        let answer = self
            .invoke(&functions::payments::SendStarsForm {
                form_id: form.id,
                invoice: raw,
            })
            .await?;
        let enums::payments::PaymentResult::PaymentResult(result) = answer else {
            return Ok(None);
        };
        let updates = match &result.updates {
            enums::Updates::Updates(u) => &u.updates,
            enums::Updates::UpdatesCombined(u) => &u.updates,
            _ => return Ok(None),
        };
        Ok(updates.iter().find_map(|u| match u {
            enums::Update::UpdateMessageExtendedMedia(e) => Some(
                e.extended_media
                    .iter()
                    .filter_map(|m| match m {
                        enums::MessageExtendedMedia::MessageExtendedMedia(m) => {
                            ExtendedMedia::from_bought(&m.media)
                        }
                        enums::MessageExtendedMedia::MessageExtendedMediaPreview(_) => None,
                    })
                    .collect(),
            ),
            _ => None,
        }))
    }

    /// Sends photos, videos and animations paid with Stars (pyrofork
    /// `send_paid_media`): the messages sent, parsed without further
    /// requests. Audios and documents are `InvalidArgument` (pyrofork's
    /// ValueError), and so is a file id of another type (animations are
    /// sent by video file ids, as pyrofork). As pyrofork, a file id is sent
    /// without its spoiler.
    pub async fn send_paid_media(
        &self,
        chat: impl Into<PeerRef>,
        stars_amount: i64,
        media: Vec<InputMedia>,
        options: SendPaidMediaOptions,
    ) -> Result<Vec<Message>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let business = options.business_connection_id.as_deref();
        let mut extended_media = Vec::with_capacity(media.len());
        for item in &media {
            let input = match (item, item.media()) {
                (InputMedia::Audio(_) | InputMedia::Document(_), _) => {
                    return Err(ClientError::InvalidArgument(
                        "audios and documents are not supported by send_paid_media",
                    ))
                }
                // pyrofork sends a file id without its spoiler.
                (InputMedia::Photo(p), InputFile::FileId(id)) => {
                    let media = input_media_from_file_id(id, Some(FileType::Photo), false, None)?;
                    match &p.live_video {
                        Some(video) => {
                            self.add_live_photo_video(&peer, media, video, business)
                                .await?
                        }
                        None => media,
                    }
                }
                (_, InputFile::FileId(id)) => {
                    input_media_from_file_id(id, Some(FileType::Video), false, None)?
                }
                _ => {
                    self.raw_input_media(&peer, item, Target::Album, None, None, business)
                        .await?
                }
            };
            extended_media.push(input);
        }
        let (message, entities) = self.parse_caption(
            &options.caption,
            options.parse_mode,
            options.caption_entities.as_deref(),
        )?;
        let request = functions::messages::SendMedia {
            silent: options.disable_notification,
            background: false,
            clear_draft: false,
            noforwards: options.protect_content,
            update_stickersets_order: false,
            invert_media: options.invert_media,
            allow_paid_floodskip: false,
            peer,
            reply_to: None,
            media: types::InputMediaPaidMedia {
                stars_amount,
                extended_media,
                payload: options.payload,
            }
            .into(),
            message,
            random_id: random_id(),
            reply_markup: None,
            entities,
            schedule_date: options.schedule_date,
            schedule_repeat_period: None,
            send_as: None,
            quick_reply_shortcut: None,
            effect: None,
            allow_paid_stars: None,
            suggested_post: None,
        };
        // pyrofork waits out flood waits below a minute, except through a
        // business connection.
        let answer = self
            .invoke_through(business, &request, business.is_none().then_some(60))
            .await?;
        self.parse_new_messages(answer).await
    }
}

pub(crate) fn data_json(data: Option<String>) -> enums::DataJSON {
    types::DataJSON {
        data: data
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| "{}".into()),
    }
    .into()
}
