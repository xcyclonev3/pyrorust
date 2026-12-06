//! Contacts.

use pyrorust_tl::{enums, functions};

use crate::client::random_id;
use crate::types::{InputPhoneContact, User};
use crate::utils::input_user;
use crate::{Client, ClientError, PeerRef};

/// Options of [`Client::add_contact`].
#[derive(Debug, Clone, Default)]
pub struct AddContactOptions {
    /// The contact's last name.
    pub last_name: String,
    /// The contact's phone number.
    pub phone_number: String,
    /// Let the contact see the user's phone number.
    pub share_phone_number: bool,
}

/// The users of an answer with updates, or none without updates.
fn updated_users(updates: &enums::Updates) -> Vec<User> {
    let (list, users) = match updates {
        enums::Updates::Updates(u) => (&u.updates, &u.users),
        enums::Updates::UpdatesCombined(u) => (&u.updates, &u.users),
        _ => return Vec::new(),
    };
    if list.is_empty() {
        return Vec::new();
    }
    users.iter().filter_map(User::from_raw).collect()
}

impl Client {
    /// Adds a user to the contacts: the user, as Telegram gives it back. Something not a user is
    /// `InvalidArgument`.
    pub async fn add_contact(
        &self,
        user: impl Into<PeerRef>,
        first_name: &str,
        o: AddContactOptions,
    ) -> Result<User, ClientError> {
        let peer = self.resolve_peer(user).await?;
        let id = input_user(&peer).ok_or(ClientError::InvalidArgument(
            "the user id must belong to a user",
        ))?;
        let updates = self
            .invoke(&functions::contacts::AddContact {
                add_phone_privacy_exception: o.share_phone_number,
                id,
                first_name: first_name.to_owned(),
                last_name: o.last_name,
                phone: o.phone_number,
                note: None,
            })
            .await?;
        let users = match &updates {
            enums::Updates::Updates(u) => &u.users,
            enums::Updates::UpdatesCombined(u) => &u.users,
            _ => return Err(ClientError::UnexpectedAnswer("no users in the answer")),
        };
        users
            .first()
            .and_then(User::from_raw)
            .ok_or(ClientError::UnexpectedAnswer("no users in the answer"))
    }

    /// Deletes contacts (always a list): the users, none when
    /// nothing changed. Something not a user is `InvalidArgument`.
    pub async fn delete_contacts<P: Into<PeerRef>>(
        &self,
        user_ids: impl IntoIterator<Item = P>,
    ) -> Result<Vec<User>, ClientError> {
        let mut id = Vec::new();
        for user in user_ids {
            let peer = self.resolve_peer(user).await?;
            id.push(input_user(&peer).ok_or(ClientError::InvalidArgument(
                "the user id must belong to a user",
            ))?);
        }
        let updates = self
            .invoke(&functions::contacts::DeleteContacts { id })
            .await?;
        Ok(updated_users(&updates))
    }

    /// The contacts (none when Telegram answers "not modified").
    pub async fn get_contacts(&self) -> Result<Vec<User>, ClientError> {
        let contacts = self
            .invoke(&functions::contacts::GetContacts { hash: 0 })
            .await?;
        let enums::contacts::Contacts::Contacts(c) = contacts else {
            return Ok(Vec::new());
        };
        Ok(c.users.iter().filter_map(User::from_raw).collect())
    }

    /// How many contacts the user has.
    pub async fn get_contacts_count(&self) -> Result<usize, ClientError> {
        let contacts = self
            .invoke(&functions::contacts::GetContacts { hash: 0 })
            .await?;
        let enums::contacts::Contacts::Contacts(c) = contacts else {
            return Ok(0);
        };
        Ok(c.contacts.len())
    }

    /// Imports phone contacts: Telegram's answer. Each contact's `client_id` is random (a message
    /// id).
    pub async fn import_contacts(
        &self,
        contacts: &[InputPhoneContact],
    ) -> Result<enums::contacts::ImportedContacts, ClientError> {
        self.invoke(&functions::contacts::ImportContacts {
            contacts: contacts.iter().map(|c| c.to_raw(random_id())).collect(),
        })
        .await
    }
}
