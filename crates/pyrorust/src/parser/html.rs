//! HTML parse and unparse (port of pyrogram/parser/html.py).
//!
//! The tokenizer follows Python 3.11's `html.parser.HTMLParser` (which
//! pyrofork subclasses) for everything that reaches pyrofork's handlers:
//! start/end tags and their attributes, comments, declarations and
//! processing instructions (skipped), `<` that starts nothing (text),
//! incomplete constructs at the end (dropped), and character references
//! (Python's `html.unescape`, with the full HTML5 table).

use super::utils::{
    custom_emoji_id, date_flags, date_format, html_escape, html_unescape, py_isspace,
    strip_closing_tags, unix_time, utf16_len,
};
use super::{ParseError, ParsedText};
use crate::types::{MessageEntity, MessageEntityType};

fn is_tag_ws(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\u{c}' | ' ')
}

/// pyrofork's handler state (`html.Parser`).
#[derive(Default)]
struct Handler {
    text: String,
    utf16: i32,
    entities: Vec<MessageEntity>,
    open: Vec<(String, Vec<MessageEntity>)>,
    error: Option<String>,
}

impl Handler {
    fn data(&mut self, data: &str) {
        let length = utf16_len(data) as i32;
        for (_, entities) in &mut self.open {
            for e in entities {
                e.length += length;
            }
        }
        self.utf16 += length;
        self.text.push_str(data);
    }

    fn start(&mut self, tag: &str, attrs: &[(String, Option<String>)]) {
        if self.error.is_some() {
            return;
        }
        // dict(attrs): the last value of a repeated attribute wins.
        let get = |name: &str| {
            attrs
                .iter()
                .rev()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.as_deref())
        };
        use MessageEntityType as T;
        let mut e = MessageEntity::new(T::Unknown, self.utf16, 0);
        e.kind = match tag {
            "b" | "strong" => T::Bold,
            "i" | "em" => T::Italic,
            "u" => T::Underline,
            "s" | "del" | "strike" => T::Strikethrough,
            "blockquote" => {
                e.collapsed = Some(get("expandable").is_some());
                T::Blockquote
            }
            "code" => T::Code,
            "pre" => {
                e.language = Some(get("language").flatten().unwrap_or("").to_string());
                T::Pre
            }
            "spoiler" => T::Spoiler,
            "a" => {
                let url = get("href").flatten().unwrap_or("");
                match mention_user_id(url) {
                    Some(user_id) => {
                        e.user_id = Some(user_id);
                        T::TextMention
                    }
                    None => {
                        e.url = Some(url.to_string());
                        T::TextLink
                    }
                }
            }
            "emoji" => {
                e.custom_emoji_id = Some(custom_emoji_id(get("id").flatten()).unwrap_or(0));
                T::CustomEmoji
            }
            "tg-time" => {
                let flags = match date_flags(get("format").flatten()) {
                    Ok(f) => f,
                    Err(message) => {
                        self.error = Some(message);
                        return;
                    }
                };
                e.date = Some(unix_time(get("unix").flatten()).unwrap_or(0));
                e.relative = flags.relative.then_some(true);
                e.short_time = flags.short_time.then_some(true);
                e.long_time = flags.long_time.then_some(true);
                e.short_date = flags.short_date.then_some(true);
                e.long_date = flags.long_date.then_some(true);
                e.day_of_week = flags.day_of_week.then_some(true);
                T::FormattedDate
            }
            _ => return,
        };
        match self.open.iter_mut().find(|(t, _)| t == tag) {
            Some((_, stack)) => stack.push(e),
            None => self.open.push((tag.to_string(), vec![e])),
        }
    }

    fn end(&mut self, tag: &str) {
        if let Some(pos) = self.open.iter().position(|(t, _)| t == tag) {
            if let Some(e) = self.open[pos].1.pop() {
                self.entities.push(e);
            }
            if self.open[pos].1.is_empty() {
                self.open.remove(pos);
            }
        }
    }
}

/// `tg://user\?id=(\d{1,19})(?!\d)` at the start of the URL.
fn mention_user_id(url: &str) -> Option<i64> {
    let rest = url.strip_prefix("tg://user?id=")?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() || digits.len() > 19 {
        return None;
    }
    digits.parse().ok()
}

/// `locatetagend` from `at` (just after `<` or `</`): end of the match.
fn locate_tag_end(c: &[char], at: usize) -> usize {
    let n = c.len();
    let mut j = at;
    // [a-zA-Z][^\t\n\r\f />]*
    if j < n && c[j].is_ascii_alphabetic() {
        j += 1;
        while j < n && !(is_tag_ws(c[j]) || c[j] == '/' || c[j] == '>') {
            j += 1;
        }
    } else {
        return j;
    }
    // [\t\n\r\f /]*
    while j < n && (is_tag_ws(c[j]) || c[j] == '/') {
        j += 1;
    }
    loop {
        // (?<=['"\t\n\r\f /])[^\t\n\r\f />][^\t\n\r\f /=>]*
        let lookbehind =
            j > 0 && matches!(c[j - 1], '\'' | '"' | '/') || j > 0 && is_tag_ws(c[j - 1]);
        if !(j < n && lookbehind && !(is_tag_ws(c[j]) || c[j] == '/' || c[j] == '>')) {
            break;
        }
        j += 1;
        while j < n && !(is_tag_ws(c[j]) || c[j] == '/' || c[j] == '=' || c[j] == '>') {
            j += 1;
        }
        // (?:[\t\n\r\f ]*=[\t\n\r\f ]*(?:'[^']*'|"[^"]*"|(?!['"])[^>\t\n\r\f ]*))?
        let mut k = j;
        while k < n && is_tag_ws(c[k]) {
            k += 1;
        }
        if k < n && c[k] == '=' {
            k += 1;
            while k < n && is_tag_ws(c[k]) {
                k += 1;
            }
            match c.get(k) {
                Some(&q @ ('\'' | '"')) => {
                    // An unterminated quote cannot match: the optional group is skipped.
                    if let Some(p) = c[k + 1..].iter().position(|&x| x == q) {
                        j = k + 1 + p + 1;
                    }
                }
                _ => {
                    while k < n && !(c[k] == '>' || is_tag_ws(c[k])) {
                        k += 1;
                    }
                    j = k;
                }
            }
        }
        // [\t\n\r\f /]*
        while j < n && (is_tag_ws(c[j]) || c[j] == '/') {
            j += 1;
        }
    }
    if j < n && c[j] == '>' {
        j += 1;
    }
    j
}

/// `tagfind_tolerant` from `at`: (lowercased tag name, end of match).
fn tag_find(c: &[char], at: usize) -> (String, usize) {
    let n = c.len();
    let mut j = at;
    let start = j;
    if j < n && c[j].is_ascii_alphabetic() {
        j += 1;
        while j < n && !(is_tag_ws(c[j]) || c[j] == '/' || c[j] == '>') {
            j += 1;
        }
    }
    let name: String = c[start..j].iter().collect::<String>().to_lowercase();
    // (?:[\t\n\r\f ]|/(?!>))*
    while j < n && (is_tag_ws(c[j]) || (c[j] == '/' && c.get(j + 1) != Some(&'>'))) {
        j += 1;
    }
    (name, j)
}

/// `attrfind_tolerant` at `k`: (name, value, end) or None.
fn attr_find(c: &[char], k: usize) -> Option<(String, Option<String>, usize)> {
    let n = c.len();
    if k >= n || k == 0 {
        return None;
    }
    let lookbehind = matches!(c[k - 1], '\'' | '"' | '/') || is_tag_ws(c[k - 1]);
    if !lookbehind || is_tag_ws(c[k]) || c[k] == '/' || c[k] == '>' {
        return None;
    }
    let mut j = k + 1;
    while j < n && !(is_tag_ws(c[j]) || c[j] == '/' || c[j] == '=' || c[j] == '>') {
        j += 1;
    }
    let name: String = c[k..j].iter().collect::<String>().to_lowercase();
    let mut value = None;
    let mut m = j;
    while m < n && is_tag_ws(c[m]) {
        m += 1;
    }
    if m < n && c[m] == '=' {
        m += 1;
        while m < n && is_tag_ws(c[m]) {
            m += 1;
        }
        let raw: Option<(String, usize)> = match c.get(m) {
            Some(&q @ ('\'' | '"')) => c[m + 1..]
                .iter()
                .position(|&x| x == q)
                .map(|p| (c[m..m + 1 + p + 1].iter().collect(), m + 1 + p + 1)),
            _ => {
                let mut e = m;
                while e < n && !(c[e] == '>' || is_tag_ws(c[e])) {
                    e += 1;
                }
                Some((c[m..e].iter().collect(), e))
            }
        };
        if let Some((raw, end)) = raw {
            j = end;
            let mut v = raw;
            if v.len() >= 2
                && ((v.starts_with('\'') && v.ends_with('\''))
                    || (v.starts_with('"') && v.ends_with('"')))
            {
                v = v[1..v.len() - 1].to_string();
            } else if v == "'" || v == "\"" {
                // A single quote character: v[:1] == v[-1:] in Python, stripped to empty.
                v.clear();
            }
            value = Some(if v.is_empty() { v } else { html_unescape(&v) });
        }
    }
    // (?:[\t\n\r\f ]|/(?!>))*
    while j < n && (is_tag_ws(c[j]) || (c[j] == '/' && c.get(j + 1) != Some(&'>'))) {
        j += 1;
    }
    Some((name, value, j))
}

fn find_from(c: &[char], from: usize, needle: &str) -> Option<usize> {
    let pat: Vec<char> = needle.chars().collect();
    if from > c.len() {
        return None;
    }
    (from..=c.len().saturating_sub(pat.len())).find(|&k| c[k..].starts_with(&pat))
}

/// Python's `HTMLParser.goahead(end=True)`, feeding pyrofork's handler.
fn tokenize(c: &[char], h: &mut Handler) {
    let n = c.len();
    let mut i = 0;
    let s = |a: usize, b: usize| -> String { c[a..b].iter().collect() };
    while i < n {
        let j = c[i..].iter().position(|&x| x == '<').map_or(n, |p| i + p);
        if i < j {
            h.data(&html_unescape(&s(i, j)));
        }
        i = j;
        if i == n {
            break;
        }
        let starts = |p: &str| c[i..].starts_with(&p.chars().collect::<Vec<_>>());
        let starttag = c.get(i + 1).is_some_and(char::is_ascii_alphabetic);
        let k: Option<usize> = if starttag {
            // parse_starttag
            let endpos = locate_tag_end(c, i + 1);
            if c.get(endpos.wrapping_sub(1)) != Some(&'>') || endpos <= i + 1 {
                None
            } else {
                let (tag, mut k) = tag_find(c, i + 1);
                let mut attrs = Vec::new();
                while k < endpos {
                    match attr_find(c, k) {
                        Some((name, value, end)) => {
                            attrs.push((name, value));
                            k = end;
                        }
                        None => break,
                    }
                }
                let rest = s(k, endpos);
                let end = rest.trim_matches(py_isspace);
                if end != ">" && end != "/>" {
                    h.data(&s(i, endpos));
                } else if end.ends_with("/>") {
                    h.start(&tag, &attrs);
                    h.end(&tag);
                } else {
                    h.start(&tag, &attrs);
                }
                Some(endpos)
            }
        } else if starts("</") {
            // parse_endtag
            if find_from(c, i + 2, ">").is_none() {
                None
            } else if !c.get(i + 2).is_some_and(char::is_ascii_alphabetic) {
                if c.get(i + 2) == Some(&'>') {
                    Some(i + 3)
                } else {
                    find_from(c, i + 2, ">").map(|p| p + 1)
                }
            } else {
                let j = locate_tag_end(c, i + 2);
                if c.get(j.wrapping_sub(1)) != Some(&'>') {
                    None
                } else {
                    let (tag, _) = tag_find(c, i + 2);
                    h.end(&tag);
                    Some(j)
                }
            }
        } else if starts("<!--") {
            comment_end(c, i)
        } else if starts("<?") {
            find_from(c, i + 2, ">").map(|p| p + 1)
        } else if starts("<!") {
            if starts("<![CDATA[") {
                find_from(c, i + 9, "]]>").map(|p| p + 3)
            } else if s(i, (i + 9).min(n)).to_lowercase() == "<!doctype" {
                find_from(c, i + 9, ">").map(|p| p + 1)
            } else if starts("<![") {
                find_from(c, i + 3, ">").map(|p| p + 1)
            } else {
                find_from(c, i + 2, ">").map(|p| p + 1)
            }
        } else {
            h.data("<");
            Some(i + 1)
        };
        i = match k {
            Some(k) => k,
            None => {
                // Incomplete at the end of the text: "</" alone is text, everything else is dropped.
                if !starttag && starts("</") && i + 2 == n {
                    h.data("</");
                }
                n
            }
        };
    }
}

/// End of a comment starting at `i` (`--!?>` anywhere, or `-?>` right away).
fn comment_end(c: &[char], i: usize) -> Option<usize> {
    let n = c.len();
    let mut k = i + 4;
    while k + 2 < n {
        if c[k] == '-' && c[k + 1] == '-' {
            if c[k + 2] == '>' {
                return Some(k + 3);
            }
            if c[k + 2] == '!' && c.get(k + 3) == Some(&'>') {
                return Some(k + 4);
            }
        }
        k += 1;
    }
    match (c.get(i + 4), c.get(i + 5)) {
        (Some('>'), _) => Some(i + 5),
        (Some('-'), Some('>')) => Some(i + 6),
        _ => None,
    }
}

/// `re.sub(r"^\s*(<[\w<>=\s\"]*>)\s*", r"\1", text)`
pub(crate) fn strip_leading(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() && py_isspace(chars[i]) {
        i += 1;
    }
    if chars.get(i) != Some(&'<') {
        return text.to_string();
    }
    let in_class = |c: char| {
        c.is_alphanumeric()
            || c == '_'
            || c == '<'
            || c == '>'
            || c == '='
            || c == '"'
            || py_isspace(c)
    };
    let mut run_end = i + 1;
    while run_end < chars.len() && in_class(chars[run_end]) {
        run_end += 1;
    }
    let Some(last_gt) = (i + 1..run_end).rev().find(|&k| chars[k] == '>') else {
        return text.to_string();
    };
    let mut after = last_gt + 1;
    while after < chars.len() && py_isspace(chars[after]) {
        after += 1;
    }
    let group: String = chars[i..=last_gt].iter().collect();
    let rest: String = chars[after..].iter().collect();
    group + &rest
}

/// pyrofork `HTML.parse` (without a client: mentions keep their user ids).
pub fn parse(text: &str) -> Result<ParsedText, ParseError> {
    if !text.contains('<') && !text.contains('&') {
        return Ok(ParsedText {
            text: text.to_string(),
            entities: Vec::new(),
        });
    }
    let text = strip_closing_tags(&strip_leading(text));
    let chars: Vec<char> = text.chars().collect();
    let mut handler = Handler::default();
    tokenize(&chars, &mut handler);
    if let Some(message) = handler.error {
        return Err(ParseError::InvalidDateFormat(message));
    }
    let mut entities: Vec<MessageEntity> = handler
        .entities
        .into_iter()
        .filter(|e| {
            e.length > 0
                && !(e.kind == MessageEntityType::FormattedDate && e.date.unwrap_or(0) <= 0
                    || e.kind == MessageEntityType::TextLink
                        && e.url.as_deref().unwrap_or("").is_empty()
                    || e.kind == MessageEntityType::CustomEmoji
                        && e.custom_emoji_id.unwrap_or(0) == 0)
        })
        .collect();
    entities.sort_by_key(|e| e.offset);
    Ok(ParsedText {
        text: handler.text,
        entities,
    })
}

/// Start and end tags of one entity, or None for kinds HTML does not show.
fn tags(e: &MessageEntity) -> Option<(String, String)> {
    use MessageEntityType as T;
    Some(match e.kind {
        T::Bold => ("<b>".into(), "</b>".into()),
        T::Italic => ("<i>".into(), "</i>".into()),
        T::Underline => ("<u>".into(), "</u>".into()),
        T::Strikethrough => ("<s>".into(), "</s>".into()),
        T::Pre => {
            let language = html_escape(e.language.as_deref().unwrap_or(""));
            if language.is_empty() {
                ("<pre>".into(), "</pre>".into())
            } else {
                (format!("<pre language=\"{language}\">"), "</pre>".into())
            }
        }
        // pyrofork writes every blockquote as expandable (an enum alias); only collapsed ones are here.
        T::Blockquote if e.collapsed == Some(true) => {
            ("<blockquote expandable>".into(), "</blockquote>".into())
        }
        T::Blockquote => ("<blockquote>".into(), "</blockquote>".into()),
        T::Code => ("<code>".into(), "</code>".into()),
        T::Spoiler => ("<spoiler>".into(), "</spoiler>".into()),
        T::TextLink => (
            format!(
                "<a href=\"{}\">",
                html_escape(e.url.as_deref().unwrap_or(""))
            ),
            "</a>".into(),
        ),
        T::TextMention => (
            format!("<a href=\"tg://user?id={}\">", e.user_id?),
            "</a>".into(),
        ),
        T::CustomEmoji => (
            format!(
                "<emoji id=\"{}\">",
                e.custom_emoji_id
                    .map_or("None".to_string(), |v| v.to_string())
            ),
            "</emoji>".into(),
        ),
        T::FormattedDate => {
            let format = date_format_of(e);
            let date = e.date.map_or("None".to_string(), |d| d.to_string());
            let open = if format.is_empty() {
                format!("<tg-time unix=\"{date}\">")
            } else {
                format!("<tg-time unix=\"{date}\" format=\"{format}\">")
            };
            (open, "</tg-time>".into())
        }
        _ => return None,
    })
}

pub(crate) fn date_format_of(e: &MessageEntity) -> String {
    let f = |v: Option<bool>| v.unwrap_or(false);
    date_format(
        f(e.relative),
        [
            ('w', f(e.day_of_week)),
            ('d', f(e.short_date)),
            ('D', f(e.long_date)),
            ('t', f(e.short_time)),
            ('T', f(e.long_time)),
        ],
    )
}

fn escape16(units: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(units.len());
    for &u in units {
        match u {
            0x26 => out.extend("&amp;".encode_utf16()),
            0x3c => out.extend("&lt;".encode_utf16()),
            0x3e => out.extend("&gt;".encode_utf16()),
            0x22 => out.extend("&quot;".encode_utf16()),
            0x27 => out.extend("&#x27;".encode_utf16()),
            u => out.push(u),
        }
    }
    out
}

/// pyrofork `HTML.unparse`: text and entities to HTML.
pub fn unparse(text: &str, entities: &[MessageEntity]) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut sorted: Vec<&MessageEntity> = entities.iter().collect();
    sorted.sort_by_key(|e| (e.offset, std::cmp::Reverse(e.length)));
    let mut offsets: Vec<(Vec<u16>, usize)> = Vec::new();

    fn recursive(
        i: usize,
        sorted: &[&MessageEntity],
        offsets: &mut Vec<(Vec<u16>, usize)>,
    ) -> usize {
        let e = sorted[i];
        let Some((open, close)) = tags(e) else {
            return 1;
        };
        let start = e.offset.max(0) as usize;
        let end = (i64::from(e.offset) + i64::from(e.length)).max(0) as usize;
        offsets.push((open.encode_utf16().collect(), start));
        let mut inner = i + 1;
        while inner < sorted.len() && (sorted[inner].offset.max(0) as usize) < end {
            inner += recursive(inner, sorted, offsets);
        }
        offsets.push((close.encode_utf16().collect(), end));
        inner - i
    }

    let mut i = 0;
    while i < sorted.len() {
        i += recursive(i, &sorted, &mut offsets);
    }
    // Python slicing: indices are clamped, and a later end before an earlier
    // start repeats the text in between (overlapping entities), as pyrofork does.
    let mut text16 = units;
    let mut last = text16.len();
    for (tag, offset) in offsets.iter().rev() {
        let len = text16.len();
        let a = (*offset).min(len);
        let b = last.min(len);
        let mut rebuilt = text16[..a].to_vec();
        rebuilt.extend(tag);
        if b > a {
            rebuilt.extend(escape16(&text16[a..b]));
        }
        rebuilt.extend(&text16[b..]);
        text16 = rebuilt;
        last = *offset;
    }
    let last = last.min(text16.len());
    let mut out = escape16(&text16[..last]);
    out.extend(&text16[last..]);
    String::from_utf16_lossy(&out)
}
