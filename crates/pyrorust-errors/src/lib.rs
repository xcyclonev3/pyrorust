//! Telegram RPC errors generated from pyrofork compiler/errors/source/*.tsv.
//!
//! [`RpcError::new`] turns the `error_code` / `error_message` of an
//! `rpc_error` into a typed error, as pyrofork's `RPCError.raise_it` does:
//! numbers in the message are replaced by `_X` to find the [`RpcErrorKind`]
//! (`FLOOD_WAIT_17` → `FLOOD_WAIT_X`) and kept in [`RpcError::value`].

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::fmt;

mod kinds {
    include!(concat!(env!("OUT_DIR"), "/kinds.rs"));
}

pub use kinds::RpcErrorKind;

/// The class of an error code (pyrofork's base classes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorCategory {
    /// 303: the request must be repeated on another data center.
    SeeOther,
    /// 400: the request is invalid.
    BadRequest,
    /// 401: authorization is missing or invalid.
    Unauthorized,
    /// 403: the action is not allowed.
    Forbidden,
    /// 404: the object does not exist.
    NotFound,
    /// 406: the request cannot be completed (usually shown to the user).
    NotAcceptable,
    /// 420: too many requests; wait [`RpcError::value`] seconds.
    Flood,
    /// 500: an internal server error.
    InternalServerError,
    /// 503: the service is unavailable.
    ServiceUnavailable,
    /// Any other code (pyrofork: `UnknownError`, code 520).
    Unknown,
}

impl ErrorCategory {
    /// The category of an (absolute) error code.
    pub fn from_code(code: i32) -> Self {
        match code {
            303 => Self::SeeOther,
            400 => Self::BadRequest,
            401 => Self::Unauthorized,
            403 => Self::Forbidden,
            404 => Self::NotFound,
            406 => Self::NotAcceptable,
            420 => Self::Flood,
            500 => Self::InternalServerError,
            503 => Self::ServiceUnavailable,
            _ => Self::Unknown,
        }
    }
}

/// An error returned by Telegram for a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RpcError {
    /// The error code, made positive (see [`RpcError::signed`]).
    pub code: i32,
    /// Whether Telegram sent the code as a negative number.
    pub signed: bool,
    /// The message as received (`FLOOD_WAIT_17`).
    pub message: String,
    /// The message with numbers replaced by `X` (`FLOOD_WAIT_X`).
    pub id: String,
    /// The first number of the message (`17` for `FLOOD_WAIT_17`), if any.
    pub value: Option<u64>,
    /// The known kind, or `None` for errors not in pyrofork's tables.
    pub kind: Option<RpcErrorKind>,
    /// The TL name of the request that failed (`messages.SendMessage`), if known.
    pub caused_by: Option<String>,
}

/// `re.sub(r"_\d+", "_X", message)` and the first `_(\d+)` number.
fn split_value(message: &str) -> (String, Option<u64>) {
    let bytes = message.as_bytes();
    let mut id = String::with_capacity(message.len());
    let mut value = None;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'_' && bytes.get(i + 1).is_some_and(u8::is_ascii_digit) {
            let start = i + 1;
            let mut end = start;
            while bytes.get(end).is_some_and(u8::is_ascii_digit) {
                end += 1;
            }
            if value.is_none() {
                value = message[start..end].parse().ok();
            }
            id.push_str("_X");
            i = end;
        } else {
            // Byte-wise copy is fine: '_' and digits are ASCII, so slicing at them keeps UTF-8 valid.
            let next = message[i..].chars().next().map_or(1, char::len_utf8);
            id.push_str(&message[i..i + next]);
            i += next;
        }
    }
    (id, value)
}

impl RpcError {
    /// Builds the error from an `rpc_error`'s `error_code` and `error_message`.
    pub fn new(error_code: i32, error_message: &str) -> Self {
        let signed = error_code < 0;
        let code = error_code.checked_abs().unwrap_or(i32::MAX);
        let (id, value) = split_value(error_message);
        let kind = RpcErrorKind::from_code_and_id(code, &id);
        RpcError {
            code,
            signed,
            message: error_message.to_string(),
            id,
            value,
            kind,
            caused_by: None,
        }
    }

    /// Records the TL name of the request that caused the error.
    pub fn caused_by(mut self, request: impl Into<String>) -> Self {
        self.caused_by = Some(request.into());
        self
    }

    /// The category of [`RpcError::code`].
    pub fn category(&self) -> ErrorCategory {
        ErrorCategory::from_code(self.code)
    }

    /// Whether this is the given kind.
    pub fn is(&self, kind: RpcErrorKind) -> bool {
        self.kind == Some(kind)
    }

    /// pyrofork's description, with the value filled in.
    pub fn description(&self) -> Option<String> {
        let template = self.kind?.description_template();
        let value = self
            .value
            .map(|v| v.to_string())
            .unwrap_or_else(|| "None".to_string());
        Some(template.replace("{value}", &value))
    }
}

impl fmt::Display for RpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Telegram says: [{}{} {}]",
            if self.signed { "-" } else { "" },
            self.code,
            self.message
        )?;
        if let Some(request) = &self.caused_by {
            write!(f, " (caused by \"{request}\")")?;
        }
        if let Some(description) = self.description() {
            write!(f, " {description}")?;
        }
        Ok(())
    }
}

impl std::error::Error for RpcError {}

#[cfg(test)]
mod tests {
    use super::split_value;

    #[test]
    fn numbers_become_x_like_pyrofork() {
        assert_eq!(
            split_value("FLOOD_WAIT_17"),
            ("FLOOD_WAIT_X".into(), Some(17))
        );
        assert_eq!(
            split_value("FILE_PART_3_MISSING"),
            ("FILE_PART_X_MISSING".into(), Some(3))
        );
        assert_eq!(split_value("A_1_B_2"), ("A_X_B_X".into(), Some(1)));
        assert_eq!(
            split_value("2FA_CONFIRM_WAIT_5"),
            ("2FA_CONFIRM_WAIT_X".into(), Some(5))
        );
        assert_eq!(split_value("PLAIN"), ("PLAIN".into(), None));
        assert_eq!(split_value("É_9"), ("É_X".into(), Some(9)));
        assert_eq!(
            split_value("X_99999999999999999999999"),
            ("X_X".into(), None)
        );
    }
}
