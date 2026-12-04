//! Creating an authorization key for a data center, with retries
//! (pyrofork `Auth.create`: up to 5 retries, a new connection each time).

use std::time::Duration;

use pyrorust_crypto::{RsaPublicKey, SERVER_PUBLIC_KEYS};
use pyrorust_mtproto::auth::{generate_auth_key_with_keys, AuthError, GeneratedKey};
use pyrorust_mtproto::connection::{connect, ConnectionError};

use crate::session::{address_of, SessionConfig};

/// Creates a key for the session's data center with Telegram's server keys
/// (5 retries, one second apart, like pyrofork).
pub async fn create_auth_key(config: &SessionConfig) -> Result<GeneratedKey, AuthError> {
    create_auth_key_with_keys(config, &SERVER_PUBLIC_KEYS, 5, Duration::from_secs(1)).await
}

/// [`create_auth_key`] with explicit server keys, retries and delay (tests, test servers).
pub async fn create_auth_key_with_keys(
    config: &SessionConfig,
    keys: &[RsaPublicKey],
    retries: u32,
    delay: Duration,
) -> Result<GeneratedKey, AuthError> {
    let address = address_of(config).map_err(|e| {
        AuthError::Connection(ConnectionError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            e.to_string(),
        )))
    })?;
    let mut retries_left = retries;
    loop {
        let attempt = async {
            let (mut reader, mut writer) = connect(&address, &config.connection).await?;
            let result = generate_auth_key_with_keys(&mut reader, &mut writer, keys).await;
            let _ = writer.close().await;
            result
        };
        match attempt.await {
            Ok(key) => return Ok(key),
            Err(e) if retries_left > 0 => {
                tracing::info!(error = %e, retries_left, "auth key creation failed, retrying");
                retries_left -= 1;
                tokio::time::sleep(delay).await;
            }
            Err(e) => return Err(e),
        }
    }
}
