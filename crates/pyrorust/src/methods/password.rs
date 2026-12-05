//! The two-step verification password (pyrofork `methods/password`).

use pyrorust_crypto::{dh_mod_pow, password_hash};
use pyrorust_mtproto::encryption::random_bytes;
use pyrorust_tl::{enums, functions, types};

use crate::methods::auth::srp_check;
use crate::{Client, ClientError};

/// The new password's algorithm (the answer's with 32 random bytes more in
/// `salt1`) and its verifier `g ^ x mod p` (pyrofork's `new_algo` and
/// `new_password_hash`).
fn new_algo_and_hash(
    algo: &enums::PasswordKdfAlgo,
    password: &str,
) -> Result<(enums::PasswordKdfAlgo, Vec<u8>), ClientError> {
    let enums::PasswordKdfAlgo::PasswordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow(
        algo,
    ) = algo
    else {
        return Err(ClientError::UnexpectedAnswer("unknown password algorithm"));
    };
    let mut algo = algo.as_ref().clone();
    let mut salt = [0u8; 32];
    random_bytes(&mut salt)
        .map_err(|_| ClientError::Io("the system gave no random bytes".into()))?;
    algo.salt1.extend_from_slice(&salt);
    let x = password_hash(&algo.salt1, &algo.salt2, password.as_bytes());
    let verifier = dh_mod_pow(&algo.g.to_be_bytes(), &x, &algo.p)
        .map_err(|e| ClientError::Auth(e.to_string()))?;
    Ok((
        enums::PasswordKdfAlgo::PasswordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow(
            Box::new(algo),
        ),
        verifier.to_vec(),
    ))
}

impl Client {
    async fn password_settings(&self) -> Result<types::account::Password, ClientError> {
        let enums::account::Password::Password(p) =
            self.invoke(&functions::account::GetPassword {}).await?;
        Ok(*p)
    }

    /// Sets a two-step verification password, with a hint and a recovery
    /// email (pyrofork `enable_cloud_password`). An account with a password
    /// already is `InvalidArgument`.
    pub async fn enable_cloud_password(
        &self,
        password: &str,
        hint: &str,
        email: Option<&str>,
    ) -> Result<bool, ClientError> {
        let p = self.password_settings().await?;
        if p.has_password {
            return Err(ClientError::InvalidArgument(
                "There is already a cloud password enabled",
            ));
        }
        let (new_algo, hash) = new_algo_and_hash(&p.new_algo, password)?;
        self.invoke(&functions::account::UpdatePasswordSettings {
            password: enums::InputCheckPasswordSRP::InputCheckPasswordEmpty,
            new_settings: types::account::PasswordInputSettings {
                new_algo: Some(new_algo),
                new_password_hash: Some(hash),
                hint: Some(hint.to_owned()),
                email: email.map(str::to_owned),
                new_secure_settings: None,
            }
            .into(),
        })
        .await?;
        Ok(true)
    }

    /// Changes the two-step verification password (pyrofork
    /// `change_cloud_password`). An account without a password is
    /// `InvalidArgument`.
    pub async fn change_cloud_password(
        &self,
        current_password: &str,
        new_password: &str,
        new_hint: &str,
    ) -> Result<bool, ClientError> {
        let p = self.password_settings().await?;
        if !p.has_password {
            return Err(ClientError::InvalidArgument(
                "There is no cloud password to change",
            ));
        }
        let (new_algo, hash) = new_algo_and_hash(&p.new_algo, new_password)?;
        self.invoke(&functions::account::UpdatePasswordSettings {
            password: srp_check(&p, current_password)?,
            new_settings: types::account::PasswordInputSettings {
                new_algo: Some(new_algo),
                new_password_hash: Some(hash),
                hint: Some(new_hint.to_owned()),
                email: None,
                new_secure_settings: None,
            }
            .into(),
        })
        .await?;
        Ok(true)
    }

    /// Removes the two-step verification password (pyrofork
    /// `remove_cloud_password`). An account without a password is
    /// `InvalidArgument`.
    pub async fn remove_cloud_password(&self, password: &str) -> Result<bool, ClientError> {
        let p = self.password_settings().await?;
        if !p.has_password {
            return Err(ClientError::InvalidArgument(
                "There is no cloud password to remove",
            ));
        }
        self.invoke(&functions::account::UpdatePasswordSettings {
            password: srp_check(&p, password)?,
            new_settings: types::account::PasswordInputSettings {
                new_algo: Some(enums::PasswordKdfAlgo::PasswordKdfAlgoUnknown),
                new_password_hash: Some(Vec::new()),
                hint: Some(String::new()),
                email: None,
                new_secure_settings: None,
            }
            .into(),
        })
        .await?;
        Ok(true)
    }
}
