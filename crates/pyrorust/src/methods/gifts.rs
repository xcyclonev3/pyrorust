//! Star gifts: the gifts for sale, sending, the gifts of a chat and what
//! their owner does with them (pyrofork `methods/payments`).

use std::sync::LazyLock;

use pyrorust_errors::RpcErrorKind;
use pyrorust_tl::{enums, functions, types};
use regex::Regex;

use crate::methods::chat_members::{chats_by_id, users_by_id};
use crate::parser::ParseMode;
use crate::types::{Gift, MessageEntity};
use crate::utils::python_int;
use crate::{Client, ClientError, PeerRef, SendOptions};

/// pyrofork's `Client.UPGRADED_GIFT_RE`: `t.me/nft/slug` and its variants
/// (Python's `$` also matches before a last newline).
pub(crate) static UPGRADED_GIFT_RE: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used)] // a constant pattern
    Regex::new(
        r"^(?:https?://)?(?:www\.)?(?:t(?:elegram)?\.(?:org|me|dog)/(?:nft/|\+))([\w-]+)\n?\z",
    )
    .unwrap()
});

/// pyrofork's owned gift id of a chat: `<chat id>_<saved id>`.
static SAVED_GIFT_RE: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used)] // a constant pattern
    Regex::new(r"^(\d+)_(\d+)\n?\z").unwrap()
});

fn invalid(message: &'static str) -> ClientError {
    ClientError::InvalidArgument(message)
}

/// The filters of [`Client::get_chat_gifts`] and
/// [`Client::get_chat_gifts_count`], as pyrofork's keyword arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatGiftsFilter {
    /// Leave out the gifts not shown on the profile.
    pub exclude_unsaved: bool,
    /// Leave out the gifts shown on the profile.
    pub exclude_saved: bool,
    /// Leave out the unlimited gifts.
    pub exclude_unlimited: bool,
    /// Leave out the limited gifts (upgradable or not).
    pub exclude_limited: bool,
    /// Leave out the upgraded gifts.
    pub exclude_upgraded: bool,
    /// Leave out the limited gifts that can be upgraded.
    pub exclude_upgradable: bool,
    /// Leave out the limited gifts that can't be upgraded.
    pub exclude_unupgradable: bool,
}

impl ChatGiftsFilter {
    pub(crate) fn request(
        &self,
        peer: enums::InputPeer,
        offset: String,
        limit: i32,
    ) -> functions::payments::GetSavedStarGifts {
        functions::payments::GetSavedStarGifts {
            exclude_unsaved: self.exclude_unsaved,
            exclude_saved: self.exclude_saved,
            exclude_unlimited: self.exclude_unlimited,
            exclude_unique: self.exclude_upgraded,
            sort_by_value: false,
            // pyrofork: limited gifts are the upgradable and the unupgradable ones.
            exclude_upgradable: self.exclude_upgradable || self.exclude_limited,
            exclude_unupgradable: self.exclude_unupgradable || self.exclude_limited,
            peer_color_available: false,
            exclude_hosted: false,
            peer,
            collection_id: None,
            offset,
            limit,
        }
    }
}

/// Options of [`Client::get_chat_gifts`], as pyrofork's keyword arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GetChatGiftsOptions {
    /// Which gifts.
    pub filter: ChatGiftsFilter,
    /// The most valuable first.
    pub sort_by_value: bool,
    /// At most this many (0: all; pyrofork takes the absolute value).
    pub limit: i32,
    /// The `next_offset` to start from.
    pub offset: String,
}

/// Options of [`Client::send_gift`], as pyrofork's keyword arguments.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SendGiftOptions {
    /// A message sent with the gift.
    pub text: Option<String>,
    /// How to parse it (the client's default without one).
    pub parse_mode: Option<ParseMode>,
    /// Its entities, instead of parsing it.
    pub entities: Option<Vec<MessageEntity>>,
    /// Hide the giver's name.
    pub hide_my_name: bool,
    /// Pay for the gift's upgrade too.
    pub pay_for_upgrade: bool,
}

fn saved_gift_of_message(message_id: i32) -> enums::InputSavedStarGift {
    types::InputSavedStarGiftUser { msg_id: message_id }.into()
}

impl Client {
    /// The gifts for sale (pyrofork `get_available_gifts`).
    pub async fn get_available_gifts(&self) -> Result<Vec<Gift>, ClientError> {
        let answer = self
            .invoke(&functions::payments::GetStarGifts { hash: 0 })
            .await?;
        let enums::payments::StarGifts::StarGifts(r) = answer else {
            return Err(ClientError::UnexpectedAnswer("starGiftsNotModified"));
        };
        let mut gifts: Vec<Gift> = r
            .gifts
            .iter()
            .filter_map(|g| match g {
                enums::StarGift::StarGift(g) => Some(Gift::from_regular(g)),
                enums::StarGift::StarGiftUnique(_) => None,
            })
            .collect();
        self.name_gifts(&mut gifts).await;
        Ok(gifts)
    }

    /// Reads the payment form of a Stars invoice and pays it (pyrofork's
    /// `get_payment_form` + `payments.sendStarsForm` of the gift methods).
    pub(crate) async fn pay_with_stars(
        &self,
        invoice: enums::InputInvoice,
    ) -> Result<enums::payments::PaymentResult, ClientError> {
        let form = self
            .invoke(&functions::payments::GetPaymentForm {
                invoice: invoice.clone(),
                theme_params: None,
            })
            .await?;
        let form_id = match &form {
            enums::payments::PaymentForm::PaymentForm(f) => f.form_id,
            enums::payments::PaymentForm::PaymentFormStars(f) => f.form_id,
            enums::payments::PaymentForm::PaymentFormStarGift(f) => f.form_id,
        };
        self.invoke(&functions::payments::SendStarsForm { form_id, invoice })
            .await
    }

    /// Sends a gift to a user or a channel, paid with Stars (pyrofork
    /// `send_gift`).
    pub async fn send_gift(
        &self,
        chat: impl Into<PeerRef>,
        gift_id: i64,
        options: SendGiftOptions,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let (text, entities) = self.parse_text(
            options.text.as_deref().unwrap_or(""),
            &SendOptions {
                parse_mode: options.parse_mode,
                entities: options.entities,
                ..SendOptions::default()
            },
        )?;
        let message = (!text.is_empty()).then(|| {
            types::TextWithEntities {
                text,
                entities: entities.unwrap_or_default(),
            }
            .into()
        });
        self.pay_with_stars(
            types::InputInvoiceStarGift {
                hide_name: options.hide_my_name,
                include_upgrade: options.pay_for_upgrade,
                peer,
                gift_id,
                message,
            }
            .into(),
        )
        .await?;
        Ok(true)
    }

    /// The gifts a chat received (pyrofork `get_chat_gifts`, its generator
    /// collected, as D70): pages of at most 100.
    pub async fn get_chat_gifts(
        &self,
        chat: impl Into<PeerRef>,
        options: GetChatGiftsOptions,
    ) -> Result<Vec<Gift>, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let total = match options.limit.unsigned_abs() {
            0 => i32::MAX as usize,
            n => n as usize,
        };
        let limit = total.min(100) as i32;
        let mut offset = options.offset;
        let mut out = Vec::new();
        loop {
            let mut request = options.filter.request(peer.clone(), offset, limit);
            request.sort_by_value = options.sort_by_value;
            let enums::payments::SavedStarGifts::SavedStarGifts(r) =
                self.invoke_with_sleep_threshold(&request, 60).await?;
            if r.gifts.is_empty() {
                return Ok(out);
            }
            let next_offset = r.next_offset;
            let users = users_by_id(r.users);
            let chats = chats_by_id(r.chats);
            // pyrofork parses the whole page (reading its sticker set names)
            // before it yields the gifts.
            let mut page: Vec<Gift> = r
                .gifts
                .iter()
                .map(|enums::SavedStarGift::SavedStarGift(g)| Gift::from_saved(g, &users, &chats))
                .collect();
            self.name_gifts(&mut page).await;
            for gift in page {
                out.push(gift);
                if out.len() >= total {
                    return Ok(out);
                }
            }
            match next_offset {
                Some(next) if !next.is_empty() => offset = next,
                _ => return Ok(out),
            }
        }
    }

    /// How many gifts a chat received (pyrofork `get_chat_gifts_count`).
    pub async fn get_chat_gifts_count(
        &self,
        chat: impl Into<PeerRef>,
        filter: ChatGiftsFilter,
    ) -> Result<i32, ClientError> {
        let peer = self.resolve_peer(chat).await?;
        let enums::payments::SavedStarGifts::SavedStarGifts(r) =
            self.invoke(&filter.request(peer, String::new(), 1)).await?;
        Ok(r.count)
    }

    /// Hides a received gift from the profile (pyrofork `hide_gift`).
    pub async fn hide_gift(&self, message_id: i32) -> Result<bool, ClientError> {
        self.invoke(&functions::payments::SaveStarGift {
            unsave: true,
            stargift: saved_gift_of_message(message_id),
        })
        .await
    }

    /// Shows a received gift on the profile (pyrofork `show_gift`).
    pub async fn show_gift(&self, message_id: i32) -> Result<bool, ClientError> {
        self.invoke(&functions::payments::SaveStarGift {
            unsave: false,
            stargift: saved_gift_of_message(message_id),
        })
        .await
    }

    /// Converts a received gift to Stars (pyrofork `convert_gift`).
    pub async fn convert_gift(&self, message_id: i32) -> Result<bool, ClientError> {
        self.invoke(&functions::payments::ConvertStarGift {
            stargift: saved_gift_of_message(message_id),
        })
        .await
    }

    /// Upgrades a received gift (pyrofork `upgrade_gift`): paid with Stars
    /// when Telegram answers PAYMENT_REQUIRED.
    pub async fn upgrade_gift(
        &self,
        message_id: i32,
        keep_details: bool,
    ) -> Result<bool, ClientError> {
        let stargift = saved_gift_of_message(message_id);
        let upgrade = functions::payments::UpgradeStarGift {
            keep_original_details: keep_details,
            stargift: stargift.clone(),
        };
        match self.invoke(&upgrade).await {
            Ok(_) => {}
            Err(e) if payment_required(&e) => {
                self.pay_with_stars(
                    types::InputInvoiceStarGiftUpgrade {
                        keep_original_details: keep_details,
                        stargift,
                    }
                    .into(),
                )
                .await?;
            }
            Err(e) => return Err(e),
        }
        Ok(true)
    }

    /// Gives a received upgraded gift to a user (pyrofork
    /// `transfer_gift`): paid with Stars when Telegram answers
    /// PAYMENT_REQUIRED.
    pub async fn transfer_gift(
        &self,
        message_id: i32,
        to_chat: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        let peer = self.resolve_peer(to_chat).await?;
        if !matches!(
            peer,
            enums::InputPeer::InputPeerUser(_) | enums::InputPeer::InputPeerSelf
        ) {
            return Err(invalid("chat_id must belong to a user."));
        }
        let stargift = saved_gift_of_message(message_id);
        let transfer = functions::payments::TransferStarGift {
            stargift: stargift.clone(),
            to_id: peer.clone(),
        };
        match self.invoke(&transfer).await {
            Ok(_) => {}
            Err(e) if payment_required(&e) => {
                self.pay_with_stars(
                    types::InputInvoiceStarGiftTransfer {
                        stargift,
                        to_id: peer,
                    }
                    .into(),
                )
                .await?;
            }
            Err(e) => return Err(e),
        }
        Ok(true)
    }

    /// pyrofork's owned gift ids: `<chat id>_<saved id>`, an upgraded
    /// gift's link, or a message id (read as Python's `int`).
    async fn owned_gift(&self, id: &str) -> Result<enums::InputSavedStarGift, ClientError> {
        if let Some(c) = SAVED_GIFT_RE.captures(id) {
            let chat = c[1]
                .parse::<i64>()
                .map_err(|_| invalid("invalid chat id"))?;
            let saved_id = c[2]
                .parse::<i64>()
                .map_err(|_| invalid("invalid saved gift id"))?;
            return Ok(types::InputSavedStarGiftChat {
                peer: self.resolve_peer(chat).await?,
                saved_id,
            }
            .into());
        }
        if let Some(c) = UPGRADED_GIFT_RE.captures(id) {
            return Ok(types::InputSavedStarGiftSlug {
                slug: c[1].to_string(),
            }
            .into());
        }
        let message_id = python_int(id).ok_or_else(|| invalid("invalid literal for int()"))?;
        let msg_id = i32::try_from(message_id).map_err(|_| invalid("a message id out of range"))?;
        Ok(saved_gift_of_message(msg_id))
    }

    /// Pins gifts to the top of a chat's gifts (pyrofork
    /// `set_pinned_gifts`); the ids are pyrofork's owned gift ids.
    pub async fn set_pinned_gifts(
        &self,
        owner: impl Into<PeerRef>,
        owned_gift_ids: &[&str],
    ) -> Result<bool, ClientError> {
        let mut stargift = Vec::with_capacity(owned_gift_ids.len());
        for id in owned_gift_ids {
            stargift.push(self.owned_gift(id).await?);
        }
        let peer = self.resolve_peer(owner).await?;
        self.invoke(&functions::payments::ToggleStarGiftsPinnedToTop { peer, stargift })
            .await
    }

    /// An upgraded gift, by link or slug (pyrofork `get_upgraded_gift`;
    /// blanks of the slug are left out).
    pub async fn get_upgraded_gift(&self, link: &str) -> Result<Gift, ClientError> {
        let slug = match UPGRADED_GIFT_RE.captures(link) {
            Some(c) => c[1].to_string(),
            None => link.to_string(),
        };
        let enums::payments::UniqueStarGift::UniqueStarGift(r) = self
            .invoke(&functions::payments::GetUniqueStarGift {
                slug: slug.replace(' ', ""),
            })
            .await?;
        let users = users_by_id(r.users);
        let chats = chats_by_id(r.chats);
        let mut gift = Gift::from_raw(&r.gift, &users, &chats);
        self.name_gift(&mut gift).await;
        Ok(gift)
    }
}

/// pyrofork's `errors.PaymentRequired`.
fn payment_required(e: &ClientError) -> bool {
    e.rpc().is_some_and(|r| r.is(RpcErrorKind::PaymentRequired))
}
