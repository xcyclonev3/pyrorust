//! Gift resale and crafting, Premium gift codes and Premium gifts paid with
//! Stars (pyrofork `methods/payments`).

use std::sync::LazyLock;

use pyrorust_tl::{enums, functions, types};
use regex::Regex;

use crate::methods::chat_members::{chats_by_id, users_by_id};
use crate::methods::gifts::UPGRADED_GIFT_RE;
use crate::parser::ParseMode;
use crate::types::rich_messages::input_user;
use crate::types::{
    CheckedGiftCode, CraftGiftResult, Gift, GiftForResaleOrder, Message, MessageEntity,
    UpgradedGiftAttributeId,
};
use crate::utils::python_int;
use crate::{Client, ClientError, PeerRef, SendOptions};

/// pyrofork's gift code link: `t.me/giftcode/slug` and its variants.
static GIFT_CODE_RE: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used)] // a constant pattern
    Regex::new(
        r"^(?:https?://)?(?:www\.)?(?:t(?:elegram)?\.(?:org|me|dog)/(?:giftcode/|\+))([\w-]+)\n?\z",
    )
    .unwrap()
});

/// set_gift_resale_price's owned gift id of a chat: a negative chat id only.
static CHAT_GIFT_RE: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used)] // a constant pattern
    Regex::new(r"^(-\d+)_(\d+)\n?\z").unwrap()
});

/// craft_gift's owned gift id of a chat.
static CRAFT_GIFT_RE: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used)] // a constant pattern
    Regex::new(r"^(-?\d+)_(\d+)\n?\z").unwrap()
});

fn invalid(message: &'static str) -> ClientError {
    ClientError::InvalidArgument(message)
}

/// Options of [`Client::search_gifts_for_resale`], as pyrofork's keyword
/// arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchGiftsForResaleOptions {
    /// The order.
    pub order: GiftForResaleOrder,
    /// Only gifts with these attributes.
    pub attributes: Vec<UpgradedGiftAttributeId>,
    /// At most this many (0: all; pyrofork takes the absolute value).
    pub limit: i32,
    /// The `next_offset` to start from.
    pub offset: String,
    /// Only gifts that can be used for crafting.
    pub for_crafting: bool,
    /// Only gifts sold for Stars.
    pub for_stars: bool,
}

/// Options of [`Client::send_resold_gift`] and
/// [`Client::gift_premium_subscription`]: the message sent with the gift.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GiftTextOptions {
    /// The message.
    pub text: Option<String>,
    /// How to parse it (the client's default without one).
    pub parse_mode: Option<ParseMode>,
    /// Its entities, instead of parsing it.
    pub entities: Option<Vec<MessageEntity>>,
}

/// The entities a Premium gift's message keeps (pyrofork
/// `GIFT_TEXT_ENTITIES`).
fn gift_text_entity(entity: &enums::MessageEntity) -> bool {
    use enums::MessageEntity as E;
    matches!(
        entity,
        E::MessageEntityBold(_)
            | E::MessageEntityItalic(_)
            | E::MessageEntityUnderline(_)
            | E::MessageEntityStrike(_)
            | E::MessageEntitySpoiler(_)
            | E::MessageEntityCustomEmoji(_)
            | E::MessageEntityFormattedDate(_)
    )
}

/// Pages of at most 100 of a gift list, until `limit` (0: all) or the
/// last page (pyrofork's loop of the gift generators).
async fn pages<F, Fut>(limit: i32, offset: String, mut page: F) -> Result<Vec<Gift>, ClientError>
where
    F: FnMut(String, i32) -> Fut,
    Fut: std::future::Future<Output = Result<(Vec<Gift>, Option<String>), ClientError>>,
{
    let total = match limit.unsigned_abs() {
        0 => i32::MAX as usize,
        n => n as usize,
    };
    let size = total.min(100) as i32;
    let mut offset = offset;
    let mut out = Vec::new();
    loop {
        let (gifts, next) = page(offset, size).await?;
        if gifts.is_empty() {
            return Ok(out);
        }
        for gift in gifts {
            out.push(gift);
            if out.len() >= total {
                return Ok(out);
            }
        }
        match next {
            Some(next) if !next.is_empty() => offset = next,
            _ => return Ok(out),
        }
    }
}

impl Client {
    /// The text of a gift's message, `None` when there is no text.
    fn gift_text(
        &self,
        options: GiftTextOptions,
    ) -> Result<Option<(String, Vec<enums::MessageEntity>)>, ClientError> {
        let Some(text) = options.text.filter(|t| !t.is_empty()) else {
            return Ok(None);
        };
        let (text, entities) = self.parse_text(
            &text,
            &SendOptions {
                parse_mode: options.parse_mode,
                entities: options.entities,
                ..SendOptions::default()
            },
        )?;
        Ok(Some((text, entities.unwrap_or_default())))
    }

    /// The upgraded gifts for sale of a gift (pyrofork
    /// `search_gifts_for_resale`, its generator collected, as D70).
    pub async fn search_gifts_for_resale(
        &self,
        gift_id: i64,
        options: SearchGiftsForResaleOptions,
    ) -> Result<Vec<Gift>, ClientError> {
        let attributes = (!options.attributes.is_empty()).then(|| {
            options
                .attributes
                .iter()
                .map(|a| a.to_raw())
                .collect::<Vec<_>>()
        });
        pages(options.limit, options.offset, |offset, limit| {
            let request = functions::payments::GetResaleStarGifts {
                sort_by_price: options.order == GiftForResaleOrder::Price,
                sort_by_num: options.order == GiftForResaleOrder::Number,
                for_craft: options.for_crafting,
                stars_only: options.for_stars,
                ton_only: false,
                fragment_only: false,
                attributes_hash: None,
                gift_id,
                attributes: attributes.clone(),
                offset,
                limit,
            };
            async move {
                let enums::payments::ResaleStarGifts::ResaleStarGifts(r) =
                    self.invoke_with_sleep_threshold(&request, 60).await?;
                let users = users_by_id(r.users);
                let chats = chats_by_id(r.chats);
                let mut gifts: Vec<Gift> = r
                    .gifts
                    .iter()
                    .map(|g| Gift::from_raw(g, &users, &chats))
                    .collect();
                self.name_gifts(&mut gifts).await;
                Ok((gifts, r.next_offset))
            }
        })
        .await
    }

    /// Buys an upgraded gift for sale for a user or a channel (pyrofork
    /// `send_resold_gift`): the message of the gift, when the answer has
    /// one. The giver's name is shown unless `is_private`.
    pub async fn send_resold_gift(
        &self,
        gift_link: &str,
        new_owner: impl Into<PeerRef>,
        is_private: bool,
        options: GiftTextOptions,
    ) -> Result<Option<Message>, ClientError> {
        let slug = UPGRADED_GIFT_RE
            .captures(gift_link)
            .ok_or_else(|| invalid("Invalid gift link provided."))?[1]
            .to_string();
        let peer = self.resolve_peer(new_owner).await?;
        let message = self
            .gift_text(options)?
            .map(|(text, entities)| types::TextWithEntities { text, entities }.into());
        let invoice: enums::InputInvoice = types::InputInvoiceStarGiftResale {
            ton: false,
            show_name: !is_private,
            slug,
            to_id: peer,
            message,
        }
        .into();
        let answer = self.pay_with_stars(invoice).await?;
        match answer {
            enums::payments::PaymentResult::PaymentResult(r) => {
                self.message_from_updates(&r.updates, false).await
            }
            enums::payments::PaymentResult::PaymentVerificationNeeded(_) => Ok(None),
        }
    }

    /// Puts a received upgraded gift up for sale, or takes it off with 0
    /// (pyrofork `set_gift_resale_price`): the id is `<negative chat
    /// id>_<saved id>`, a gift link or a message id (read as Python's
    /// `int`).
    pub async fn set_gift_resale_price(
        &self,
        owned_gift_id: &str,
        resale_star_count: i64,
    ) -> Result<bool, ClientError> {
        let stargift: enums::InputSavedStarGift =
            if let Some(c) = CHAT_GIFT_RE.captures(owned_gift_id) {
                types::InputSavedStarGiftChat {
                    peer: self.resolve_peer(chat_id(&c[1])?).await?,
                    saved_id: c[2].parse().map_err(|_| invalid("invalid saved gift id"))?,
                }
                .into()
            } else if let Some(c) = UPGRADED_GIFT_RE.captures(owned_gift_id) {
                types::InputSavedStarGiftSlug {
                    slug: c[1].to_string(),
                }
                .into()
            } else {
                types::InputSavedStarGiftUser {
                    msg_id: message_id(owned_gift_id)?,
                }
                .into()
            };
        self.invoke(&functions::payments::UpdateStarGiftPrice {
            stargift,
            // pyrofork (as TDLib): Stars, no nanos.
            resell_amount: types::StarsAmount {
                amount: resale_star_count,
                nanos: 0,
            }
            .into(),
        })
        .await?;
        Ok(true)
    }

    /// The received gifts that can be used to craft a gift (pyrofork
    /// `get_gifts_for_crafting`, its generator collected, as D70).
    pub async fn get_gifts_for_crafting(
        &self,
        gift_id: i64,
        limit: i32,
        offset: String,
    ) -> Result<Vec<Gift>, ClientError> {
        pages(limit, offset, |offset, limit| async move {
            let enums::payments::SavedStarGifts::SavedStarGifts(r) = self
                .invoke_with_sleep_threshold(
                    &functions::payments::GetCraftStarGifts {
                        gift_id,
                        offset,
                        limit,
                    },
                    60,
                )
                .await?;
            let users = users_by_id(r.users);
            let chats = chats_by_id(r.chats);
            let mut gifts: Vec<Gift> = r
                .gifts
                .iter()
                .map(|enums::SavedStarGift::SavedStarGift(g)| Gift::from_saved(g, &users, &chats))
                .collect();
            self.name_gifts(&mut gifts).await;
            Ok((gifts, r.next_offset))
        })
        .await
    }

    /// pyrofork `_get_input_saved_star_gift` (of craft_gift and
    /// delete_business_account_gift): `-?<chat id>_<saved id>`, an upgraded
    /// gift's link, or a message id read as Python's `int`.
    pub(crate) async fn input_saved_star_gift(
        &self,
        id: &str,
    ) -> Result<enums::InputSavedStarGift, ClientError> {
        Ok(if let Some(c) = CRAFT_GIFT_RE.captures(id) {
            types::InputSavedStarGiftChat {
                peer: self.resolve_peer(chat_id(&c[1])?).await?,
                saved_id: c[2].parse().map_err(|_| invalid("invalid saved gift id"))?,
            }
            .into()
        } else if let Some(c) = UPGRADED_GIFT_RE.captures(id) {
            types::InputSavedStarGiftSlug {
                slug: c[1].to_string(),
            }
            .into()
        } else {
            types::InputSavedStarGiftUser {
                msg_id: message_id(id)?,
            }
            .into()
        })
    }

    /// Crafts a new gift from received upgraded gifts (pyrofork
    /// `craft_gift`): the ids are `<chat id>_<saved id>`, gift links or
    /// message ids (read as Python's `int`). The errors TDLib takes as
    /// results are results; `None` when the answer tells nothing.
    pub async fn craft_gift(
        &self,
        owned_gift_ids: &[&str],
    ) -> Result<Option<CraftGiftResult>, ClientError> {
        let mut stargift = Vec::with_capacity(owned_gift_ids.len());
        for id in owned_gift_ids {
            stargift.push(self.input_saved_star_gift(id).await?);
        }
        match self
            .invoke(&functions::payments::CraftStarGift { stargift })
            .await
        {
            Ok(updates) => {
                let mut result = CraftGiftResult::from_updates(&updates);
                if let Some(gift) = result.as_mut().and_then(|r| r.gift.as_mut()) {
                    self.name_gift(gift).await;
                }
                Ok(result)
            }
            Err(e) => match e.rpc().and_then(CraftGiftResult::from_error) {
                Some(result) => Ok(Some(result)),
                None => Err(e),
            },
        }
    }

    /// What a Premium gift code gives (pyrofork `check_gift_code`), by link
    /// or code.
    pub async fn check_gift_code(&self, link: &str) -> Result<CheckedGiftCode, ClientError> {
        let enums::payments::CheckedGiftCode::CheckedGiftCode(r) = self
            .invoke(&functions::payments::CheckGiftCode {
                slug: gift_code_slug(link),
            })
            .await?;
        let users = users_by_id(r.users.clone());
        let chats = chats_by_id(r.chats.clone());
        Ok(CheckedGiftCode::from_raw(&r, &users, &chats))
    }

    /// Uses a Premium gift code (pyrofork `apply_gift_code`), by link or
    /// code.
    pub async fn apply_gift_code(&self, link: &str) -> Result<bool, ClientError> {
        self.invoke(&functions::payments::ApplyGiftCode {
            slug: gift_code_slug(link),
        })
        .await?;
        Ok(true)
    }

    /// Gives Premium to a user, paid with Stars (pyrofork
    /// `gift_premium_subscription`): only when Telegram's price is
    /// `star_count`, else `InvalidArgument` (pyrofork's ValueError).
    pub async fn gift_premium_subscription(
        &self,
        user: impl Into<PeerRef>,
        month_count: i32,
        star_count: i64,
        options: GiftTextOptions,
    ) -> Result<bool, ClientError> {
        if month_count <= 0 {
            return Err(invalid("month_count must be positive"));
        }
        if star_count <= 0 {
            return Err(invalid("star_count must be positive"));
        }
        let message = self
            .gift_text(options)?
            .filter(|(text, _)| !text.is_empty())
            .map(|(text, entities)| {
                types::TextWithEntities {
                    text,
                    entities: entities.into_iter().filter(gift_text_entity).collect(),
                }
                .into()
            });
        let user_id = input_user(self.resolve_peer(user).await?)?;
        let invoice: enums::InputInvoice = types::InputInvoicePremiumGiftStars {
            user_id,
            months: month_count,
            message,
        }
        .into();
        let form = self
            .invoke(&functions::payments::GetPaymentForm {
                invoice: invoice.clone(),
                theme_params: None,
            })
            .await?;
        let (form_id, raw) = match &form {
            enums::payments::PaymentForm::PaymentFormStars(f) => (f.form_id, &f.invoice),
            enums::payments::PaymentForm::PaymentFormStarGift(f) => (f.form_id, &f.invoice),
            enums::payments::PaymentForm::PaymentForm(_) => {
                return Err(invalid(
                    "The Telegram Premium subscription can't be paid in Telegram Stars",
                ))
            }
        };
        let enums::Invoice::Invoice(raw) = raw;
        if raw.currency != "XTR" {
            return Err(invalid(
                "The Telegram Premium subscription can't be paid in Telegram Stars",
            ));
        }
        let price = raw
            .prices
            .iter()
            .map(|enums::LabeledPrice::LabeledPrice(p)| p.amount)
            .fold(0i64, i64::wrapping_add);
        if price != star_count {
            return Err(invalid(
                "The Telegram Premium subscription costs another price in Telegram Stars",
            ));
        }
        self.invoke(&functions::payments::SendStarsForm { form_id, invoice })
            .await?;
        Ok(true)
    }
}

/// A chat id of an owned gift id (pyrofork resolves its digits).
fn chat_id(text: &str) -> Result<i64, ClientError> {
    text.parse().map_err(|_| invalid("invalid chat id"))
}

/// A message id read as Python's `int`, in the int32 range.
fn message_id(text: &str) -> Result<i32, ClientError> {
    let id = python_int(text).ok_or_else(|| invalid("invalid literal for int()"))?;
    i32::try_from(id).map_err(|_| invalid("a message id out of range"))
}

fn gift_code_slug(link: &str) -> String {
    match GIFT_CODE_RE.captures(link) {
        Some(c) => c[1].to_string(),
        None => link.to_string(),
    }
}
