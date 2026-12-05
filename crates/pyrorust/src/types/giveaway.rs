//! Giveaways (pyrofork `Giveaway` and `GiveawayResult`, D158).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{Chat, Message, User};

/// A giveaway (pyrofork `Giveaway`, of messageMediaGiveaway).
#[derive(Debug, Clone, PartialEq)]
pub struct Giveaway {
    /// The channels the users must follow (those that came along: pyrofork
    /// gives None for the others).
    pub chats: Vec<Chat>,
    /// How many winners.
    pub quantity: i32,
    /// The months of Premium each winner gets.
    pub months: Option<i32>,
    /// The Telegram Stars shared by the winners.
    pub stars: Option<i64>,
    /// When the winners are drawn (Unix time).
    pub expire_date: i32,
    /// Only users who joined after it started take part.
    pub new_subscribers: bool,
    /// What else the winners get.
    pub additional_price: Option<String>,
    /// The countries of the users who take part (none: all).
    pub allowed_countries: Option<Vec<String>>,
    /// The winners won't be listed.
    pub is_winners_hidden: bool,
}

impl Giveaway {
    /// pyrofork `Giveaway._parse`.
    pub fn from_raw(
        giveaway: &types::MessageMediaGiveaway,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Self {
        Giveaway {
            chats: giveaway
                .channels
                .iter()
                .filter_map(|id| chats.get(id).and_then(Chat::from_raw))
                .collect(),
            quantity: giveaway.quantity,
            months: giveaway.months,
            stars: giveaway.stars,
            expire_date: giveaway.until_date,
            new_subscribers: giveaway.only_new_subscribers,
            additional_price: giveaway.prize_description.clone(),
            allowed_countries: giveaway.countries_iso2.clone().filter(|c| !c.is_empty()),
            is_winners_hidden: !giveaway.winners_are_visible,
        }
    }
}

/// The result of a giveaway (pyrofork `GiveawayResult`): the message with
/// its winners (messageMediaGiveawayResults), or the service message that
/// tells the channel (messageActionGiveawayResults, without them).
#[derive(Debug, Clone, PartialEq)]
pub struct GiveawayResult {
    /// The channel that held it (none when it didn't come along).
    pub chat: Option<Box<Chat>>,
    /// The message of the giveaway, read by the client.
    pub giveaway_message: Option<Box<Message>>,
    /// How many winners.
    pub quantity: i32,
    /// How many prizes weren't claimed.
    pub unclaimed_quantity: i32,
    /// The winners (those that came along: pyrofork gives None for the others).
    pub winners: Option<Vec<User>>,
    /// The months of Premium each winner got.
    pub months: Option<i32>,
    /// The Telegram Stars shared by the winners.
    pub stars: Option<i64>,
    /// When the winners were drawn (Unix time).
    pub expire_date: Option<i32>,
    /// Only users who joined after it started took part.
    pub new_subscribers: Option<bool>,
    /// It was refunded.
    pub is_refunded: Option<bool>,
    /// The prize was Telegram Stars.
    pub is_star_giveaway: bool,
    /// The winners aren't listed (the service message).
    pub is_winners_hidden: bool,
}

impl GiveawayResult {
    /// pyrofork `GiveawayResult._parse` of the message with the winners; the
    /// client reads `giveaway_message`.
    pub fn from_media(
        result: &types::MessageMediaGiveawayResults,
        users: &HashMap<i64, enums::User>,
        chats: &HashMap<i64, enums::Chat>,
    ) -> Self {
        GiveawayResult {
            chat: chats
                .get(&result.channel_id)
                .and_then(Chat::from_raw)
                .map(Box::new),
            giveaway_message: None,
            quantity: result.winners_count,
            unclaimed_quantity: result.unclaimed_count,
            winners: Some(
                result
                    .winners
                    .iter()
                    .filter_map(|id| users.get(id).and_then(User::from_raw))
                    .collect(),
            ),
            months: result.months,
            stars: result.stars,
            expire_date: Some(result.until_date),
            new_subscribers: Some(result.only_new_subscribers),
            is_refunded: Some(result.refunded),
            is_star_giveaway: result.stars.is_some_and(|s| s != 0),
            is_winners_hidden: false,
        }
    }

    /// pyrofork `GiveawayResult._parse` of the service message (winners hidden).
    pub fn from_action(action: &types::MessageActionGiveawayResults) -> Self {
        GiveawayResult {
            chat: None,
            giveaway_message: None,
            quantity: action.winners_count,
            unclaimed_quantity: action.unclaimed_count,
            winners: None,
            months: None,
            stars: None,
            expire_date: None,
            new_subscribers: None,
            is_refunded: None,
            is_star_giveaway: action.stars,
            is_winners_hidden: true,
        }
    }
}
