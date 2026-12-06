//! Who read a message.

use crate::types::User;

/// A user who read a message, and when.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadParticipant {
    /// The user, as `get_users` gives it (`None` for a user Telegram gives as empty).
    pub user: Option<User>,
    /// When the message was read (Unix time).
    pub date: i32,
}
