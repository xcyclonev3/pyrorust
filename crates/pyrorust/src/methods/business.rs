//! Business connections.

use crate::methods::PAGE_SLEEP_THRESHOLD;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pyrorust_session::{internal, Internal, InvocationError, Session};
use pyrorust_tl::{enums, functions, types, RemoteCall};

use crate::client::lock;
use crate::methods::chat_members::{chats_by_id, users_by_id};
use crate::methods::files::UploadSource;
use crate::methods::gifts::GetChatGiftsOptions;
use crate::types::rich_messages::input_user;
use crate::types::{
    AcceptedGiftTypes, BotBusinessConnection, Gift, PreCheckoutQuery, ShippingOption, ShippingQuery,
};
use crate::{Client, ClientError, PeerRef};

/// A connection that can't be read is not asked for again before this.
const UNREADABLE_CONNECTION: Duration = Duration::from_secs(60);

impl Client {
    /// Reads a business connection of the bot, and keeps it for the requests through it.
    pub async fn get_business_connection(
        &self,
        business_connection_id: &str,
    ) -> Result<BotBusinessConnection, ClientError> {
        let answer = self
            .invoke(&functions::account::GetBotBusinessConnection {
                connection_id: business_connection_id.to_string(),
            })
            .await?;
        let (updates, users) = match &answer {
            enums::Updates::Updates(u) => (&u.updates, &u.users),
            enums::Updates::UpdatesCombined(u) => (&u.updates, &u.users),
            _ => return Err(ClientError::UnexpectedAnswer("no business connection")),
        };
        let users: HashMap<i64, enums::User> = users
            .iter()
            .map(|u| match u {
                enums::User::User(x) => (x.id, u.clone()),
                enums::User::UserEmpty(x) => (x.id, u.clone()),
            })
            .collect();
        // Only this connection: its account is the one queries through it
        // act on.
        let connection = updates
            .iter()
            .find_map(|u| match u {
                enums::Update::UpdateBotBusinessConnect(u) => {
                    let c = BotBusinessConnection::from_raw(&u.connection, &users);
                    (c.bot_connection_id == business_connection_id).then_some(c)
                }
                _ => None,
            })
            .ok_or(ClientError::UnexpectedAnswer("no business connection"))?;
        lock(&self.inner.business_connections)
            .insert(connection.bot_connection_id.clone(), connection.clone());
        Ok(connection)
    }

    /// Deletes messages of the business account (for everyone); returns how many were deleted.
    pub async fn delete_business_messages(
        &self,
        business_connection_id: &str,
        message_ids: Vec<i32>,
    ) -> Result<i32, ClientError> {
        let request = functions::messages::DeleteMessages {
            revoke: true,
            id: message_ids,
        };
        let enums::messages::AffectedMessages::AffectedMessages(a) = self
            .invoke_with_business_connection(business_connection_id, &request)
            .await?;
        Ok(a.pts_count)
    }

    /// Marks a private chat of the business account read up to a message.
    pub async fn read_business_message(
        &self,
        business_connection_id: &str,
        chat: impl Into<PeerRef>,
        message_id: i32,
    ) -> Result<bool, ClientError> {
        // A max_id of 0 would mark the whole chat as read.
        if message_id < 1 {
            return Err(ClientError::InvalidArgument(
                "message_id must be a positive message identifier",
            ));
        }
        let peer = self.resolve_peer(chat).await?;
        // Business connections manage private chats only (TDLib's check).
        if !matches!(peer, enums::InputPeer::InputPeerUser(_)) {
            return Err(ClientError::InvalidArgument("chat must be a private chat"));
        }
        let request = functions::messages::ReadHistory {
            peer,
            max_id: message_id,
        };
        self.invoke_with_business_connection(business_connection_id, &request)
            .await?;
        Ok(true)
    }

    /// Changes the name of the business account: both names are sent, so the name becomes exactly
    /// the one given.
    pub async fn set_business_account_name(
        &self,
        business_connection_id: &str,
        first_name: &str,
        last_name: Option<&str>,
    ) -> Result<bool, ClientError> {
        if first_name.trim().is_empty() {
            return Err(ClientError::InvalidArgument("first_name must not be empty"));
        }
        let request = functions::account::UpdateProfile {
            first_name: Some(first_name.to_string()),
            last_name: Some(last_name.unwrap_or_default().to_string()),
            about: None,
        };
        self.invoke_with_business_connection(business_connection_id, &request)
            .await?;
        Ok(true)
    }

    /// Changes (or with `None`, removes) the bio of the business account.
    pub async fn set_business_account_bio(
        &self,
        business_connection_id: &str,
        bio: Option<&str>,
    ) -> Result<bool, ClientError> {
        let request = functions::account::UpdateProfile {
            first_name: None,
            last_name: None,
            about: Some(bio.unwrap_or_default().to_string()),
        };
        self.invoke_with_business_connection(business_connection_id, &request)
            .await?;
        Ok(true)
    }

    /// Changes (or with `None`, removes) the username of the business account.
    pub async fn set_business_account_username(
        &self,
        business_connection_id: &str,
        username: Option<&str>,
    ) -> Result<bool, ClientError> {
        let request = functions::account::UpdateUsername {
            username: username.unwrap_or_default().to_string(),
        };
        self.invoke_with_business_connection(business_connection_id, &request)
            .await?;
        Ok(true)
    }

    /// Removes the profile photo of the business account, or its public photo.
    pub async fn remove_business_account_profile_photo(
        &self,
        business_connection_id: &str,
        is_public: bool,
    ) -> Result<bool, ClientError> {
        let request = functions::photos::UpdateProfilePhoto {
            fallback: is_public,
            bot: None,
            id: enums::InputPhoto::InputPhotoEmpty,
        };
        self.invoke_with_business_connection(business_connection_id, &request)
            .await?;
        Ok(true)
    }

    /// The Telegram Stars of the business account (the connection is read first).
    pub async fn get_business_account_star_balance(
        &self,
        business_connection_id: &str,
    ) -> Result<i64, ClientError> {
        let connection = self.get_business_connection(business_connection_id).await?;
        let request = functions::payments::GetStarsStatus {
            ton: false,
            peer: self.resolve_peer(connection.user.id).await?,
        };
        let enums::payments::StarsStatus::StarsStatus(status) = self
            .invoke_with_business_connection(business_connection_id, &request)
            .await?;
        Ok(match status.balance {
            enums::StarsAmount::StarsAmount(a) => a.amount,
            enums::StarsAmount::StarsTonAmount(a) => a.amount,
        })
    }

    /// Transfers Telegram Stars of the business account to the bot: paid only if Telegram's price
    /// is the given amount, as TDLib.
    pub async fn transfer_business_account_stars(
        &self,
        business_connection_id: &str,
        star_count: i64,
    ) -> Result<bool, ClientError> {
        let bot_id = match self.me() {
            Some(me) => me.id,
            None => {
                let users = self
                    .invoke(&functions::users::GetUsers {
                        id: vec![enums::InputUser::InputUserSelf],
                    })
                    .await?;
                match users.first() {
                    Some(enums::User::User(u)) => u.id,
                    Some(enums::User::UserEmpty(u)) => u.id,
                    None => return Err(ClientError::UnexpectedAnswer("no bot account")),
                }
            }
        };
        let bot = match self.resolve_peer(bot_id).await? {
            enums::InputPeer::InputPeerUser(u) => types::InputUser {
                user_id: u.user_id,
                access_hash: u.access_hash,
            }
            .into(),
            _ => enums::InputUser::InputUserSelf,
        };
        let invoice: enums::InputInvoice = types::InputInvoiceBusinessBotTransferStars {
            bot,
            stars: star_count,
        }
        .into();
        let form = self
            .invoke_with_business_connection(
                business_connection_id,
                &functions::payments::GetPaymentForm {
                    invoice: invoice.clone(),
                    theme_params: None,
                },
            )
            .await?;
        let (form_id, prices) = match form {
            enums::payments::PaymentForm::PaymentFormStars(f) => {
                let enums::Invoice::Invoice(i) = f.invoice;
                (f.form_id, i.prices)
            }
            enums::payments::PaymentForm::PaymentFormStarGift(f) => {
                let enums::Invoice::Invoice(i) = f.invoice;
                (f.form_id, i.prices)
            }
            _ => {
                return Err(ClientError::InvalidArgument(
                    "the transfer can't be paid in Telegram Stars",
                ))
            }
        };
        let amounts: Vec<i64> = prices
            .iter()
            .map(|enums::LabeledPrice::LabeledPrice(p)| p.amount)
            .collect();
        if amounts != [star_count] {
            return Err(ClientError::InvalidArgument(
                "Telegram's price of the transfer is not the given star count",
            ));
        }
        self.invoke_with_business_connection(
            business_connection_id,
            &functions::payments::SendStarsForm { form_id, invoice },
        )
        .await?;
        Ok(true)
    }

    /// The connection, read once for all the requests waiting for it; `None` when Telegram refuses
    /// to tell (not asked again for a minute).
    async fn read_business_connection(
        &self,
        connection_id: &str,
    ) -> Result<Option<BotBusinessConnection>, ClientError> {
        let unreadable = |client: &Client| {
            lock(&client.inner.unreadable_business_connections)
                .get(connection_id)
                .is_some_and(|until| Instant::now() < *until)
        };
        if unreadable(self) {
            return Ok(None);
        }
        let gate = LookupGate {
            client: self,
            connection_id,
            gate: lock(&self.inner.business_connection_lookups)
                .entry(connection_id.to_string())
                .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
                .clone(),
        };
        let _reading = gate.gate.lock().await;
        // Read meanwhile by the request that held the gate.
        if let Some(c) = lock(&self.inner.business_connections).get(&connection_id.to_string()) {
            return Ok(Some(c.clone()));
        }
        if unreadable(self) {
            return Ok(None);
        }
        let result = match self.get_business_connection(connection_id).await {
            Ok(connection) => Ok(Some(connection)),
            Err(ClientError::Invocation(InvocationError::Rpc(e))) => {
                tracing::debug!(connection_id, error = %e, "the business connection can't be read");
                let mut unreadable = lock(&self.inner.unreadable_business_connections);
                // Expired entries go: a long-running bot meets many connection ids.
                let now = Instant::now();
                unreadable.retain(|_, until| now < *until);
                unreadable.insert(connection_id.to_string(), now + UNREADABLE_CONNECTION);
                Ok(None)
            }
            Err(ClientError::UnexpectedAnswer(_)) => Ok(None),
            Err(e) => Err(e),
        };
        result
    }

    /// The session of the connection's data center; the client's own when it is there, or when the
    /// connection can't be read (Telegram then answers about the connection itself).
    async fn business_connection_session(
        &self,
        connection_id: &str,
    ) -> Result<Session, ClientError> {
        let cached = lock(&self.inner.business_connections)
            .get(&connection_id.to_string())
            .cloned();
        let connection = match cached {
            Some(c) => Some(c),
            None => self.read_business_connection(connection_id).await?,
        };
        let session = match connection {
            Some(c) => self.dc_session(c.dc_id).await?,
            None => None,
        };
        match session {
            Some(session) => Ok(session),
            None => self.session().await,
        }
    }

    /// Runs `request` on behalf of the business account of a connection: wrapped in
    /// invokeWithBusinessConnection and sent to the connection's data center, as TDLib does.
    pub async fn invoke_with_business_connection<R: RemoteCall>(
        &self,
        business_connection_id: &str,
        request: &R,
    ) -> Result<R::Return, ClientError> {
        self.invoke_through(Some(business_connection_id), request, None)
            .await
    }

    /// `request` through the business connection when there is one, else as it is.
    pub(crate) async fn invoke_through<R: RemoteCall>(
        &self,
        business_connection_id: Option<&str>,
        request: &R,
        sleep_threshold: Option<i64>,
    ) -> Result<R::Return, ClientError> {
        let Some(id) = business_connection_id else {
            let session = self.session().await?;
            return self.invoke_on(&session, request, sleep_threshold).await;
        };
        let session = self.business_connection_session(id).await?;
        let wrapped = functions::InvokeWithBusinessConnection {
            connection_id: id.to_string(),
            query: request,
        };
        internal(
            Internal::BusinessConnection,
            self.invoke_on(&session, &wrapped, sleep_threshold),
        )
        .await
    }

    /// A file to upload (or a URL) is made a photo or a document first with messages.uploadMedia,
    /// on the client's data center where its parts are, and sent by id to the connection's data
    /// center, which doesn't have them. Other media are sent as they are.
    pub(crate) async fn business_media(
        &self,
        peer: &enums::InputPeer,
        media: enums::InputMedia,
        business_connection_id: &str,
    ) -> Result<enums::InputMedia, ClientError> {
        use enums::InputMedia as M;
        let (spoiler, ttl_seconds, live_photo, video, video_cover, video_timestamp) = match &media {
            M::InputMediaUploadedPhoto(m) => (
                m.spoiler,
                m.ttl_seconds,
                m.live_photo,
                m.video.clone(),
                None,
                None,
            ),
            M::InputMediaPhotoExternal(m) => (m.spoiler, m.ttl_seconds, false, None, None, None),
            M::InputMediaUploadedDocument(m) => (
                m.spoiler,
                m.ttl_seconds,
                false,
                None,
                m.video_cover.clone(),
                m.video_timestamp,
            ),
            M::InputMediaDocumentExternal(m) => (
                m.spoiler,
                m.ttl_seconds,
                false,
                None,
                m.video_cover.clone(),
                m.video_timestamp,
            ),
            _ => return Ok(media),
        };
        let answer = self
            .invoke(&functions::messages::UploadMedia {
                business_connection_id: Some(business_connection_id.to_string()),
                peer: peer.clone(),
                media,
            })
            .await?;
        let (photo, document) = match answer {
            enums::MessageMedia::MessageMediaPhoto(m) => (m.photo, None),
            enums::MessageMedia::MessageMediaDocument(m) => (None, m.document),
            _ => (None, None),
        };
        match (photo, document) {
            (Some(enums::Photo::Photo(p)), _) => Ok(types::InputMediaPhoto {
                spoiler,
                live_photo,
                id: types::InputPhoto {
                    id: p.id,
                    access_hash: p.access_hash,
                    file_reference: p.file_reference,
                }
                .into(),
                ttl_seconds,
                video,
            }
            .into()),
            (_, Some(enums::Document::Document(d))) => Ok(types::InputMediaDocument {
                spoiler,
                id: types::InputDocument {
                    id: d.id,
                    access_hash: d.access_hash,
                    file_reference: d.file_reference,
                }
                .into(),
                video_cover,
                video_timestamp,
                ttl_seconds,
                query: None,
            }
            .into()),
            _ => Err(ClientError::UnexpectedAnswer(
                "Telegram didn't make a file of the media to send",
            )),
        }
    }
}

impl Client {
    /// Answers a shipping query: the options when delivery is possible, else the error shown to the
    /// user.
    pub async fn answer_shipping_query(
        &self,
        shipping_query_id: i64,
        ok: bool,
        shipping_options: &[ShippingOption],
        error_message: Option<&str>,
    ) -> Result<bool, ClientError> {
        let request = if ok {
            functions::messages::SetBotShippingResults {
                query_id: shipping_query_id,
                error: None,
                // No empty list is sent.
                shipping_options: Some(
                    shipping_options
                        .iter()
                        .map(ShippingOption::to_raw)
                        .collect::<Vec<_>>(),
                )
                .filter(|o| !o.is_empty()),
            }
        } else {
            functions::messages::SetBotShippingResults {
                query_id: shipping_query_id,
                error: error_message.filter(|e| !e.is_empty()).map(str::to_string),
                shipping_options: None,
            }
        };
        self.invoke(&request).await
    }

    /// Answers a pre-checkout query: `success` to go on with the payment, else the error shown to
    /// the user.
    pub async fn answer_pre_checkout_query(
        &self,
        pre_checkout_query_id: i64,
        success: bool,
        error: Option<&str>,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::messages::SetBotPrecheckoutResults {
            success,
            query_id: pre_checkout_query_id,
            error: error.filter(|e| !e.is_empty()).map(str::to_string),
        })
        .await
    }

    /// Confirms a business bot connected to the account from another device.
    pub async fn confirm_business_connected_bot(
        &self,
        bot: impl Into<PeerRef>,
    ) -> Result<bool, ClientError> {
        let bot_id = input_user(self.resolve_peer(bot).await?)?;
        self.invoke(&functions::account::ConfirmBotConnection { bot_id })
            .await
    }
}

impl ShippingQuery {
    /// Answers the query.
    pub async fn answer(
        &self,
        client: &Client,
        ok: bool,
        shipping_options: &[ShippingOption],
        error_message: Option<&str>,
    ) -> Result<bool, ClientError> {
        client
            .answer_shipping_query(self.id, ok, shipping_options, error_message)
            .await
    }
}

impl PreCheckoutQuery {
    /// Answers the query.
    pub async fn answer(
        &self,
        client: &Client,
        success: bool,
        error: Option<&str>,
    ) -> Result<bool, ClientError> {
        client
            .answer_pre_checkout_query(self.id, success, error)
            .await
    }
}

/// Options of [`Client::set_business_account_profile_photo`]: a photo or a video.
#[derive(Debug, Clone, Default)]
pub struct SetBusinessAccountProfilePhotoOptions {
    /// A photo to upload.
    pub photo: Option<UploadSource>,
    /// A video to upload (square MPEG-4, up to 10 s).
    pub video: Option<UploadSource>,
    /// The second of the video shown as the photo.
    pub video_start_ts: Option<f64>,
    /// Set the public photo, shown to users the main one is hidden from.
    pub is_public: bool,
}

impl Client {
    /// The gifts of the business account (the connection is read
    /// first). `sort_by_value` sorts by price.
    pub async fn get_business_account_gifts(
        &self,
        business_connection_id: &str,
        options: GetChatGiftsOptions,
    ) -> Result<Vec<Gift>, ClientError> {
        let connection = self.get_business_connection(business_connection_id).await?;
        let total = match options.limit.unsigned_abs() {
            0 => i32::MAX as usize,
            n => n as usize,
        };
        let limit = total.min(100) as i32;
        let mut offset = options.offset;
        let mut out = Vec::new();
        loop {
            let peer = self.resolve_peer(connection.user.id).await?;
            let mut request = options.filter.request(peer, offset, limit);
            request.sort_by_value = options.sort_by_value;
            let enums::payments::SavedStarGifts::SavedStarGifts(r) = self
                .invoke_through(
                    Some(business_connection_id),
                    &request,
                    Some(self.method_sleep_threshold(PAGE_SLEEP_THRESHOLD)),
                )
                .await?;
            if r.gifts.is_empty() {
                return Ok(out);
            }
            let next_offset = r.next_offset;
            let users = users_by_id(r.users);
            let chats = chats_by_id(r.chats);
            // The whole page is parsed (its sticker set names read) before it gives the
            // gifts.
            let mut page: Vec<Gift> = r
                .gifts
                .iter()
                .map(|enums::SavedStarGift::SavedStarGift(g)| Gift::from_saved(g, &users, &chats))
                .collect();
            self.name_gifts(&mut page).await;
            for gift in page {
                out.push(gift);
                if out.len() >= total {
                    return Ok(out);
                }
            }
            match next_offset {
                Some(next) if !next.is_empty() => offset = next,
                _ => return Ok(out),
            }
        }
    }

    /// Deletes a regular gift of the business account without its Stars; the id is an owned
    /// gift id (as `craft_gift`'s).
    pub async fn delete_business_account_gift(
        &self,
        business_connection_id: &str,
        owned_gift_id: &str,
    ) -> Result<bool, ClientError> {
        let stargift = self.input_saved_star_gift(owned_gift_id).await?;
        self.invoke_with_business_connection(
            business_connection_id,
            &functions::payments::DeleteStarGift { stargift },
        )
        .await
    }

    /// Sets which gifts the business account accepts and whether it shows the gift button (the gift
    /// settings only, as TDLib sends them for bots).
    pub async fn set_business_account_gift_settings(
        &self,
        business_connection_id: &str,
        show_gift_button: bool,
        accepted_gift_types: AcceptedGiftTypes,
    ) -> Result<bool, ClientError> {
        let settings = types::GlobalPrivacySettings {
            archive_and_mute_new_noncontact_peers: false,
            keep_archived_unmuted: false,
            keep_archived_folders: false,
            hide_read_marks: false,
            new_noncontact_peers_require_premium: false,
            display_gifts_button: show_gift_button,
            noncontact_peers_paid_stars: None,
            disallowed_gifts: accepted_gift_types.to_raw(),
        };
        self.invoke_with_business_connection(
            business_connection_id,
            &functions::account::SetGlobalPrivacySettings {
                settings: settings.into(),
            },
        )
        .await?;
        Ok(true)
    }

    /// Sets the profile photo of the business account, a photo or a video: uploaded by the bot for
    /// the account, as TDLib does. A file that is not on disk is `InvalidArgument`, as is no photo
    /// and no video, both, or a start time without a video or below 0.
    pub async fn set_business_account_profile_photo(
        &self,
        business_connection_id: &str,
        options: SetBusinessAccountProfilePhotoOptions,
    ) -> Result<bool, ClientError> {
        let invalid = ClientError::InvalidArgument;
        if options.photo.is_none() == options.video.is_none() {
            return Err(invalid("Pass either a photo or a video"));
        }
        if let Some(start) = options.video_start_ts {
            if options.video.is_none() {
                return Err(invalid("video_start_ts can only be used with a video"));
            }
            if start < 0.0 {
                return Err(invalid("video_start_ts must not be negative"));
            }
        }
        for file in [&options.photo, &options.video].into_iter().flatten() {
            if let UploadSource::Path(path) = file {
                if !path.is_file() {
                    return Err(invalid(
                        "The file must be the path of a local file or bytes",
                    ));
                }
            }
        }
        let cached = lock(&self.inner.business_connections)
            .get(&business_connection_id.to_string())
            .cloned();
        let connection = match cached {
            Some(c) => c,
            None => self.get_business_connection(business_connection_id).await?,
        };
        let bot = input_user(self.resolve_peer(connection.user.id).await?)?;
        let file = match options.photo {
            Some(photo) => Some(self.save_file(photo, None).await?),
            None => None,
        };
        let video = match options.video {
            Some(video) => Some(self.save_file(video, None).await?),
            None => None,
        };
        self.invoke(&functions::photos::UploadProfilePhoto {
            fallback: options.is_public,
            bot: Some(bot),
            file,
            video,
            video_start_ts: options.video_start_ts,
            video_emoji_markup: None,
        })
        .await?;
        Ok(true)
    }
}

/// A request's hold on the gate of a connection id; the last holder takes the gate out of the
/// map, whether its request returned early, failed or was cancelled.
struct LookupGate<'a> {
    client: &'a Client,
    connection_id: &'a str,
    gate: Arc<tokio::sync::Mutex<()>>,
}

impl Drop for LookupGate<'_> {
    fn drop(&mut self) {
        let mut lookups = lock(&self.client.inner.business_connection_lookups);
        // Gates are cloned only under this lock: two holders (the map and this one) means no
        // request waits on it.
        if lookups
            .get(self.connection_id)
            .is_some_and(|gate| Arc::ptr_eq(gate, &self.gate) && Arc::strong_count(gate) == 2)
        {
            lookups.remove(self.connection_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ClientConfig;

    fn take<'a>(client: &'a Client, id: &'a str) -> LookupGate<'a> {
        LookupGate {
            client,
            connection_id: id,
            gate: lock(&client.inner.business_connection_lookups)
                .entry(id.to_string())
                .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
                .clone(),
        }
    }

    #[test]
    fn the_last_request_takes_the_gate_away() {
        let client = Client::new(ClientConfig::new("lookups", 1, "hash"));
        let count = || lock(&client.inner.business_connection_lookups).len();
        let first = take(&client, "a");
        let second = take(&client, "a");
        assert!(Arc::ptr_eq(&first.gate, &second.gate));
        drop(first);
        assert_eq!(count(), 1, "the second request still waits on it");
        drop(second);
        assert_eq!(count(), 0);
        // An early return or a cancelled request leaves nothing behind either.
        drop(take(&client, "b"));
        assert_eq!(count(), 0);
    }
}
