//! A contact to import (pyrofork `types/input_media/input_phone_contact.py`).

use pyrorust_tl::{enums, types};

/// A phone contact to import (pyrofork `InputPhoneContact`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputPhoneContact {
    /// The phone number, with or without its `+`.
    pub phone: String,
    /// The first name.
    pub first_name: String,
    /// The last name.
    pub last_name: String,
}

impl InputPhoneContact {
    /// A contact without last name.
    pub fn new(phone: impl Into<String>, first_name: impl Into<String>) -> Self {
        InputPhoneContact {
            phone: phone.into(),
            first_name: first_name.into(),
            last_name: String::new(),
        }
    }

    /// The contact as Telegram takes it: the phone number with one leading
    /// `+` (pyrofork's `"+" + phone.strip("+")`), and `client_id` to find it
    /// in the answer (pyrofork: a message id).
    pub fn to_raw(&self, client_id: i64) -> enums::InputContact {
        types::InputPhoneContact {
            client_id,
            phone: format!("+{}", self.phone.trim_matches('+')),
            first_name: self.first_name.clone(),
            last_name: self.last_name.clone(),
            note: None,
        }
        .into()
    }
}
