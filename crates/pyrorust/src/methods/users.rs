//! Users (pyrofork `methods/users`). `get_me` is on [`Client`] itself.

use pyrorust_tl::functions;

use crate::types::User;
use crate::utils::input_user;
use crate::{Client, ClientError, PeerRef};

impl Client {
    /// The users of these ids or usernames, in one users.getUsers (pyrofork
    /// `get_users`; its single-user form is a list of one). Each is `None`
    /// where Telegram gives an empty user, as pyrofork's `User._parse`.
    /// Something not a user is `InvalidArgument` (pyrofork sends its
    /// InputPeer, D47).
    pub async fn get_users<P: Into<PeerRef>>(
        &self,
        user_ids: impl IntoIterator<Item = P>,
    ) -> Result<Vec<Option<User>>, ClientError> {
        let mut id = Vec::new();
        for user in user_ids {
            let peer = self.resolve_peer(user).await?;
            id.push(input_user(&peer).ok_or(ClientError::InvalidArgument(
                "the user id must belong to a user",
            ))?);
        }
        let users = self.invoke(&functions::users::GetUsers { id }).await?;
        Ok(users.iter().map(User::from_raw).collect())
    }
}
