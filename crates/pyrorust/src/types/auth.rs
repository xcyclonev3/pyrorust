//! Login types and the account's sessions (`ActiveSession`, `ActiveSessions`), OAuth links
//! (`OauthLinkInfo`) and Firebase logins (`FirebasePnvIntent`, `TermsOfService`,
//! `AuthorizationResult`), and QR code logins (`LoginToken`, `QrCodeLogin`).

use pyrorust_tl::enums;

/// How the confirmation code was sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SentCodeType {
    /// In the Telegram app.
    App,
    /// By SMS.
    Sms,
    /// By a phone call telling the code.
    Call,
    /// By a flash call, closed at once.
    FlashCall,
    /// By a missed call: the code is the last digits of the calling number.
    MissedCall,
    /// By Fragment SMS.
    FragmentSms,
    /// By email.
    EmailCode,
    /// By SMS after a Firebase verification (official apps only).
    FirebaseSms,
    /// By SMS, as a word.
    SmsWord,
    /// By SMS, as a phrase.
    SmsPhrase,
    /// Not sent: a login email must be set up first.
    SetUpEmailRequired,
}

impl SentCodeType {
    /// The type of a raw `auth.SentCodeType`.
    pub fn from_raw(raw: &enums::auth::SentCodeType) -> SentCodeType {
        use enums::auth::SentCodeType as R;
        match raw {
            R::SentCodeTypeApp(_) => SentCodeType::App,
            R::SentCodeTypeSms(_) => SentCodeType::Sms,
            R::SentCodeTypeCall(_) => SentCodeType::Call,
            R::SentCodeTypeFlashCall(_) => SentCodeType::FlashCall,
            R::SentCodeTypeMissedCall(_) => SentCodeType::MissedCall,
            R::SentCodeTypeFragmentSms(_) => SentCodeType::FragmentSms,
            R::SentCodeTypeEmailCode(_) => SentCodeType::EmailCode,
            R::SentCodeTypeFirebaseSms(_) => SentCodeType::FirebaseSms,
            R::SentCodeTypeSmsWord(_) => SentCodeType::SmsWord,
            R::SentCodeTypeSmsPhrase(_) => SentCodeType::SmsPhrase,
            R::SentCodeTypeSetUpEmailRequired(_) => SentCodeType::SetUpEmailRequired,
        }
    }

    /// How the code was sent, in words.
    pub fn description(self) -> &'static str {
        match self {
            SentCodeType::App => "Telegram app",
            SentCodeType::Sms => "SMS",
            SentCodeType::Call => "phone call",
            SentCodeType::FlashCall => "phone flash call",
            SentCodeType::MissedCall => {
                "phone missed call (the code is the last digits of the calling number)"
            }
            SentCodeType::FragmentSms => "Fragment SMS",
            SentCodeType::EmailCode => "email code",
            SentCodeType::FirebaseSms => "SMS (after a Firebase verification)",
            SentCodeType::SmsWord => "SMS, as a word",
            SentCodeType::SmsPhrase => "SMS, as a phrase",
            SentCodeType::SetUpEmailRequired => "nothing yet: a login email must be set up first",
        }
    }
}

/// How the next code would be sent by `resend_code`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NextCodeType {
    /// By SMS.
    Sms,
    /// By a phone call.
    Call,
    /// By a flash call.
    FlashCall,
    /// By a missed call.
    MissedCall,
    /// By Fragment SMS.
    FragmentSms,
}

impl NextCodeType {
    /// The type of a raw `auth.CodeType`.
    pub fn from_raw(raw: &enums::auth::CodeType) -> NextCodeType {
        use enums::auth::CodeType as R;
        match raw {
            R::CodeTypeSms => NextCodeType::Sms,
            R::CodeTypeCall => NextCodeType::Call,
            R::CodeTypeFlashCall => NextCodeType::FlashCall,
            R::CodeTypeMissedCall => NextCodeType::MissedCall,
            R::CodeTypeFragmentSms => NextCodeType::FragmentSms,
        }
    }
}

/// A sent confirmation code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentCode {
    /// How it was sent.
    pub kind: SentCodeType,
    /// Identifies the code in `sign_in` and `resend_code`.
    pub phone_code_hash: String,
    /// How `resend_code` would send the next one.
    pub next_type: Option<NextCodeType>,
    /// Seconds to wait before `resend_code`.
    pub timeout: Option<i32>,
    /// The number of digits of the code, for the ways that tell it (app, SMS, call, missed call, email, Fragment, Firebase).
    pub length: Option<i32>,
}

impl SentCode {
    /// Parses a raw `auth.sentCode`.
    pub fn from_raw(raw: &pyrorust_tl::types::auth::SentCode) -> SentCode {
        SentCode {
            kind: SentCodeType::from_raw(&raw.r#type),
            phone_code_hash: raw.phone_code_hash.clone(),
            next_type: raw.next_type.as_ref().map(NextCodeType::from_raw),
            timeout: raw.timeout,
            length: code_length(&raw.r#type),
        }
    }
}

/// The `length` of a raw `auth.SentCodeType`, when it has one.
fn code_length(raw: &enums::auth::SentCodeType) -> Option<i32> {
    use enums::auth::SentCodeType as R;
    match raw {
        R::SentCodeTypeApp(t) => Some(t.length),
        R::SentCodeTypeSms(t) => Some(t.length),
        R::SentCodeTypeCall(t) => Some(t.length),
        R::SentCodeTypeMissedCall(t) => Some(t.length),
        R::SentCodeTypeEmailCode(t) => Some(t.length),
        R::SentCodeTypeFragmentSms(t) => Some(t.length),
        R::SentCodeTypeFirebaseSms(t) => Some(t.length),
        _ => None,
    }
}

/// A date, `None` for 0.
fn time(date: i32) -> Option<i32> {
    (date != 0).then_some(date)
}

/// A session logged in to the account.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActiveSession {
    /// Its id.
    pub id: i64,
    /// The device's model.
    pub device_model: String,
    /// The device's platform.
    pub platform: String,
    /// The version of its operating system.
    pub system_version: String,
    /// The API id of the application.
    pub api_id: i32,
    /// The application's name.
    pub application_name: String,
    /// The application's version.
    pub application_version: String,
    /// When it logged in.
    pub log_in_date: Option<i32>,
    /// When it was last used.
    pub last_active_date: Option<i32>,
    /// Its IP address.
    pub ip_address: String,
    /// Where it was last used (the region).
    pub location: String,
    /// The country of that place.
    pub country: String,
    /// This session.
    pub is_current: bool,
    /// The two-step verification password is still to be given.
    pub is_password_pending: bool,
    /// Not confirmed yet (a login on a new device).
    pub is_unconfirmed: bool,
    /// It takes secret chats.
    pub can_accept_secret_chats: bool,
    /// It takes calls.
    pub can_accept_calls: bool,
    /// An official application.
    pub is_official_application: bool,
}

impl ActiveSession {
    /// Parses a raw `Authorization`.
    pub fn from_raw(session: &enums::Authorization) -> ActiveSession {
        let enums::Authorization::Authorization(s) = session;
        ActiveSession {
            id: s.hash,
            device_model: s.device_model.clone(),
            platform: s.platform.clone(),
            system_version: s.system_version.clone(),
            api_id: s.api_id,
            application_name: s.app_name.clone(),
            application_version: s.app_version.clone(),
            log_in_date: time(s.date_created),
            last_active_date: time(s.date_active),
            ip_address: s.ip.clone(),
            location: s.region.clone(),
            country: s.country.clone(),
            is_current: s.current,
            is_password_pending: s.password_pending,
            is_unconfirmed: s.unconfirmed,
            can_accept_secret_chats: !s.encrypted_requests_disabled,
            can_accept_calls: !s.call_requests_disabled,
            is_official_application: s.official_app,
        }
    }
}

/// The sessions logged in to the account.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActiveSessions {
    /// Days after which a session that isn't used is logged out.
    pub inactive_session_ttl_days: i32,
    /// The sessions.
    pub active_sessions: Vec<ActiveSession>,
}

impl ActiveSessions {
    /// Parses a raw `Authorizations`.
    pub fn from_raw(authorizations: &enums::account::Authorizations) -> ActiveSessions {
        let enums::account::Authorizations::Authorizations(a) = authorizations;
        ActiveSessions {
            inactive_session_ttl_days: a.authorization_ttl_days,
            active_sessions: a
                .authorizations
                .iter()
                .map(ActiveSession::from_raw)
                .collect(),
        }
    }
}

/// A request to log in to a website or app with the account, from an OAuth link.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OauthLinkInfo {
    /// The link, as `get_oauth_link_info` sent it.
    pub url: String,
    /// The domain of the website.
    pub domain: String,
    /// The bot that logs the user in.
    pub bot: Option<crate::types::User>,
    /// The id of the user the website expects, if any.
    pub user_id: Option<i64>,
    /// The request comes from an app.
    pub is_from_app: bool,
    /// The verified name of that app.
    pub verified_app_name: Option<String>,
    /// The bot asks to send messages to the user.
    pub request_write_access: bool,
    /// The bot asks for the phone number.
    pub request_phone_number_access: bool,
    /// The browser of the request.
    pub browser: Option<String>,
    /// Its platform.
    pub platform: Option<String>,
    /// Its IP address.
    pub ip_address: Option<String>,
    /// Where it comes from.
    pub location: Option<String>,
    /// The match codes are to be checked first
    /// (`check_oauth_request_match_code`).
    pub match_code_first: bool,
    /// The codes, one of which the website shows (`None` without any).
    pub match_codes: Option<Vec<String>>,
}

impl OauthLinkInfo {
    /// Parses a raw `UrlAuthResultRequest`.
    pub fn from_raw(request: &pyrorust_tl::types::UrlAuthResultRequest, url: &str) -> Self {
        OauthLinkInfo {
            url: url.to_string(),
            domain: request.domain.clone(),
            bot: crate::types::User::from_raw(&request.bot),
            user_id: request.user_id_hint.filter(|id| *id != 0),
            is_from_app: request.is_app,
            verified_app_name: request.verified_app_name.clone(),
            request_write_access: request.request_write_access,
            request_phone_number_access: request.request_phone_number,
            browser: request.browser.clone(),
            platform: request.platform.clone(),
            ip_address: request.ip.clone(),
            location: request.region.clone(),
            match_code_first: request.match_codes_first,
            match_codes: request.match_codes.clone().filter(|c| !c.is_empty()),
        }
    }
}

/// Telegram's terms of service, to accept before signing up.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TermsOfService {
    /// Their id.
    pub id: String,
    /// Their text.
    pub text: String,
    /// The entities of the text (`None` without any).
    pub entities: Option<Vec<crate::types::MessageEntity>>,
}

impl TermsOfService {
    /// Parses a raw `TermsOfService`.
    pub fn from_raw(terms: &enums::help::TermsOfService) -> TermsOfService {
        let enums::help::TermsOfService::TermsOfService(t) = terms;
        let enums::DataJSON::DataJSON(id) = &t.id;
        TermsOfService {
            id: id.data.clone(),
            text: t.text.clone(),
            entities: Some(
                t.entities
                    .iter()
                    .map(crate::types::MessageEntity::from_raw)
                    .collect::<Vec<_>>(),
            )
            .filter(|e| !e.is_empty()),
        }
    }
}

/// What a login gives: the account, or the terms of service to accept before signing up
/// (`finish_firebase_pnv_login` and `firebase_pnv_sign_up`).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum AuthorizationResult {
    /// Logged in: the account.
    Authorized(Box<crate::types::User>),
    /// The number has no account yet: sign up, after accepting the terms of service when there are
    /// some.
    SignUpRequired(Option<TermsOfService>),
}

/// A login with Firebase phone number verification, begun.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FirebasePnvIntent {
    /// The nonce, for the verification.
    pub nonce: String,
    /// The payload of the digital credential request.
    pub digital_credential_payload: String,
}

impl FirebasePnvIntent {
    /// Parses a raw `FirebasePnvIntent`.
    pub fn from_raw(intent: &enums::auth::FirebasePnvIntent) -> FirebasePnvIntent {
        let enums::auth::FirebasePnvIntent::FirebasePnvIntent(i) = intent;
        FirebasePnvIntent {
            nonce: i.nonce.clone(),
            digital_credential_payload: i.digital_credential_payload.clone(),
        }
    }
}

/// A token to log in by scanning a QR code with a logged-in app.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoginToken {
    /// The token.
    pub token: Vec<u8>,
    /// When it expires (unix time).
    pub expires: i32,
}

impl LoginToken {
    /// Parses a raw `LoginToken`.
    pub fn from_raw(token: &pyrorust_tl::types::auth::LoginToken) -> LoginToken {
        LoginToken {
            token: token.token.clone(),
            expires: token.expires,
        }
    }

    /// The link to show as a QR code, `tg://login?token=…` with the token in standard base64.
    pub fn url(&self) -> String {
        format!(
            "tg://login?token={}",
            crate::utils::b64_standard(&self.token)
        )
    }
}

/// What `sign_in_qrcode` gives (a `LoginToken` or a `User`).
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum QrCodeLogin {
    /// A token to show as a QR code ([`LoginToken::url`]) until a logged-in
    /// app scans it; then (an `updateLoginToken` comes) or once it expires,
    /// call `sign_in_qrcode` again.
    Token(LoginToken),
    /// Logged in: the account.
    Authorized(Box<crate::types::User>),
}
