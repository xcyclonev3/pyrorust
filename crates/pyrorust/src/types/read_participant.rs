//! Who read a message (pyrofork
//! `types/messages_and_media/read_participant.py`).

use crate::types::User;

/// A user who read a message, and when (pyrofork `ReadParticipant`).
#[derive(Debug, Clone, PartialEq)]
pub struct ReadParticipant {
    /// The user, as pyrofork's `get_users` gives it (`None` for a user
    /// Telegram gives as empty).
    pub user: Option<User>,
    /// When the message was read (Unix time).
    pub date: i32,
}
