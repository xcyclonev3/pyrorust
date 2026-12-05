//! Callback queries (pyrofork `types.CallbackQuery`).

use pyrorust_tl::enums;

use crate::file_id::b64_encode;
use crate::types::{EphemeralMessage, Message, User};

/// A press of an inline keyboard button (pyrofork `types.CallbackQuery`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CallbackQuery {
    /// Its id, for [`crate::Client::answer_callback_query`] (pyrofork: a string).
    pub id: i64,
    /// Who pressed the button.
    pub from_user: Option<User>,
    /// Identifies the chat of the message (pyrofork: a string).
    pub chat_instance: Option<i64>,
    /// The message of the button, for buttons of messages the bot sent; an
    /// empty one (with its id and chat) when it cannot be read.
    pub message: Option<Box<Message>>,
    /// The id of the inline message of the button, for inline messages.
    pub inline_message_id: Option<String>,
    /// The button's data.
    pub data: Option<Vec<u8>>,
    /// The short name of the game, for game buttons.
    pub game_short_name: Option<String>,
    /// The ephemeral message of the button, for buttons of ephemeral
    /// messages.
    pub ephemeral_message: Option<Box<EphemeralMessage>>,
}

impl CallbackQuery {
    /// The data as text, when it is UTF-8 (pyrofork decodes it when it can).
    pub fn data_str(&self) -> Option<&str> {
        self.data
            .as_deref()
            .and_then(|d| std::str::from_utf8(d).ok())
    }
}

/// pyrofork `utils.pack_inline_message_id`: url-safe base64 without padding.
pub fn pack_inline_message_id(id: &enums::InputBotInlineMessageID) -> String {
    let mut out = Vec::with_capacity(24);
    match id {
        enums::InputBotInlineMessageID::InputBotInlineMessageID(m) => {
            out.extend_from_slice(&m.dc_id.to_le_bytes());
            out.extend_from_slice(&m.id.to_le_bytes());
            out.extend_from_slice(&m.access_hash.to_le_bytes());
        }
        enums::InputBotInlineMessageID::InputBotInlineMessageID64(m) => {
            out.extend_from_slice(&m.dc_id.to_le_bytes());
            out.extend_from_slice(&m.owner_id.to_le_bytes());
            out.extend_from_slice(&m.id.to_le_bytes());
            out.extend_from_slice(&m.access_hash.to_le_bytes());
        }
    }
    b64_encode(&out)
}

/// pyrofork `utils.unpack_inline_message_id`; `None` for a malformed id.
pub fn unpack_inline_message_id(text: &str) -> Option<enums::InputBotInlineMessageID> {
    use pyrorust_tl::types;
    let data = crate::file_id::b64_decode(text).ok()?;
    let i32_at = |at: usize| Some(i32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
    let i64_at = |at: usize| Some(i64::from_le_bytes(data.get(at..at + 8)?.try_into().ok()?));
    match data.len() {
        20 => Some(
            types::InputBotInlineMessageID {
                dc_id: i32_at(0)?,
                id: i64_at(4)?,
                access_hash: i64_at(12)?,
            }
            .into(),
        ),
        24 => Some(
            types::InputBotInlineMessageID64 {
                dc_id: i32_at(0)?,
                owner_id: i64_at(4)?,
                id: i32_at(12)?,
                access_hash: i64_at(16)?,
            }
            .into(),
        ),
        _ => None,
    }
}
