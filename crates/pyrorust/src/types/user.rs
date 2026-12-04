//! Users (pyrofork `types.User`, the fields the client core uses).

use pyrorust_tl::enums;

/// A Telegram user or bot.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct User {
    /// Unique identifier.
    pub id: i64,
    /// The logged-in account.
    pub is_self: bool,
    /// In your contacts.
    pub is_contact: bool,
    /// Mutual contact.
    pub is_mutual_contact: bool,
    /// Deleted account.
    pub is_deleted: bool,
    /// A bot.
    pub is_bot: bool,
    /// Verified by Telegram.
    pub is_verified: bool,
    /// Restricted.
    pub is_restricted: bool,
    /// Flagged as scam.
    pub is_scam: bool,
    /// Flagged as fake.
    pub is_fake: bool,
    /// Telegram support.
    pub is_support: bool,
    /// Telegram Premium.
    pub is_premium: bool,
    /// First name.
    pub first_name: Option<String>,
    /// Last name.
    pub last_name: Option<String>,
    /// Main username.
    pub username: Option<String>,
    /// Every active username.
    pub usernames: Vec<String>,
    /// IETF language tag.
    pub language_code: Option<String>,
    /// Phone number.
    pub phone_number: Option<String>,
    /// Data center of the profile photo.
    pub dc_id: Option<i32>,
}

impl User {
    /// Parses a raw user (`None` for `userEmpty`, as pyrofork).
    pub fn from_raw(user: &enums::User) -> Option<User> {
        let enums::User::User(u) = user else {
            return None;
        };
        let usernames: Vec<String> = u
            .usernames
            .iter()
            .flatten()
            .map(|enums::Username::Username(n)| n.username.clone())
            .collect();
        let dc_id = match &u.photo {
            Some(enums::UserProfilePhoto::UserProfilePhoto(p)) => Some(p.dc_id),
            _ => None,
        };
        Some(User {
            id: u.id,
            is_self: u.is_self,
            is_contact: u.contact,
            is_mutual_contact: u.mutual_contact,
            is_deleted: u.deleted,
            is_bot: u.bot,
            is_verified: u.verified,
            is_restricted: u.restricted,
            is_scam: u.scam,
            is_fake: u.fake,
            is_support: u.support,
            is_premium: u.premium,
            first_name: u.first_name.clone(),
            last_name: u.last_name.clone(),
            username: u.username.clone().or_else(|| usernames.first().cloned()),
            usernames,
            language_code: u.lang_code.clone(),
            phone_number: u.phone.clone(),
            dc_id,
        })
    }

    /// First and last name.
    pub fn full_name(&self) -> String {
        match (&self.first_name, &self.last_name) {
            (Some(f), Some(l)) => format!("{f} {l}"),
            (Some(f), None) => f.clone(),
            (None, Some(l)) => l.clone(),
            (None, None) => String::new(),
        }
    }
}
