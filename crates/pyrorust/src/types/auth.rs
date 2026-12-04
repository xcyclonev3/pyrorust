//! Login types (pyrofork `types.SentCode`, `enums.SentCodeType`,
//! `enums.NextCodeType`).

use pyrorust_tl::enums;

/// How the confirmation code was sent (pyrofork `enums.SentCodeType`).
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

    /// How the code was sent, in words (pyrofork `sent_code_description`).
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

/// How the next code would be sent by `resend_code` (pyrofork `enums.NextCodeType`).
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

/// A sent confirmation code (pyrofork `types.SentCode`).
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
}

impl SentCode {
    /// Parses a raw `auth.sentCode`.
    pub fn from_raw(raw: &pyrorust_tl::types::auth::SentCode) -> SentCode {
        SentCode {
            kind: SentCodeType::from_raw(&raw.r#type),
            phone_code_hash: raw.phone_code_hash.clone(),
            next_type: raw.next_type.as_ref().map(NextCodeType::from_raw),
            timeout: raw.timeout,
        }
    }
}
