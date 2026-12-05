//! Peer id helpers (port of the peer parts of pyrogram/utils.py).

use std::sync::LazyLock;

use pyrorust_tl::enums;
use regex::Regex;

/// Lowest channel peer id.
pub const MIN_CHANNEL_ID: i64 = -100_999_999_999_999;
/// Highest channel peer id; channel peer ids are `MAX_CHANNEL_ID - channel_id`.
pub const MAX_CHANNEL_ID: i64 = -1_000_000_000_000;
/// Lowest basic-group peer id.
pub const MIN_CHAT_ID: i64 = -999_999_999_999;
/// Highest user id.
pub const MAX_USER_ID: i64 = 999_999_999_999;

/// The kind of a Bot API style peer id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerType {
    /// A user (positive id).
    User,
    /// A basic group (-1 ..= -999999999999).
    Chat,
    /// A channel or supergroup (-1000000000001 and below).
    Channel,
}

/// pyrofork `get_peer_type`; `None` for an invalid id.
pub fn get_peer_type(peer_id: i64) -> Option<PeerType> {
    if peer_id < 0 {
        if MIN_CHAT_ID <= peer_id {
            return Some(PeerType::Chat);
        }
        if (MIN_CHANNEL_ID..MAX_CHANNEL_ID).contains(&peer_id) {
            return Some(PeerType::Channel);
        }
    } else if 0 < peer_id && peer_id <= MAX_USER_ID {
        return Some(PeerType::User);
    }
    None
}

/// pyrofork `get_channel_id` (works both ways). Ids no channel has, which
/// Python's integers hold, wrap instead of panicking.
pub fn get_channel_id(peer_id: i64) -> i64 {
    MAX_CHANNEL_ID.wrapping_sub(peer_id)
}

/// pyrofork `get_peer_id` of a `Peer`.
pub fn peer_id(peer: &enums::Peer) -> i64 {
    match peer {
        enums::Peer::PeerUser(p) => p.user_id,
        enums::Peer::PeerChat(p) => p.chat_id.wrapping_neg(),
        enums::Peer::PeerChannel(p) => get_channel_id(p.channel_id),
    }
}

/// pyrofork `get_peer_id` of an `InputPeer` (`None` for self/empty/from-message peers).
pub fn input_peer_id(peer: &enums::InputPeer) -> Option<i64> {
    match peer {
        enums::InputPeer::InputPeerUser(p) => Some(p.user_id),
        enums::InputPeer::InputPeerChat(p) => Some(p.chat_id.wrapping_neg()),
        enums::InputPeer::InputPeerChannel(p) => Some(get_channel_id(p.channel_id)),
        _ => None,
    }
}

/// The InputChannel of a channel's InputPeer (pyrofork sends the InputPeer
/// itself where the schema wants an InputChannel).
pub(crate) fn input_channel(peer: &enums::InputPeer) -> Option<enums::InputChannel> {
    use pyrorust_tl::types;
    match peer {
        enums::InputPeer::InputPeerChannel(c) => Some(
            types::InputChannel {
                channel_id: c.channel_id,
                access_hash: c.access_hash,
            }
            .into(),
        ),
        enums::InputPeer::InputPeerChannelFromMessage(c) => Some(
            types::InputChannelFromMessage {
                peer: c.peer.clone(),
                msg_id: c.msg_id,
                channel_id: c.channel_id,
            }
            .into(),
        ),
        _ => None,
    }
}

/// The InputUser of a user's InputPeer (pyrofork sends the InputPeer itself
/// where the schema wants an InputUser).
pub(crate) fn input_user(peer: &enums::InputPeer) -> Option<enums::InputUser> {
    use pyrorust_tl::types;
    match peer {
        enums::InputPeer::InputPeerSelf => Some(enums::InputUser::InputUserSelf),
        enums::InputPeer::InputPeerUser(u) => Some(
            types::InputUser {
                user_id: u.user_id,
                access_hash: u.access_hash,
            }
            .into(),
        ),
        enums::InputPeer::InputPeerUserFromMessage(u) => Some(
            types::InputUserFromMessage {
                peer: u.peer.clone(),
                msg_id: u.msg_id,
                user_id: u.user_id,
            }
            .into(),
        ),
        _ => None,
    }
}

/// The raw id (user_id, chat_id or channel_id) of a `Peer`.
pub fn raw_peer_id(peer: &enums::Peer) -> i64 {
    match peer {
        enums::Peer::PeerUser(p) => p.user_id,
        enums::Peer::PeerChat(p) => p.chat_id,
        enums::Peer::PeerChannel(p) => p.channel_id,
    }
}

/// Python's `json.dumps` of a dict of strings, with its defaults: `", "` and
/// `": "` separators, non-ASCII characters escaped, keys in the given order.
pub fn py_json_dumps(pairs: &[(&str, &str)]) -> String {
    let mut out = String::from("{");
    for (i, (key, value)) in pairs.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        write_py_json_string(key, &mut out);
        out.push_str(": ");
        write_py_json_string(value, &mut out);
    }
    out.push('}');
    out
}

fn write_py_json_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            _ => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }
    out.push('"');
}

static URL_RE: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used)] // A constant pattern.
    Regex::new(r"(https?)://([\w_-]+(?:(?:\.[\w_-]+)+))([\w.,@?^=%&:/~+#-]*[\w@?^=%&/~+#-])")
        .unwrap()
});

/// pyrofork `get_first_url`: the first http(s) address of a text, after
/// the HTML parser's trimming of leading and closing tags.
pub fn get_first_url(text: &str) -> Option<String> {
    let text = crate::parser::utils::strip_closing_tags(&crate::parser::html::strip_leading(text));
    URL_RE
        .captures(&text)
        .map(|c| format!("{}://{}{}", &c[1], &c[2], &c[3]))
}

/// Python's `int(text)`: blanks around, a sign, digits with single
/// underscores between them.
pub fn python_int(text: &str) -> Option<i64> {
    let text = text.trim();
    let (negative, digits) = match text.as_bytes().first()? {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    // An empty text is refused by `parse`.
    if digits.starts_with('_')
        || digits.ends_with('_')
        || digits.contains("__")
        || !digits.chars().all(|c| c.is_ascii_digit() || c == '_')
    {
        return None;
    }
    let value: i64 = digits.replace('_', "").parse().ok()?;
    Some(if negative { -value } else { value })
}

/// Python's `urllib.parse.unquote`: `%XX` sequences decoded as UTF-8,
/// invalid bytes replaced.
pub(crate) fn unquote(text: &str) -> String {
    if !text.contains('%') {
        return text.to_owned();
    }
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = &bytes[i + 1..i + 3];
            let digits = hex.iter().all(u8::is_ascii_hexdigit);
            let value = std::str::from_utf8(hex).ok().filter(|_| digits);
            if let Some(b) = value.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Python's `urllib.parse.unquote_plus`: [`unquote`] with `+` as a space.
pub(crate) fn unquote_plus(text: &str) -> String {
    unquote(&text.replace('+', " "))
}

/// Python's `urllib.parse.quote(name, safe="")`.
pub(crate) fn quote(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Standard base64 with padding (Python's `base64.b64encode`).
pub(crate) fn b64_standard(data: &[u8]) -> String {
    let mut out: String = crate::file_id::b64_encode(data)
        .chars()
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            c => c,
        })
        .collect();
    while !out.len().is_multiple_of(4) {
        out.push('=');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peer_types_follow_pyrofork() {
        assert_eq!(get_peer_type(7), Some(PeerType::User));
        assert_eq!(get_peer_type(-123), Some(PeerType::Chat));
        assert_eq!(get_peer_type(-1000000000123), Some(PeerType::Channel));
        assert_eq!(get_peer_type(0), None);
        assert_eq!(get_peer_type(MAX_USER_ID + 1), None);
        assert_eq!(get_channel_id(-1000000000123), 123);
        assert_eq!(get_channel_id(123), -1000000000123);
    }
}
