//! Text helpers shared by the parsers (port of pyrogram/parser/utils.py and
//! the parts of Python's `html` module they rely on).

use super::entities::{HTML5, INVALID_CHARREFS, INVALID_CODEPOINTS};

/// UTF-16 code units of a text (entity offsets and lengths count those).
pub fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// Python's `str.isspace`.
pub(crate) fn py_isspace(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// Python's `html.escape(s, quote=True)`.
pub fn html_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            c => out.push(c),
        }
    }
    out
}

fn named_reference(name: &str) -> Option<&'static str> {
    HTML5
        .binary_search_by(|(n, _)| (*n).cmp(name))
        .ok()
        .map(|i| HTML5[i].1)
}

/// Python's `html.unescape`.
pub fn html_unescape(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '&' {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        // &(#[0-9]+;?|#[xX][0-9a-fA-F]+;?|[^\t\n\f <&#;]{1,32};?)
        let rest = &chars[i + 1..];
        if rest.first() == Some(&'#') {
            let hex = matches!(rest.get(1), Some('x') | Some('X'));
            let start = if hex { 2 } else { 1 };
            let digits: String = rest[start..]
                .iter()
                .take_while(|c| {
                    if hex {
                        c.is_ascii_hexdigit()
                    } else {
                        c.is_ascii_digit()
                    }
                })
                .collect();
            if digits.is_empty() {
                out.push('&');
                i += 1;
                continue;
            }
            let mut consumed = 1 + start + digits.len();
            if rest.get(start + digits.len()) == Some(&';') {
                consumed += 1;
            }
            // Arbitrary precision in Python: anything too long is out of range anyway.
            let num = u32::from_str_radix(&digits, if hex { 16 } else { 10 }).unwrap_or(u32::MAX);
            if let Some((_, s)) = INVALID_CHARREFS.iter().find(|(n, _)| *n == num) {
                out.push_str(s);
            } else if (0xD800..=0xDFFF).contains(&num) || num > 0x10FFFF {
                out.push('\u{fffd}');
            } else if !INVALID_CODEPOINTS.contains(&num) {
                out.push(char::from_u32(num).unwrap_or('\u{fffd}'));
            }
            i += consumed;
            continue;
        }
        let name: Vec<char> = rest
            .iter()
            .take(32)
            .take_while(|c| !matches!(c, '\t' | '\n' | '\u{c}' | ' ' | '<' | '&' | '#' | ';'))
            .copied()
            .collect();
        if name.is_empty() {
            out.push('&');
            i += 1;
            continue;
        }
        let mut s: String = name.iter().collect();
        let mut consumed = 1 + name.len();
        if rest.get(name.len()) == Some(&';') {
            s.push(';');
            consumed += 1;
        }
        if let Some(value) = named_reference(&s) {
            out.push_str(value);
        } else {
            let sc: Vec<char> = s.chars().collect();
            let mut replaced = false;
            for x in (2..sc.len()).rev() {
                let prefix: String = sc[..x].iter().collect();
                if let Some(value) = named_reference(&prefix) {
                    out.push_str(value);
                    out.extend(&sc[x..]);
                    replaced = true;
                    break;
                }
            }
            if !replaced {
                out.push('&');
                out.push_str(&s);
            }
        }
        i += consumed;
    }
    out
}

/// A custom emoji id given as text (`-?[0-9]{1,19}` within i64), as pyrofork accepts it.
pub fn custom_emoji_id(value: Option<&str>) -> Option<i64> {
    let value = value?;
    let digits = value.strip_prefix('-').unwrap_or(value);
    if digits.is_empty() || digits.len() > 19 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

/// Python's `int(text)` for the strings a Unix time attribute holds.
fn py_int(text: &str) -> Option<i64> {
    let t = text.trim_matches(py_isspace);
    let (negative, digits) = match t.as_bytes().first() {
        Some(b'-') => (true, &t[1..]),
        Some(b'+') => (false, &t[1..]),
        _ => (false, t),
    };
    if digits.is_empty()
        || digits.starts_with('_')
        || digits.ends_with('_')
        || digits.contains("__")
    {
        return None;
    }
    let clean: String = digits.chars().filter(|c| *c != '_').collect();
    if !clean.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value: i64 = clean.parse().unwrap_or(i64::MAX);
    Some(if negative { -value } else { value })
}

/// The Unix time of a formatted date (0 < t < 2^31), as pyrofork's `get_unix_time`.
pub fn unix_time(value: Option<&str>) -> Option<i32> {
    let v = py_int(value?)?;
    (0 < v && v < (1i64 << 31)).then_some(v as i32)
}

/// Formatted-date flags of a format string (`r`, or any of `tTdDwW`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DateFlags {
    /// Relative date.
    pub relative: bool,
    /// Short time.
    pub short_time: bool,
    /// Long time.
    pub long_time: bool,
    /// Short date.
    pub short_date: bool,
    /// Long date.
    pub long_date: bool,
    /// Day of week.
    pub day_of_week: bool,
}

/// pyrofork's `get_formatted_date` validation: `Err` for an invalid format.
pub fn date_flags(format: Option<&str>) -> Result<DateFlags, String> {
    let format = format.unwrap_or("");
    let mut flags = DateFlags::default();
    if format == "r" || format == "R" {
        flags.relative = true;
        return Ok(flags);
    }
    for c in format.chars() {
        match c {
            't' => flags.short_time = true,
            'T' => flags.long_time = true,
            'd' => flags.short_date = true,
            'D' => flags.long_date = true,
            'w' | 'W' => flags.day_of_week = true,
            _ => return Err(format!("Invalid date format: {format:?}")),
        }
    }
    Ok(flags)
}

/// pyrofork's `get_date_format`.
pub fn date_format(relative: bool, flags: [(char, bool); 5]) -> String {
    if relative {
        return "r".into();
    }
    flags
        .iter()
        .filter(|(_, on)| *on)
        .map(|(c, _)| *c)
        .collect()
}

/// pyrofork's `strip_closing_tags`: whitespace around the closing tags at the end goes.
pub fn strip_closing_tags(text: &str) -> String {
    let end = text.trim_end_matches(py_isspace);
    if !end.ends_with('>') {
        return text.to_string();
    }
    let chars: Vec<char> = end.chars().collect();
    // First character (from the end) that cannot be in closing tags: [^\w</>]
    let outside = chars
        .iter()
        .rev()
        .position(|&c| !(c.is_alphanumeric() || c == '_' || c == '<' || c == '/' || c == '>'));
    let from = outside.map_or(0, |p| chars.len() - p);
    let Some(start) =
        (from..chars.len().saturating_sub(1)).find(|&k| chars[k] == '<' && chars[k + 1] == '/')
    else {
        return text.to_string();
    };
    let head: String = chars[..start].iter().collect();
    let tail: String = chars[start..].iter().collect();
    format!("{}{}", head.trim_end_matches(py_isspace), tail)
}
