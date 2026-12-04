//! Markdown parse and unparse (port of pyrogram/parser/markdown.py).
//!
//! Like pyrofork, Markdown is rewritten into HTML (delimiters become tags,
//! links become `<a>`/`<emoji>`/`<tg-time>`) and handed to the HTML parser.
//! Replacements use the positions of the matches in the text before any
//! replacement, as pyrofork's loop over `re.finditer` does.

use super::html::date_format_of;
use super::utils::{
    custom_emoji_id, date_flags, html_escape, html_unescape, py_isspace, unix_time,
};
use super::{html, ParseError, ParsedText};
use crate::types::{MessageEntity, MessageEntityType};

const DELIMS: [&str; 7] = ["```", "`", "~~", "--", "__", "**", "||"];

fn has_markup(text: &str) -> bool {
    if text.contains('<') || text.contains('&') || text.contains('[') {
        return true;
    }
    if text.contains('>') && (text.starts_with('>') || text.contains("\n>")) {
        return true;
    }
    DELIMS.iter().any(|d| text.contains(d))
}

fn py_strip(s: &str) -> &str {
    s.trim_matches(py_isspace)
}

fn blockquote_parser(text: &str) -> String {
    if !text.contains('>') && !text.contains("&gt;") {
        return text.to_string();
    }
    let mut text = match text.strip_prefix("&gt;") {
        Some(rest) => format!(">{rest}"),
        None => text.to_string(),
    };
    text = text.replace("\n&gt;", "\n>");
    let mut result: Vec<String> = Vec::new();
    let mut in_quote = false;
    for line in text.split('\n') {
        if let Some(after) = line.strip_prefix('>') {
            if !in_quote {
                let rest = after.strip_prefix(' ').unwrap_or(after);
                in_quote = true;
                result.push(py_strip(&format!("<blockquote>{rest}")).to_string());
            } else {
                result.push(py_strip(after).to_string());
            }
        } else if let Some(after) = line.strip_prefix("**>") {
            if !in_quote {
                let rest = after.strip_prefix(' ').unwrap_or(after);
                in_quote = true;
                result.push(py_strip(&format!("<blockquote expandable>{rest}")).to_string());
            } else {
                result.push(py_strip(after).to_string());
            }
        } else {
            let mut line = line.to_string();
            if in_quote {
                line = format!("</blockquote>{line}");
                in_quote = false;
            }
            result.push(line);
        }
    }
    if in_quote {
        if let Some(last) = result.pop() {
            result.push(format!("{last}</blockquote>"));
        }
    }
    result.join("\n")
}

type Chars = Vec<char>;

fn find(text: &[char], needle: &[char], start: usize, end: usize) -> Option<usize> {
    if needle.is_empty() || start > end || end > text.len() || end - start < needle.len() {
        return None;
    }
    (start..=end - needle.len()).find(|&k| text[k..k + needle.len()] == *needle)
}

/// `source[:start] + source[start:].replace(old, new, 1)` on characters.
fn replace_once(source: &[char], old: &[char], new: &[char], start: usize) -> Chars {
    let start = start.min(source.len());
    let mut out: Chars = source[..start].to_vec();
    match find(source, old, start, source.len()) {
        Some(k) => {
            out.extend_from_slice(&source[start..k]);
            out.extend_from_slice(new);
            out.extend_from_slice(&source[k + old.len()..]);
        }
        None => out.extend_from_slice(&source[start..]),
    }
    out
}

fn chars(s: &str) -> Chars {
    s.chars().collect()
}

/// `MARKDOWN_RE.finditer`: (start, delimiter) of every delimiter match.
fn delimiter_matches(text: &[char]) -> Vec<(usize, &'static str)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        match DELIMS.iter().find(|d| text[i..].starts_with(&chars(d))) {
            Some(d) => {
                out.push((i, *d));
                i += d.chars().count();
            }
            None => i += 1,
        }
    }
    out
}

/// `<code>.*?</code>` matches (no newline inside), left to right.
fn code_sections(text: &[char]) -> Vec<Chars> {
    let open = chars("<code>");
    let close = chars("</code>");
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(start) = find(text, &open, i, text.len()) {
        let mut k = start + open.len();
        let mut found = None;
        while k + close.len() <= text.len() {
            if text[k..k + close.len()] == *close {
                found = Some(k);
                break;
            }
            if text[k] == '\n' {
                break;
            }
            k += 1;
        }
        match found {
            Some(end) => {
                out.push(text[start..end + close.len()].to_vec());
                i = end + close.len();
            }
            None => i = start + 1,
        }
    }
    out
}

struct Link {
    start: usize,
    is_emoji: bool,
    label: Chars,
    url: Chars,
    full: Chars,
}

fn find_links(text: &[char]) -> Vec<Link> {
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut line_end: isize = -1;
    let n = text.len();
    loop {
        let Some(opening) = find(text, &['['], start.min(n), n) else {
            return out;
        };
        if opening as isize > line_end {
            line_end = find(text, &['\n'], opening, n).map_or(n as isize, |p| p as isize);
        }
        let le = line_end as usize;
        let closing = find(text, &[']', '('], opening + 2, le.min(n));
        let end = closing.and_then(|c| find(text, &[')'], c + 3, le.min(n)));
        let (Some(closing), Some(end)) = (closing, end) else {
            start = le + 1;
            if start > n {
                return out;
            }
            continue;
        };
        let is_emoji = opening > start && text[opening - 1] == '!';
        let first = opening - usize::from(is_emoji);
        out.push(Link {
            start: first,
            is_emoji,
            label: text[opening + 1..closing].to_vec(),
            url: text[closing + 2..end].to_vec(),
            full: text[first..=end].to_vec(),
        });
        start = end + 1;
    }
}

/// pyrofork `Markdown.parse` (`strict` escapes HTML first, i.e. ParseMode.MARKDOWN).
pub fn parse(text: &str, strict: bool) -> Result<ParsedText, ParseError> {
    if !has_markup(text) {
        return Ok(ParsedText {
            text: text.to_string(),
            entities: Vec::new(),
        });
    }
    let text = if strict {
        html_escape(text)
    } else {
        text.to_string()
    };
    let mut text = chars(&blockquote_parser(&text));

    let mut placeholders: Vec<(Chars, Chars)> = Vec::new();
    for (i, section) in code_sections(&text).into_iter().enumerate() {
        let placeholder = chars(&format!("{{CODE_SECTION_{i}}}"));
        text = replace_once(&text, &section, &placeholder, 0);
        placeholders.push((placeholder, section));
    }

    let mut open: Vec<&str> = Vec::new();
    let mut fixed_width = false;
    for (start, delim) in delimiter_matches(&text.clone()) {
        if delim == "`" || delim == "```" {
            fixed_width = !fixed_width;
        }
        if fixed_width && delim != "`" && delim != "```" {
            continue;
        }
        let tag = match delim {
            "**" => "b",
            "__" => "i",
            "--" => "u",
            "~~" => "s",
            "`" => "code",
            "```" => "pre",
            _ => "spoiler",
        };
        let opening = !open.contains(&delim);
        if opening {
            open.push(delim);
        } else {
            open.retain(|d| *d != delim);
        }
        if delim == "```" && opening {
            let pre = chars("```");
            let from = find(&text, &pre, 0, text.len()).unwrap_or(text.len());
            let line: Chars = text[from..]
                .iter()
                .take_while(|c| **c != '\n')
                .copied()
                .collect();
            let language: String = line.iter().skip(3).collect();
            text = replace_once(
                &text,
                &line,
                &chars(&format!("<pre language=\"{language}\">")),
                start,
            );
            continue;
        }
        let tag = if opening {
            format!("<{tag}>")
        } else {
            format!("</{tag}>")
        };
        text = replace_once(&text, &chars(delim), &chars(&tag), start);
    }

    for link in find_links(&text.clone()) {
        let label: String = link.label.iter().collect();
        let url: String = link.url.iter().collect();
        if !link.is_emoji {
            if !label.is_empty() {
                text = replace_once(
                    &text,
                    &link.full,
                    &chars(&format!("<a href=\"{url}\">{label}</a>")),
                    link.start,
                );
            }
            continue;
        }
        if let Some(query) = url.strip_prefix("tg://time?") {
            let mut unix = None;
            let mut format = None;
            for part in html_unescape(query).split('&') {
                let (key, value) = part.split_once('=').unwrap_or((part, ""));
                match key {
                    "unix" => unix = Some(value.to_string()),
                    "format" => format = Some(value.to_string()),
                    _ => {}
                }
            }
            let unix = unix_time(unix.as_deref())
                .ok_or_else(|| ParseError::InvalidUnixTime(url.clone()))?;
            let format = format.unwrap_or_default();
            date_flags(Some(&format)).map_err(ParseError::InvalidDateFormat)?;
            let markup = format!("<tg-time unix=\"{unix}\" format=\"{format}\">{label}</tg-time>");
            text = replace_once(&text, &link.full, &chars(&markup), link.start);
            continue;
        }
        let Some(id) = url
            .strip_prefix("tg://emoji?id=")
            .and_then(|v| custom_emoji_id(Some(v)))
        else {
            continue;
        };
        text = replace_once(
            &text,
            &link.full,
            &chars(&format!("<emoji id={id}>{label}</emoji>")),
            link.start,
        );
    }

    let mut text: String = text.into_iter().collect();
    for (placeholder, section) in &placeholders {
        let placeholder: String = placeholder.iter().collect();
        let section: String = section.iter().collect();
        text = text.replace(&placeholder, &section);
    }
    html::parse(&text)
}

/// Python's `str.splitlines()` line lengths (UTF-16 units, separators excluded).
fn split_lines(units: &[u16]) -> Vec<usize> {
    let is_break = |u: u16| {
        matches!(
            u,
            0x0a | 0x0d | 0x0b | 0x0c | 0x1c | 0x1d | 0x1e | 0x85 | 0x2028 | 0x2029
        )
    };
    let mut out = Vec::new();
    let mut i = 0;
    let mut start = 0;
    while i < units.len() {
        if is_break(units[i]) {
            out.push(i - start);
            if units[i] == 0x0d && units.get(i + 1) == Some(&0x0a) {
                i += 1;
            }
            start = i + 1;
        }
        i += 1;
    }
    if start < units.len() {
        out.push(units.len() - start);
    }
    out
}

fn within_surrogate(text: &[u16], index: usize) -> bool {
    1 < index
        && index < text.len()
        && (0xD800..=0xDBFF).contains(&text[index - 1])
        && (0xD800..=0xDFFF).contains(&text[index])
}

/// pyrofork `Markdown.unparse`: text and entities to Markdown.
pub fn unparse(text: &str, entities: &[MessageEntity]) -> String {
    use MessageEntityType as T;
    let mut text: Vec<u16> = text.encode_utf16().collect();
    let mut insert_at: Vec<(i64, i64, String)> = Vec::new();
    for (i, e) in entities.iter().enumerate() {
        let i = i as i64;
        let s = i64::from(e.offset);
        let end = s + i64::from(e.length);
        let delimiter = match e.kind {
            T::Bold => Some("**"),
            T::Italic => Some("__"),
            T::Underline => Some("--"),
            T::Strikethrough => Some("~~"),
            T::Code => Some("`"),
            T::Pre => Some("```"),
            T::Blockquote => Some("**>"),
            T::Spoiler => Some("||"),
            _ => None,
        };
        if let Some(delimiter) = delimiter {
            if e.kind == T::Pre {
                let quotes: Vec<&MessageEntity> = entities
                    .iter()
                    .filter(|b| b.kind == T::Blockquote)
                    .collect();
                let within = |b: &&MessageEntity| {
                    let (bs, be) = (
                        i64::from(b.offset),
                        i64::from(b.offset) + i64::from(b.length),
                    );
                    bs <= s && s < be && bs < end && end <= be
                };
                let inside = quotes.iter().any(within);
                let expandable = quotes
                    .iter()
                    .any(|b| within(b) && b.collapsed == Some(true));
                let language = e.language.clone().unwrap_or_default();
                let (open, close) = match (inside, expandable) {
                    (true, true) if !language.is_empty() => (
                        format!("{delimiter}{language}\n**>"),
                        format!("\n**>{delimiter}"),
                    ),
                    (true, true) => (format!("{delimiter}\n**>"), format!("\n**>{delimiter}")),
                    (true, false) if !language.is_empty() => (
                        format!("{delimiter}{language}\n>"),
                        format!("\n>{delimiter}"),
                    ),
                    (true, false) => (format!("{delimiter}\n>"), format!("\n>{delimiter}")),
                    _ => (delimiter.to_string(), delimiter.to_string()),
                };
                insert_at.push((s, i, open));
                insert_at.push((end, -i, close));
            } else if e.kind != T::Blockquote {
                insert_at.push((s, i, delimiter.to_string()));
                insert_at.push((end, -i, delimiter.to_string()));
            } else {
                let len = text.len() as i64;
                let (a, b) = (s.clamp(0, len) as usize, end.clamp(0, len) as usize);
                let subset = if b > a { &text[a..b] } else { &[][..] };
                let mut line_start = s;
                for line_len in split_lines(subset) {
                    let marker = if e.collapsed == Some(true) {
                        "**>"
                    } else {
                        ">"
                    };
                    insert_at.push((line_start, i, marker.to_string()));
                    line_start += line_len as i64 + 1;
                }
            }
            continue;
        }
        let (url, emoji) = match e.kind {
            T::TextLink => (e.url.clone(), false),
            T::TextMention => (e.user_id.map(|id| format!("tg://user?id={id}")), false),
            T::CustomEmoji => (
                Some(format!(
                    "tg://emoji?id={}",
                    e.custom_emoji_id
                        .map_or("None".to_string(), |v| v.to_string())
                )),
                true,
            ),
            T::FormattedDate => {
                let format = date_format_of(e);
                let date = e.date.map_or("None".to_string(), |d| d.to_string());
                let url = if format.is_empty() {
                    format!("tg://time?unix={date}")
                } else {
                    format!("tg://time?unix={date}&format={format}")
                };
                (Some(url), true)
            }
            _ => (None, false),
        };
        if let Some(url) = url.filter(|u| !u.is_empty()) {
            insert_at.push((s, i, if emoji { "![".into() } else { "[".into() }));
            insert_at.push((end, -i, format!("]({url})")));
        }
    }
    insert_at.sort_by_key(|(at, i, _)| (*at, *i));
    while let Some((at, _, what)) = insert_at.pop() {
        let mut at = at.max(0) as usize;
        while within_surrogate(&text, at) {
            at += 1;
        }
        let at = at.min(text.len());
        let insert: Vec<u16> = what.encode_utf16().collect();
        text.splice(at..at, insert);
    }
    String::from_utf16_lossy(&text)
}
