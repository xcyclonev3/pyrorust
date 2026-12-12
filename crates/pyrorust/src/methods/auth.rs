//! Login methods and the interactive login flow, with the questions asked
//! through [`LoginInput`] instead of the terminal.

use std::future::Future;
use std::pin::Pin;

use pyrorust_crypto::{srp_answer, SrpParams};
use pyrorust_errors::{RpcError, RpcErrorKind};
use pyrorust_mtproto::encryption::random_bytes;
use pyrorust_session::InvocationError;
use pyrorust_tl::{enums, functions, types};

use crate::methods::bots::{accepted_url, url_auth_info};
use crate::types::{
    ActiveSessions, AuthorizationResult, FirebasePnvIntent, LoginToken, LoginUrlInfo,
    OauthLinkInfo, QrCodeLogin, SentCode, TermsOfService, User,
};
use crate::utils::{quote, unquote, unquote_plus};
use crate::{Client, ClientError};

/// A boxed future, for [`LoginInput`] implementations.
pub type LoginFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, ClientError>> + Send + 'a>>;

/// Answers the questions of a user login ([`Client::authorize`]): phone number, code and
/// password.
pub trait LoginInput: Send + Sync {
    /// The phone number to log in with.
    fn phone_number(&self) -> LoginFuture<'_, String>;
    /// The confirmation code, sent as `sent` tells.
    fn code<'a>(&'a self, sent: &'a SentCode) -> LoginFuture<'a, String>;
    /// The two-step verification password (`hint` is its hint, maybe empty).
    fn password<'a>(&'a self, hint: &'a str) -> LoginFuture<'a, String>;
    /// Telegram rejected an answer (bad phone number, code or password).
    /// `Ok(())` asks the question again (the default); an error ends the
    /// login with it.
    fn rejected(&self, error: ClientError) -> Result<(), ClientError> {
        tracing::info!(error = %error, "login answer rejected");
        Ok(())
    }
}

/// Fixed answers (e.g. for test accounts): a rejected answer ends the login with its error.
#[derive(Clone, Default)]
pub struct StaticLogin {
    /// The phone number.
    pub phone_number: String,
    /// The confirmation code.
    pub phone_code: String,
    /// The two-step verification password, if the account has one.
    pub password: Option<String>,
}

impl std::fmt::Debug for StaticLogin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StaticLogin").finish_non_exhaustive()
    }
}

impl LoginInput for StaticLogin {
    fn phone_number(&self) -> LoginFuture<'_, String> {
        Box::pin(async move { Ok(self.phone_number.clone()) })
    }

    fn code<'a>(&'a self, _sent: &'a SentCode) -> LoginFuture<'a, String> {
        Box::pin(async move { Ok(self.phone_code.clone()) })
    }

    fn password<'a>(&'a self, _hint: &'a str) -> LoginFuture<'a, String> {
        Box::pin(async move {
            self.password.clone().ok_or(ClientError::LoginRequired(
                "the account has a password and none was given",
            ))
        })
    }

    fn rejected(&self, error: ClientError) -> Result<(), ClientError> {
        Err(error)
    }
}

/// Asks the login's questions on the terminal, as pyrofork does: the phone number, the code and
/// the password are read from standard input, one line each. A rejected answer is printed to
/// standard error and asked again.
#[derive(Clone, Copy, Debug, Default)]
pub struct ConsoleLogin;

fn read_line(question: String) -> LoginFuture<'static, String> {
    Box::pin(async move {
        tokio::task::spawn_blocking(move || {
            use std::io::Write;
            let mut stdout = std::io::stdout().lock();
            stdout.write_all(question.as_bytes())?;
            stdout.flush()?;
            let mut line = String::new();
            if std::io::stdin().read_line(&mut line)? == 0 {
                return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof));
            }
            Ok(line.trim().to_string())
        })
        .await
        .map_err(|e| ClientError::Io(e.to_string()))?
        .map_err(|e| ClientError::Io(e.to_string()))
    })
}

impl LoginInput for ConsoleLogin {
    fn phone_number(&self) -> LoginFuture<'_, String> {
        read_line("Enter phone number: ".into())
    }

    fn code<'a>(&'a self, sent: &'a SentCode) -> LoginFuture<'a, String> {
        read_line(format!(
            "The confirmation code has been sent via {}\nEnter confirmation code: ",
            sent.kind.description()
        ))
    }

    fn password<'a>(&'a self, hint: &'a str) -> LoginFuture<'a, String> {
        read_line(format!("Password hint: {hint}\nEnter password: "))
    }

    fn rejected(&self, error: ClientError) -> Result<(), ClientError> {
        eprintln!("{error}");
        Ok(())
    }
}

/// The phone number without the spaces and `+` around it.
fn clean_phone(phone_number: &str) -> String {
    phone_number
        .trim_matches(|c| c == ' ' || c == '+')
        .to_string()
}

/// Whether an error is a 400: a wrong answer to ask again.
fn is_bad_request(error: &ClientError) -> bool {
    error.rpc().is_some_and(|e| e.code == 400)
}

fn is_rpc(error: &ClientError, kind: RpcErrorKind) -> bool {
    error.rpc().is_some_and(|e| e.is(kind))
}

impl Client {
    /// Sends a login code, following PHONE_MIGRATE / NETWORK_MIGRATE to the account's data center.
    pub async fn send_code(&self, phone_number: &str) -> Result<SentCode, ClientError> {
        let phone_number = clean_phone(phone_number);
        let mut migrations = 0;
        loop {
            let request = functions::auth::SendCode {
                phone_number: phone_number.clone(),
                api_id: self.config().api_id,
                api_hash: self.config().api_hash.clone(),
                settings: types::CodeSettings {
                    allow_flashcall: false,
                    current_number: false,
                    allow_app_hash: false,
                    allow_missed_call: false,
                    allow_firebase: false,
                    unknown_number: false,
                    logout_tokens: None,
                    token: None,
                    app_sandbox: None,
                }
                .into(),
            };
            match self.invoke(&request).await {
                Ok(sent) => return sent_code(sent),
                Err(e) => match crate::client::migration_dc(
                    &e,
                    &[RpcErrorKind::PhoneMigrate, RpcErrorKind::NetworkMigrate],
                ) {
                    Some(dc) if migrations < crate::client::MAX_MIGRATIONS => {
                        migrations += 1;
                        self.switch_dc(dc).await?;
                    }
                    _ => return Err(e),
                },
            }
        }
    }

    /// Sends the code again, the next way.
    pub async fn resend_code(
        &self,
        phone_number: &str,
        phone_code_hash: &str,
    ) -> Result<SentCode, ClientError> {
        let sent = self
            .invoke(&functions::auth::ResendCode {
                phone_number: clean_phone(phone_number),
                phone_code_hash: phone_code_hash.to_string(),
                reason: None,
            })
            .await?;
        sent_code(sent)
    }

    /// Logs a user in with the code.
    ///
    /// Fails with `SESSION_PASSWORD_NEEDED` when the account has a password
    /// ([`Client::check_password`] next), and with `PHONE_NUMBER_UNOCCUPIED`
    /// for numbers without an account (third-party apps cannot sign up).
    pub async fn sign_in(
        &self,
        phone_number: &str,
        phone_code_hash: &str,
        phone_code: &str,
    ) -> Result<User, ClientError> {
        let answer = self
            .invoke(&functions::auth::SignIn {
                phone_number: clean_phone(phone_number),
                phone_code_hash: phone_code_hash.to_string(),
                phone_code: Some(phone_code.to_string()),
                email_verification: None,
            })
            .await?;
        self.authorized(answer, "auth.signIn")
    }

    /// The hint of the two-step verification password.
    pub async fn get_password_hint(&self) -> Result<String, ClientError> {
        let enums::account::Password::Password(p) =
            self.invoke(&functions::account::GetPassword {}).await?;
        Ok(p.hint.unwrap_or_default())
    }

    /// The SRP proof of the two-step verification password, with the account's current parameters.
    pub(crate) async fn password_check(
        &self,
        password: &str,
    ) -> Result<enums::InputCheckPasswordSRP, ClientError> {
        let enums::account::Password::Password(p) =
            self.invoke(&functions::account::GetPassword {}).await?;
        srp_check(&p, password)
    }

    /// Completes a login with the two-step verification password, proving it with SRP.
    pub async fn check_password(&self, password: &str) -> Result<User, ClientError> {
        let password = self.password_check(password).await?;
        let authorization = self
            .invoke(&functions::auth::CheckPassword { password })
            .await?;
        self.authorized(authorization, "auth.checkPassword")
    }

    /// Emails a password recovery code; returns the email pattern.
    pub async fn send_recovery_code(&self) -> Result<String, ClientError> {
        let enums::auth::PasswordRecovery::PasswordRecovery(r) = self
            .invoke(&functions::auth::RequestPasswordRecovery {})
            .await?;
        Ok(r.email_pattern)
    }

    /// Logs in with an emailed recovery code, removing the password.
    pub async fn recover_password(&self, recovery_code: &str) -> Result<User, ClientError> {
        let authorization = self
            .invoke(&functions::auth::RecoverPassword {
                code: recovery_code.to_string(),
                new_settings: None,
            })
            .await?;
        self.authorized(authorization, "auth.recoverPassword")
    }

    /// Logs out, stops the client and deletes the session file.
    pub async fn log_out(&self) -> Result<(), ClientError> {
        self.invoke(&functions::auth::LogOut {}).await?;
        self.stop().await;
        if let Some(path) = self.session_file() {
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    return Err(ClientError::Storage(
                        pyrorust_storage::StorageError::Database(e.to_string()),
                    ))
                }
            }
        }
        Ok(())
    }

    /// The interactive login (bot token first, if configured): phone
    /// number, code, then password if the account has one. Wrong answers (400 errors) are reported
    /// to `input` and asked again.
    pub async fn authorize(&self, input: &dyn LoginInput) -> Result<User, ClientError> {
        if let Some(token) = self.config().bot_token.clone() {
            return self.sign_in_bot(&token).await;
        }
        let (phone_number, sent) = loop {
            let phone_number = input.phone_number().await?;
            match self.send_code(&phone_number).await {
                Ok(sent) => break (phone_number, sent),
                Err(e) if is_bad_request(&e) => input.rejected(e)?,
                Err(e) => return Err(e),
            }
        };
        tracing::info!(
            "the confirmation code has been sent via {}",
            sent.kind.description()
        );
        loop {
            let code = input.code(&sent).await?;
            match self
                .sign_in(&phone_number, &sent.phone_code_hash, &code)
                .await
            {
                Ok(user) => return Ok(user),
                Err(e) if is_rpc(&e, RpcErrorKind::SessionPasswordNeeded) => break,
                Err(e) if is_rpc(&e, RpcErrorKind::PhoneNumberUnoccupied) => return Err(e),
                Err(e) if is_bad_request(&e) => input.rejected(e)?,
                Err(e) => return Err(e),
            }
        }
        loop {
            let hint = self.get_password_hint().await?;
            let password = input.password(&hint).await?;
            match self.check_password(&password).await {
                Ok(user) => return Ok(user),
                Err(e) if is_bad_request(&e) => input.rejected(e)?,
                Err(e) => return Err(e),
            }
        }
    }

    /// Stores the account of an `auth.Authorization` (user logins).
    fn authorized(
        &self,
        answer: enums::auth::Authorization,
        request: &str,
    ) -> Result<User, ClientError> {
        let a = match answer {
            enums::auth::Authorization::Authorization(a) => a,
            enums::auth::Authorization::AuthorizationSignUpRequired(_) => {
                // PhoneNumberUnoccupied: apps cannot sign up.
                let error = RpcError::new(400, "PHONE_NUMBER_UNOCCUPIED").caused_by(request);
                return Err(ClientError::Invocation(InvocationError::Rpc(error)));
            }
        };
        let user = User::from_raw(&a.user).ok_or(ClientError::UnexpectedAnswer("empty user"))?;
        self.fetch_peers(std::slice::from_ref(&a.user), &[])?;
        self.with_storage(|s| {
            s.set_user_id(Some(user.id))?;
            s.set_is_bot(Some(false))
        })??;
        Ok(user)
    }

    /// What to do with an external link the user opened, as [`Client::get_login_url_info`] does for
    /// login buttons.
    pub async fn get_external_link_info(&self, link: &str) -> Result<LoginUrlInfo, ClientError> {
        let request = functions::messages::RequestUrlAuth {
            peer: None,
            msg_id: None,
            button_id: None,
            url: Some(link.to_string()),
            in_app_origin: None,
        };
        url_auth_info(self.invoke(&request).await, link.to_string())
    }

    /// The URL that logs the user in on the website of an external link, `None` when only a
    /// notification about the login has to be shown (see [`Client::get_external_link_info`] first).
    pub async fn get_external_link(
        &self,
        link: &str,
        allow_write_access: bool,
        allow_phone_number_access: bool,
    ) -> Result<Option<String>, ClientError> {
        let result = self
            .invoke(&functions::messages::AcceptUrlAuth {
                write_allowed: allow_write_access,
                share_phone_number: allow_phone_number_access,
                peer: None,
                msg_id: None,
                button_id: None,
                url: Some(link.to_string()),
                match_code: None,
                tonconnect_session: None,
            })
            .await?;
        accepted_url(result, link.to_string())
    }

    /// What an OAuth link asks: a website or app that wants the user to log in with the account.
    /// The link is `tg://oauth?token=…` or `tg://resolve?domain=oauth&startapp=…`, written again as
    /// Telegram takes it; others are `InvalidArgument` before any request. An answer that is no
    /// request is `UrlExpired` (400 URL_EXPIRED), as in TDLib.
    pub async fn get_oauth_link_info(
        &self,
        url: &str,
        in_app_origin: Option<&str>,
    ) -> Result<OauthLinkInfo, ClientError> {
        let url = oauth_link(url)?;
        let result = self
            .invoke(&functions::messages::RequestUrlAuth {
                peer: None,
                msg_id: None,
                button_id: None,
                url: Some(url.clone()),
                in_app_origin: in_app_origin.filter(|o| !o.is_empty()).map(str::to_string),
            })
            .await?;
        match result {
            enums::UrlAuthResult::UrlAuthResultRequest(r) => Ok(OauthLinkInfo::from_raw(&r, &url)),
            _ => {
                let error = RpcError::new(400, "URL_EXPIRED").caused_by("messages.RequestUrlAuth");
                Err(ClientError::Invocation(InvocationError::Rpc(error)))
            }
        }
    }

    /// Accepts the login request of an OAuth link (`url` as [`OauthLinkInfo::url`]): the URL to
    /// open, `None` when there is none.
    pub async fn accept_oauth_request(
        &self,
        url: &str,
        match_code: Option<&str>,
        allow_write_access: bool,
        allow_phone_number_access: bool,
    ) -> Result<Option<String>, ClientError> {
        let result = self
            .invoke(&functions::messages::AcceptUrlAuth {
                write_allowed: allow_write_access,
                share_phone_number: allow_phone_number_access,
                peer: None,
                msg_id: None,
                button_id: None,
                url: Some(url.to_string()),
                match_code: match_code.map(str::to_string),
                tonconnect_session: None,
            })
            .await?;
        accepted_url(result, url.to_string())
    }

    /// Declines the login request of an OAuth link.
    pub async fn decline_oauth_request(&self, url: &str) -> Result<bool, ClientError> {
        self.invoke(&functions::messages::DeclineUrlAuth {
            url: url.to_string(),
        })
        .await
    }

    /// Whether `match_code` is the code the website of an OAuth link shows.
    pub async fn check_oauth_request_match_code(
        &self,
        url: &str,
        match_code: &str,
    ) -> Result<bool, ClientError> {
        self.invoke(&functions::messages::CheckUrlAuthMatchCode {
            url: url.to_string(),
            match_code: match_code.to_string(),
        })
        .await
    }

    /// Begins a login with Firebase phone number verification, following PHONE_MIGRATE /
    /// NETWORK_MIGRATE to the account's data center as [`Client::send_code`].
    pub async fn init_firebase_pnv_login(
        &self,
        except_ids: Option<&[i64]>,
    ) -> Result<FirebasePnvIntent, ClientError> {
        let mut migrations = 0;
        loop {
            let request = functions::auth::InitFirebasePnvLogin {
                // pyrogram leaves an empty list out.
                except_ids: except_ids.filter(|e| !e.is_empty()).map(<[i64]>::to_vec),
                api_id: self.config().api_id,
                api_hash: self.config().api_hash.clone(),
            };
            match self.invoke(&request).await {
                Ok(intent) => return Ok(FirebasePnvIntent::from_raw(&intent)),
                Err(e) => match crate::client::migration_dc(
                    &e,
                    &[RpcErrorKind::PhoneMigrate, RpcErrorKind::NetworkMigrate],
                ) {
                    Some(dc) if migrations < crate::client::MAX_MIGRATIONS => {
                        migrations += 1;
                        self.switch_dc(dc).await?;
                    }
                    _ => return Err(e),
                },
            }
        }
    }

    /// Ends a login with Firebase phone number verification with the token Google gave.
    pub async fn finish_firebase_pnv_login(
        &self,
        google_token: &str,
    ) -> Result<AuthorizationResult, ClientError> {
        let answer = self
            .invoke(&functions::auth::FinishFirebasePnvLogin {
                google_token: google_token.to_string(),
            })
            .await?;
        self.authorization_result(answer, "auth.FinishFirebasePnvLogin")
    }

    /// Signs up the number of a Firebase login that has no account yet.
    pub async fn firebase_pnv_sign_up(
        &self,
        first_name: &str,
        last_name: &str,
        disable_notification: bool,
    ) -> Result<AuthorizationResult, ClientError> {
        let answer = self
            .invoke(&functions::auth::FirebasePnvSignUp {
                no_joined_notifications: disable_notification,
                first_name: first_name.to_string(),
                last_name: last_name.to_string(),
            })
            .await?;
        self.authorization_result(answer, "auth.FirebasePnvSignUp")
    }

    /// The account, stored, or the terms of service to accept before signing up.
    fn authorization_result(
        &self,
        answer: enums::auth::Authorization,
        request: &str,
    ) -> Result<AuthorizationResult, ClientError> {
        match answer {
            enums::auth::Authorization::AuthorizationSignUpRequired(s) => {
                Ok(AuthorizationResult::SignUpRequired(
                    s.terms_of_service.as_ref().map(TermsOfService::from_raw),
                ))
            }
            answer => Ok(AuthorizationResult::Authorized(Box::new(
                self.authorized(answer, request)?,
            ))),
        }
    }

    /// Logs in with a QR code: a token to show as a QR code, or the account once a logged-in app
    /// scanned it, following the account to its data center.
    pub async fn sign_in_qrcode(&self) -> Result<QrCodeLogin, ClientError> {
        let answer = self
            .invoke(&functions::auth::ExportLoginToken {
                api_id: self.config().api_id,
                api_hash: self.config().api_hash.clone(),
                except_ids: Vec::new(),
            })
            .await?;
        let success = match answer {
            enums::auth::LoginToken::LoginToken(t) => {
                return Ok(QrCodeLogin::Token(LoginToken::from_raw(&t)));
            }
            enums::auth::LoginToken::LoginTokenSuccess(s) => s,
            enums::auth::LoginToken::LoginTokenMigrateTo(m) => {
                self.switch_dc(m.dc_id).await?;
                let imported = self
                    .invoke(&functions::auth::ImportLoginToken { token: m.token })
                    .await?;
                match imported {
                    enums::auth::LoginToken::LoginTokenSuccess(s) => s,
                    _ => {
                        return Err(ClientError::UnexpectedAnswer(
                            "Unknown response type from Telegram API",
                        ))
                    }
                }
            }
        };
        Ok(QrCodeLogin::Authorized(Box::new(self.authorized(
            success.authorization,
            "auth.ExportLoginToken",
        )?)))
    }

    /// The sessions logged in to the account.
    pub async fn get_active_sessions(&self) -> Result<ActiveSessions, ClientError> {
        let authorizations = self
            .invoke(&functions::account::GetAuthorizations {})
            .await?;
        Ok(ActiveSessions::from_raw(&authorizations))
    }

    /// Refuses the login of a website by its web token.
    pub async fn dismiss_web_token(&self, token: &str) -> Result<bool, ClientError> {
        self.invoke(&functions::auth::CancelWebTokenAuthorization {
            web_auth_token: token.to_string(),
        })
        .await
    }
}

/// An OAuth link as Telegram takes it, from `tg:` links (the fragment left out, the first value of
/// each argument).
pub(crate) fn oauth_link(url: &str) -> Result<String, ClientError> {
    let link = url.split('#').next().unwrap_or_default();
    let scheme: String = link.chars().take(3).collect();
    if let Some(rest) = link.get(3..).filter(|_| scheme.to_lowercase() == "tg:") {
        let rest = rest.strip_prefix("//").unwrap_or(rest);
        let rest = rest.strip_prefix('/').unwrap_or(rest);
        let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
        let path = unquote(path);
        let mut path: Vec<&str> = path.split('/').collect();
        while path.last().is_some_and(|p| p.is_empty()) {
            path.pop();
        }
        let args: Vec<(String, String)> = query
            .split('&')
            .map(|arg| {
                let (key, value) = arg.split_once('=').unwrap_or((arg, ""));
                (unquote_plus(key), unquote_plus(value))
            })
            .collect();
        // The first value of an argument.
        let arg = |name: &str| {
            args.iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.as_str())
                .filter(|v| !v.is_empty())
        };
        if path == ["oauth"] {
            if let Some(token) = arg("token") {
                return Ok(format!("tg://oauth?token={}", quote(token)));
            }
        }
        if path == ["resolve"] && arg("domain") == Some("oauth") && arg("post").is_none() {
            if let Some(app) = arg("startapp") {
                return Ok(format!("tg://resolve?domain=oauth&startapp={}", quote(app)));
            }
        }
    }
    Err(ClientError::InvalidArgument("Invalid OAuth URL specified"))
}

/// The code of an `auth.SentCode` answer.
fn sent_code(sent: enums::auth::SentCode) -> Result<SentCode, ClientError> {
    match sent {
        enums::auth::SentCode::SentCode(s) => Ok(SentCode::from_raw(&s)),
        // Only for logins with future_auth_tokens, which this client never sends.
        enums::auth::SentCode::SentCodeSuccess(_) => Err(ClientError::UnexpectedAnswer(
            "auth.sentCodeSuccess without a future auth token",
        )),
        enums::auth::SentCode::SentCodePaymentRequired(_) => Err(ClientError::UnexpectedAnswer(
            "auth.sentCodePaymentRequired: this number needs Telegram Premium to log in",
        )),
    }
}

/// The SRP proof of the two-step verification password with the parameters of an account.password
/// answer.
pub(crate) fn srp_check(
    p: &types::account::Password,
    password: &str,
) -> Result<enums::InputCheckPasswordSRP, ClientError> {
    let (Some(algo), Some(srp_b), Some(srp_id)) = (&p.current_algo, &p.srp_B, p.srp_id) else {
        return Err(ClientError::UnexpectedAnswer("the account has no password"));
    };
    let enums::PasswordKdfAlgo::PasswordKdfAlgoSHA256SHA256PBKDF2HMACSHA512iter100000SHA256ModPow(
        algo,
    ) = algo
    else {
        return Err(ClientError::UnexpectedAnswer("unknown password algorithm"));
    };
    let params = SrpParams {
        salt1: &algo.salt1,
        salt2: &algo.salt2,
        g: algo.g,
        p: &algo.p,
        srp_b,
    };
    let answer = srp_answer(&params, password.as_bytes(), || {
        let mut a = [0u8; 256];
        random_bytes(&mut a).map_err(|_| pyrorust_crypto::CryptoError::EmptyData)?;
        Ok(a)
    })
    .map_err(|e| ClientError::Auth(e.to_string()))?;
    Ok(types::InputCheckPasswordSRP {
        srp_id,
        A: answer.a.to_vec(),
        M1: answer.m1.to_vec(),
    }
    .into())
}
