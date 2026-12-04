//! Utility methods (port of pyrogram/methods/utilities: export_session_string,
//! ping, restart; start/stop/add_handler live on the client itself).

use std::time::{Duration, Instant};

use pyrorust_tl::functions;

use crate::types::User;
use crate::{Client, ClientError};

impl Client {
    /// The session as a pyrofork-compatible session string (pyrofork
    /// `export_session_string`). It grants full access to the account: keep it secret.
    pub fn export_session_string(&self) -> Result<String, ClientError> {
        Ok(self.with_storage(|s| s.export_session_string())??)
    }

    /// Round-trip time of a `ping` to the server (pyrofork `ping`, which returns milliseconds).
    pub async fn ping(&self) -> Result<Duration, ClientError> {
        let mut id = [0u8; 8];
        // Any id will do: a failure of the random source keeps zeros.
        let _ = pyrorust_mtproto::encryption::random_bytes(&mut id);
        let started = Instant::now();
        self.invoke(&functions::Ping {
            ping_id: i64::from_le_bytes(id),
        })
        .await?;
        Ok(started.elapsed())
    }

    /// Stops and starts again (pyrofork `restart`). As with [`Client::stop`],
    /// the handlers are removed: add them again afterwards.
    pub async fn restart(&self) -> Result<User, ClientError> {
        self.stop().await;
        self.start().await
    }
}
