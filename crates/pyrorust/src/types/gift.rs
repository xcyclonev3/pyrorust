//! Star gifts (pyrofork `types/payments/gift.py`, `gift_attribute.py` and
//! `enums/gift_attribute_type.py`, `gift_attribute_rarity_type.py`).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{Chat, MessageEntity, Sticker, User};
use crate::utils::raw_peer_id;

/// What a gift attribute is (pyrofork `GiftAttributeType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GiftAttributeType {
    /// The gift's model.
    Model,
    /// The pattern of its background (pyrofork `SYMBOL`).
    Symbol,
    /// Its background.
    Backdrop,
    /// Who first gave it, to whom.
    OriginalDetails,
}

/// How rare a gift attribute is (pyrofork `GiftAttributeRarityType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GiftAttributeRarityType {
    /// In per mille: [`GiftAttribute::rarity`].
    PerMille,
    /// Uncommon.
    Uncommon,
    /// Rare.
    Rare,
    /// Epic.
    Epic,
    /// Legendary.
    Legendary,
}

impl GiftAttributeRarityType {
    fn from_raw(rarity: &enums::StarGiftAttributeRarity) -> (Self, Option<i32>) {
        use enums::StarGiftAttributeRarity as R;
        match rarity {
            R::StarGiftAttributeRarity(r) => (Self::PerMille, Some(r.permille)),
            R::StarGiftAttributeRarityUncommon => (Self::Uncommon, None),
            R::StarGiftAttributeRarityRare => (Self::Rare, None),
            R::StarGiftAttributeRarityEpic => (Self::Epic, None),
            R::StarGiftAttributeRarityLegendary => (Self::Legendary, None),
        }
    }
}

/// An attribute of an upgraded gift (pyrofork `GiftAttribute`).
#[derive(Debug, Clone, PartialEq)]
pub struct GiftAttribute {
    /// What it is.
    pub kind: GiftAttributeType,
    /// Its name (models, symbols and backdrops).
    pub name: Option<String>,
    /// How rare it is, in per mille (with
    /// [`GiftAttributeRarityType::PerMille`]).
    pub rarity: Option<i32>,
    /// When the gift was first given (original details).
    pub date: Option<i32>,
    /// The first giver's message (original details).
    pub caption: Option<String>,
    /// The entities of the message.
    pub caption_entities: Vec<MessageEntity>,
    /// The first giver (original details), when known.
    pub from_user: Option<User>,
    /// The first receiver (original details), when known.
    pub to_user: Option<User>,
    /// The sticker (models and symbols).
    pub sticker: Option<Sticker>,
    /// The backdrop's center color (RGB).
    pub center_color: Option<i32>,
    /// The backdrop's edge color.
    pub edge_color: Option<i32>,
    /// The backdrop's pattern color.
    pub pattern_color: Option<i32>,
    /// The backdrop's text color.
    pub text_color: Option<i32>,
    /// How its rarity is given.
    pub rarity_type: Option<GiftAttributeRarityType>,
    /// A model made by crafting.
    pub is_crafted: Option<bool>,
}

/// pyrofork `utils.parse_text_with_entities`: an empty text is none.
fn text(message: Option<&enums::TextWithEntities>) -> (Option<String>, Vec<MessageEntity>) {
    match message {
        Some(enums::TextWithEntities::TextWithEntities(t)) => (
            Some(t.text.clone()).filter(|t| !t.is_empty()),
            t.entities.iter().map(MessageEntity::from_raw).collect(),
        ),
        None => (None, Vec::new()),
    }
}

fn sticker(doc: &enums::Document) -> Option<Sticker> {
    match doc {
        enums::Document::Document(d) => Sticker::from_document(d),
        enums::Document::DocumentEmpty(_) => None,
    }
}

fn user_of(peer: Option<&enums::Peer>, users: &HashMap<i64, enums::User>) -> Option<User> {
    users.get(&raw_peer_id(peer?)).and_then(User::from_raw)
}

impl GiftAttribute {
    /// pyrofork `GiftAttribute._parse`.
    pub fn from_raw(attr: &enums::StarGiftAttribute, users: &HashMap<i64, enums::User>) -> Self {
        use enums::StarGiftAttribute as A;
        let mut out = GiftAttribute {
            kind: GiftAttributeType::Model,
            name: None,
            rarity: None,
            date: None,
            caption: None,
            caption_entities: Vec::new(),
            from_user: None,
            to_user: None,
            sticker: None,
            center_color: None,
            edge_color: None,
            pattern_color: None,
            text_color: None,
            rarity_type: None,
            is_crafted: None,
        };
        let rarity = match attr {
            A::StarGiftAttributeModel(m) => {
                out.name = Some(m.name.clone());
                out.sticker = sticker(&m.document);
                out.is_crafted = Some(m.crafted);
                Some(&m.rarity)
            }
            A::StarGiftAttributePattern(p) => {
                out.kind = GiftAttributeType::Symbol;
                out.name = Some(p.name.clone());
                out.sticker = sticker(&p.document);
                Some(&p.rarity)
            }
            A::StarGiftAttributeBackdrop(b) => {
                out.kind = GiftAttributeType::Backdrop;
                out.name = Some(b.name.clone());
                out.center_color = Some(b.center_color);
                out.edge_color = Some(b.edge_color);
                out.pattern_color = Some(b.pattern_color);
                out.text_color = Some(b.text_color);
                Some(&b.rarity)
            }
            A::StarGiftAttributeOriginalDetails(d) => {
                out.kind = GiftAttributeType::OriginalDetails;
                out.date = Some(d.date).filter(|d| *d != 0);
                (out.caption, out.caption_entities) = text(d.message.as_ref());
                out.from_user = user_of(d.sender_id.as_ref(), users);
                out.to_user = user_of(Some(&d.recipient_id), users);
                None
            }
        };
        if let Some(rarity) = rarity {
            let (kind, permille) = GiftAttributeRarityType::from_raw(rarity);
            out.rarity_type = Some(kind);
            out.rarity = permille;
        }
        out
    }
}

/// A star gift (pyrofork `Gift`): a gift for sale, an upgraded (unique)
/// gift, or a gift a chat received. What pyrofork leaves as `None` is
/// `None` here too.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Gift {
    /// The gift's id (an upgraded gift's own id).
    pub id: i64,
    /// Its sticker (regular gifts).
    pub sticker: Option<Sticker>,
    /// The giver's message.
    pub caption: Option<String>,
    /// The entities of the message.
    pub caption_entities: Vec<MessageEntity>,
    /// The message that gave it (gifts of the account).
    pub message_id: Option<i32>,
    /// Its id among the gifts of a chat.
    pub saved_id: Option<i64>,
    /// When it was given.
    pub date: Option<i32>,
    /// When it was first sold (limited gifts).
    pub first_sale_date: Option<i32>,
    /// When it was last sold (sold out gifts).
    pub last_sale_date: Option<i32>,
    /// The giver, when known.
    pub from_user: Option<User>,
    /// Its owner (upgraded gifts), when known.
    pub owner: Option<Box<Chat>>,
    /// The owner's name, for owners not shown.
    pub owner_name: Option<String>,
    /// The owner's TON address.
    pub owner_address: Option<String>,
    /// The gift's TON address.
    pub ton_address: Option<String>,
    /// Its price in Stars.
    pub price: Option<i64>,
    /// The Stars it is worth when converted.
    pub convert_price: Option<i64>,
    /// The Stars upgrading it costs.
    pub upgrade_price: Option<i64>,
    /// The Stars transferring it costs.
    pub transfer_price: Option<i64>,
    /// The message of its upgrade.
    pub upgrade_message_id: Option<i32>,
    /// Its name, its link's slug (upgraded gifts).
    pub name: Option<String>,
    /// Its title (upgraded gifts).
    pub title: Option<String>,
    /// Its number among the upgraded gifts of its kind.
    pub collectible_id: Option<i32>,
    /// Its attributes (upgraded gifts).
    pub attributes: Vec<GiftAttribute>,
    /// How many are left (limited gifts), or were issued (upgraded gifts).
    pub available_amount: Option<i64>,
    /// How many are for resale.
    pub resale_amount: Option<i64>,
    /// How many there are in all.
    pub total_amount: Option<i64>,
    /// It can be upgraded.
    pub can_upgrade: Option<bool>,
    /// When it can be exported to the TON blockchain.
    pub can_export_at: Option<i32>,
    /// A limited gift.
    pub is_limited: Option<bool>,
    /// The giver's name is hidden.
    pub is_name_hidden: Option<bool>,
    /// Shown on the profile (pyrofork: `False` for a hidden gift, else
    /// `None`).
    pub is_saved: Option<bool>,
    /// Sold out.
    pub is_sold_out: Option<bool>,
    /// Converted to Stars.
    pub is_converted: Option<bool>,
    /// Upgraded.
    pub is_upgraded: Option<bool>,
    /// Refunded.
    pub is_refunded: Option<bool>,
    /// Transferred.
    pub is_transferred: Option<bool>,
    /// A birthday gift.
    pub is_birthday: Option<bool>,
    /// The id of the regular gift it was upgraded from.
    pub regular_gift_id: Option<i64>,
    /// Burned.
    pub is_burned: Option<bool>,
    /// Made by crafting.
    pub is_crafted: Option<bool>,
    /// The chance, in per mille, that crafting with it succeeds.
    pub craft_probability_per_mille: Option<i32>,
    /// When it can be used for crafting.
    pub can_craft_at: Option<i32>,
}

fn date(d: Option<i32>) -> Option<i32> {
    d.filter(|d| *d != 0)
}

impl Gift {
    /// pyrofork `Gift._parse`: a regular or an upgraded gift.
    pub fn from_raw(
        gift: &enums::StarGift,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Gift {
        match gift {
            enums::StarGift::StarGift(g) => Gift::from_regular(g),
            enums::StarGift::StarGiftUnique(g) => Gift::from_unique(g, users, chats),
        }
    }

    /// pyrofork `Gift._parse_regular`.
    pub fn from_regular(gift: &types::StarGift) -> Gift {
        Gift {
            id: gift.id,
            sticker: sticker(&gift.sticker),
            price: Some(gift.stars),
            convert_price: Some(gift.convert_stars),
            upgrade_price: gift.upgrade_stars,
            available_amount: gift.availability_remains.map(i64::from),
            resale_amount: gift.availability_resale,
            total_amount: gift.availability_total.map(i64::from),
            is_limited: Some(gift.limited),
            is_sold_out: Some(gift.sold_out),
            is_birthday: Some(gift.birthday),
            first_sale_date: date(gift.first_sale_date),
            last_sale_date: date(gift.last_sale_date),
            ..Gift::default()
        }
    }

    /// pyrofork `Gift._parse_unique`: the owner is the user, else the chat,
    /// of the owner's id.
    pub fn from_unique(
        gift: &types::StarGiftUnique,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Gift {
        let owner = gift.owner_id.as_ref().and_then(|peer| {
            let id = raw_peer_id(peer);
            match users.get(&id) {
                Some(user) => Chat::from_raw_user(user),
                None => chats.get(&id).and_then(Chat::from_raw),
            }
        });
        Gift {
            id: gift.id,
            name: Some(gift.slug.clone()),
            title: Some(gift.title.clone()),
            collectible_id: Some(gift.num),
            attributes: gift
                .attributes
                .iter()
                .map(|a| GiftAttribute::from_raw(a, users))
                .collect(),
            available_amount: Some(i64::from(gift.availability_issued)),
            total_amount: Some(i64::from(gift.availability_total)),
            owner: owner.map(Box::new),
            owner_name: gift.owner_name.clone(),
            owner_address: gift.owner_address.clone(),
            ton_address: gift.gift_address.clone(),
            is_upgraded: Some(true),
            regular_gift_id: Some(gift.gift_id),
            is_burned: Some(gift.burned),
            is_crafted: Some(gift.crafted),
            craft_probability_per_mille: gift.craft_chance_permille,
            ..Gift::default()
        }
    }

    /// pyrofork `Gift._parse_saved`: a gift a chat received.
    pub fn from_saved(
        saved: &types::SavedStarGift,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Gift {
        let mut gift = Gift::from_raw(&saved.gift, users, chats);
        gift.date = date(Some(saved.date));
        gift.is_name_hidden = Some(saved.name_hidden);
        gift.is_saved = saved.unsaved.then_some(false);
        gift.is_refunded = Some(saved.refunded);
        gift.can_upgrade = Some(saved.can_upgrade);
        gift.from_user = user_of(saved.from_id.as_ref(), users);
        (gift.caption, gift.caption_entities) = text(saved.message.as_ref());
        gift.message_id = saved.msg_id;
        gift.saved_id = saved.saved_id;
        gift.convert_price = saved.convert_stars;
        gift.upgrade_price = saved.upgrade_stars;
        gift.transfer_price = saved.transfer_stars;
        gift.can_export_at = date(saved.can_export_at);
        gift.can_craft_at = date(saved.can_craft_at);
        gift
    }

    /// The gift's link (upgraded gifts; pyrofork `Gift.link`).
    pub fn link(&self) -> Option<String> {
        self.name
            .as_deref()
            .filter(|n| !n.is_empty())
            .map(|n| format!("https://t.me/nft/{n}"))
    }
}
