//! Inline queries and chosen inline results (pyrofork `types.InlineQuery`
//! and `types.ChosenInlineResult`).

use std::collections::HashMap;

use pyrorust_tl::{enums, types};

use crate::types::{pack_inline_message_id, ChatType, Location, User};

/// The user of an update: the one that came along, or one with only its id
/// (pyrofork `User._parse_id`).
fn user_of(users: &HashMap<i64, enums::User>, id: i64) -> User {
    users
        .get(&id)
        .and_then(User::from_raw)
        .unwrap_or_else(|| User {
            id,
            ..User::default()
        })
}

/// The point of an inline query: longitude and latitude only (pyrofork).
fn point(geo: Option<&enums::GeoPoint>) -> Option<Location> {
    match geo {
        Some(enums::GeoPoint::GeoPoint(g)) => Some(Location {
            longitude: g.long,
            latitude: g.lat,
            horizontal_accuracy: None,
            live_period: None,
            heading: None,
            proximity_alert_radius: None,
        }),
        _ => None,
    }
}

/// A query to the bot in inline mode (pyrofork `types.InlineQuery`).
#[derive(Debug, Clone, PartialEq)]
pub struct InlineQuery {
    /// Its id, for [`crate::Client::answer_inline_query`] (pyrofork: a string).
    pub id: i64,
    /// Who sent it.
    pub from_user: User,
    /// The text of the query.
    pub query: String,
    /// The offset of the results to send, as the bot set it.
    pub offset: String,
    /// The kind of chat it was sent from, when Telegram says.
    pub chat_type: Option<ChatType>,
    /// Where the user is, for bots asking for it.
    pub location: Option<Location>,
}

impl InlineQuery {
    /// pyrofork `InlineQuery._parse`.
    pub fn from_raw(
        q: &types::UpdateBotInlineQuery,
        users: &HashMap<i64, enums::User>,
    ) -> InlineQuery {
        use enums::InlineQueryPeerType as P;
        let chat_type = q.peer_type.as_ref().and_then(|p| match p {
            P::InlineQueryPeerTypeSameBotPM => Some(ChatType::Bot),
            P::InlineQueryPeerTypePM => Some(ChatType::Private),
            P::InlineQueryPeerTypeChat => Some(ChatType::Group),
            P::InlineQueryPeerTypeMegagroup => Some(ChatType::Supergroup),
            P::InlineQueryPeerTypeBroadcast => Some(ChatType::Channel),
            _ => None,
        });
        InlineQuery {
            id: q.query_id,
            from_user: user_of(users, q.user_id),
            query: q.query.clone(),
            offset: q.offset.clone(),
            chat_type,
            location: point(q.geo.as_ref()),
        }
    }
}

/// An inline result a user chose and sent (pyrofork
/// `types.ChosenInlineResult`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChosenInlineResult {
    /// The id of the result.
    pub result_id: String,
    /// Who chose it.
    pub from_user: User,
    /// The query the result answered.
    pub query: String,
    /// Where the user is, for bots asking for it.
    pub location: Option<Location>,
    /// The id of the sent inline message, when the result has a keyboard
    /// (64-bit ids too: D65).
    pub inline_message_id: Option<String>,
}

impl ChosenInlineResult {
    /// pyrofork `ChosenInlineResult._parse`.
    pub fn from_raw(
        r: &types::UpdateBotInlineSend,
        users: &HashMap<i64, enums::User>,
    ) -> ChosenInlineResult {
        ChosenInlineResult {
            result_id: r.id.clone(),
            from_user: user_of(users, r.user_id),
            query: r.query.clone(),
            location: point(r.geo.as_ref()),
            inline_message_id: r.msg_id.as_ref().map(pack_inline_message_id),
        }
    }
}
