//! The gifts as JSON, field by field as the generators describe them
//! (tests/vectors/gen_gift_vectors.py).

#![allow(dead_code, clippy::unwrap_used, clippy::panic)]

use pyrorust::types::{Gift, GiftAttribute, MessageEntity, Sticker};
use pyrorust::ClientError;
use pyrorust_tl::{enums, Deserializable};
use serde_json::{json, Value};

use crate::common::golden;

pub fn channel(id: i64, access_hash: i64) -> enums::Chat {
    let enums::Chat::Channel(mut c) =
        enums::Chat::from_bytes(&golden("types.channel unset")).unwrap()
    else {
        panic!("not a channel")
    };
    c.id = id;
    c.access_hash = Some(access_hash);
    c.megagroup = true;
    c.title = "Super".into();
    enums::Chat::Channel(c)
}

/// `OriginalDetails` → `ORIGINAL_DETAILS`, as pyrofork's enum names.
pub fn name<T: std::fmt::Debug>(value: T) -> String {
    let mut out = String::new();
    for (i, c) in format!("{value:?}").chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

pub fn entities(e: &[MessageEntity]) -> Value {
    if e.is_empty() {
        return Value::Null;
    }
    json!(e
        .iter()
        .map(|x| json!([name(x.kind), x.offset, x.length]))
        .collect::<Vec<_>>())
}

pub fn sticker(s: &Option<Sticker>) -> Value {
    s.as_ref().map_or(Value::Null, |s| {
        json!([
            s.info.file_id,
            s.info.file_unique_id,
            s.width,
            s.height,
            s.emoji,
            s.is_animated,
            s.is_video
        ])
    })
}

pub fn attribute(a: &GiftAttribute) -> Value {
    json!([
        name(a.kind),
        a.name,
        a.rarity,
        a.date,
        a.caption,
        entities(&a.caption_entities),
        a.from_user.as_ref().map(|u| u.id),
        a.to_user.as_ref().map(|u| u.id),
        sticker(&a.sticker),
        a.center_color,
        a.edge_color,
        a.pattern_color,
        a.text_color,
        a.rarity_type.map(name),
        a.is_crafted,
    ])
}

pub fn gift(g: &Gift) -> Value {
    let owner = g
        .owner
        .as_ref()
        .map(|c| json!([c.id, name(c.kind), c.title.clone().or(c.first_name.clone())]));
    let attributes = if g.attributes.is_empty() {
        Value::Null
    } else {
        json!(g.attributes.iter().map(attribute).collect::<Vec<_>>())
    };
    json!([
        g.id,
        sticker(&g.sticker),
        g.caption,
        entities(&g.caption_entities),
        g.message_id,
        g.saved_id,
        g.date,
        g.first_sale_date,
        g.last_sale_date,
        g.from_user.as_ref().map(|u| u.id),
        owner,
        g.owner_name,
        g.owner_address,
        g.ton_address,
        g.price,
        g.convert_price,
        g.upgrade_price,
        g.transfer_price,
        g.upgrade_message_id,
        g.name,
        g.title,
        g.collectible_id,
        attributes,
        g.available_amount,
        g.resale_amount,
        g.total_amount,
        g.can_upgrade,
        g.can_export_at,
        g.is_limited,
        g.is_name_hidden,
        g.is_saved,
        g.is_sold_out,
        g.is_converted,
        g.is_upgraded,
        g.is_refunded,
        g.is_transferred,
        g.is_birthday,
        g.regular_gift_id,
        g.is_burned,
        g.is_crafted,
        g.craft_probability_per_mille,
        g.can_craft_at,
        g.link(),
    ])
}

pub fn gifts(list: Vec<Gift>) -> Value {
    json!({"gifts": list.iter().map(gift).collect::<Vec<_>>()})
}

pub fn invalid<T: std::fmt::Debug>(r: Result<T, ClientError>, error: &str) -> Value {
    assert!(matches!(r, Err(ClientError::InvalidArgument(_))), "{r:?}");
    json!({"error": error})
}
