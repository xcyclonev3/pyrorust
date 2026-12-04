//! Business connections (port of pyrofork `get_business_connection` and of
//! the business routing of `Client.invoke`: `read_business_connection`,
//! `business_connection_session`).

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pyrorust_session::{InvocationError, Session};
use pyrorust_tl::{enums, functions, types, RemoteCall};

use crate::client::lock;
use crate::types::BotBusinessConnection;
use crate::{Client, ClientError};

/// A connection that can't be read is not asked for again before this
/// (pyrofork `UNREADABLE_CONNECTION_SECONDS`).
const UNREADABLE_CONNECTION: Duration = Duration::from_secs(60);

impl Client {
    /// Reads a business connection of the bot (pyrofork
    /// `get_business_connection`), and keeps it for the requests through it.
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

    /// pyrofork `read_business_connection`: the connection, read once for
    /// all the requests waiting for it; `None` when Telegram refuses to tell
    /// (not asked again for a minute).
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
        let gate = lock(&self.inner.business_connection_lookups)
            .entry(connection_id.to_string())
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone();
        let _reading = gate.lock().await;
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
                lock(&self.inner.unreadable_business_connections).insert(
                    connection_id.to_string(),
                    Instant::now() + UNREADABLE_CONNECTION,
                );
                Ok(None)
            }
            Err(ClientError::UnexpectedAnswer(_)) => Ok(None),
            Err(e) => Err(e),
        };
        lock(&self.inner.business_connection_lookups).remove(connection_id);
        result
    }

    /// pyrofork `business_connection_session`: the session of the
    /// connection's data center; the client's own when it is there, or when
    /// the connection can't be read (Telegram then answers about the
    /// connection itself).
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

    /// Runs `request` on behalf of the business account of a connection
    /// (pyrofork `invoke(..., business_connection_id=...)`): wrapped in
    /// invokeWithBusinessConnection and sent to the connection's data
    /// center, as TDLib does.
    pub async fn invoke_with_business_connection<R: RemoteCall>(
        &self,
        business_connection_id: &str,
        request: &R,
    ) -> Result<R::Return, ClientError> {
        self.invoke_through(Some(business_connection_id), request, None)
            .await
    }

    /// `request` through the business connection when there is one (what
    /// pyrofork's methods do with `business_connection_id`), else as it is.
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
        self.invoke_on(&session, &wrapped, sleep_threshold).await
    }

    /// pyrofork `utils.get_business_media`: a file to upload (or a URL) is
    /// made a photo or a document first with messages.uploadMedia, on the
    /// client's data center where its parts are, and sent by id to the
    /// connection's data center, which doesn't have them. Other media are
    /// sent as they are.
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
