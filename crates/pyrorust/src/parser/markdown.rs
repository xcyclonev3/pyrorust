//! Markdown parse and unparse.
//!
//! Markdown is rewritten into HTML (delimiters become tags, links become
//! `<a>`/`<emoji>`/`<tg-time>`) and handed to the HTML parser. Replacements use the positions of
//! the matches in the text before any replacement.

use std::collections::{BTreeSet, HashMap};
use std::ops::Range;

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

/// A character of the text while Markdown is rewritten, or [`SECTION`]` + i`: the `{` of the
/// placeholder of code section `i`, which the same characters written by the user never equal.
type Symbol = u32;

const SECTION: Symbol = char::MAX as Symbol + 1;
const NEWLINE: Symbol = '\n' as Symbol;

fn symbols(s: &str) -> impl Iterator<Item = Symbol> + '_ {
    s.chars().map(Symbol::from)
}

fn string(symbols: &[Symbol]) -> String {
    symbols
        .iter()
        .map(|s| char::from_u32(*s).unwrap_or('{'))
        .collect()
}

fn find(text: &[Symbol], needle: &[Symbol], start: usize, end: usize) -> Option<usize> {
    if needle.is_empty() || start > end || end > text.len() || end - start < needle.len() {
        return None;
    }
    (start..=end - needle.len()).find(|&k| text[k..k + needle.len()] == *needle)
}

/// The text with each `<code>.*?</code>` (no newline inside) replaced by `{CODE_SECTION_i}`, and
/// the sections, left to right.
fn take_code_sections(text: &str) -> (Vec<Symbol>, Vec<&str>) {
    const OPEN: &str = "<code>";
    const CLOSE: &str = "</code>";
    let mut out = Vec::with_capacity(text.len());
    let mut sections = Vec::new();
    let mut copied = 0;
    let mut at = 0;
    let mut line_end = 0;
    while let Some(start) = text[at..].find(OPEN).map(|p| at + p) {
        if start >= line_end {
            line_end = text[start..].find('\n').map_or(text.len(), |p| start + p);
        }
        let inside = start + OPEN.len();
        let Some(close) = text[inside..line_end].find(CLOSE) else {
            // Nor is there one for the other sections opened on this line.
            at = line_end;
            continue;
        };
        at = inside + close + CLOSE.len();
        out.extend(symbols(&text[copied..start]));
        out.push(SECTION + sections.len() as Symbol);
        out.extend(symbols(&format!("CODE_SECTION_{}}}", sections.len())));
        sections.push(&text[start..at]);
        copied = at;
    }
    out.extend(symbols(&text[copied..]));
    (out, sections)
}

/// The text with the code sections back in the place of their placeholders.
fn restore_code_sections(text: &[Symbol], sections: &[&str]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text.iter();
    while let Some(&s) = rest.next() {
        if let Some(c) = char::from_u32(s) {
            out.push(c);
        } else {
            out.push_str(sections.get((s - SECTION) as usize).unwrap_or(&""));
            rest.find(|s| **s == Symbol::from('}'));
        }
    }
    out
}

/// `MARKDOWN_RE.finditer`: (start, delimiter) of every delimiter match.
fn delimiter_matches(text: &[Symbol]) -> Vec<(usize, &'static str)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let run = text[i..]
            .iter()
            .take(3)
            .take_while(|s| **s == text[i])
            .count();
        let delim = DELIMS
            .iter()
            .find(|d| d.len() <= run && symbols(d).next() == Some(text[i]));
        if let Some(d) = delim {
            out.push((i, *d));
        }
        i += delim.map_or(1, |d| d.len());
    }
    out
}

/// Where the characters of a text are while parts of it are replaced by longer ones (a Fenwick
/// tree of the growth before each character).
struct Positions(Vec<usize>);

impl Positions {
    fn new(len: usize) -> Self {
        Positions(vec![0; len + 1])
    }

    /// The characters from `index` on move by `by`.
    fn shift(&mut self, index: usize, by: usize) {
        let mut i = index + 1;
        while i < self.0.len() {
            self.0[i] += by;
            i += i.isolate_lowest_one();
        }
    }

    /// The first character now at `position` or after it.
    fn first_from(&self, position: usize) -> usize {
        let len = self.0.len() - 1;
        let mut index = 0;
        let mut growth = 0;
        let mut step = len.checked_ilog2().map_or(0, |log| 1 << log);
        while step > 0 {
            let next = index + step;
            if next <= len && next - 1 + growth + self.0[next] < position {
                index = next;
                growth += self.0[next];
            }
            step /= 2;
        }
        index
    }
}

/// Delimiters to tags. pyrofork looks for each delimiter from its position in the text before any
/// replacement, but in the text as it is by then: when the tags already written moved the text, it
/// may take the same delimiter left in a code block before this one.
fn replace_delimiters(text: Vec<Symbol>) -> Vec<Symbol> {
    let matches = delimiter_matches(&text);
    if matches.is_empty() {
        return text;
    }
    // Where each two-character delimiter can be found (backticks are never left behind: the first
    // ones found are always those of the match).
    let mut places: HashMap<&str, BTreeSet<usize>> = HashMap::new();
    for delim in DELIMS.iter().filter(|d| d.len() == 2) {
        let c = symbols(delim).next();
        if matches.iter().any(|(_, d)| d == delim) {
            let pairs = text.windows(2).enumerate();
            let at = pairs.filter(|(_, w)| Some(w[0]) == c && w[0] == w[1]);
            places.insert(delim, at.map(|(i, _)| i).collect());
        }
    }
    let mut positions = Positions::new(text.len());
    // (index, characters replaced, tag)
    let mut edits: Vec<(usize, usize, String)> = Vec::with_capacity(matches.len());
    let mut open: Vec<&str> = Vec::new();
    let mut fixed_width = false;
    let mut line_end = 0;
    for (start, delim) in matches {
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
        let mut at = start;
        if let Some(places) = places.get_mut(delim) {
            let first = places.range(positions.first_from(start)..).next();
            at = first.copied().unwrap_or(start);
            // Nor can the pairs sharing a character with it be found again.
            for place in at.saturating_sub(1)..=at + 1 {
                places.remove(&place);
            }
        }
        let tag = if delim == "```" && opening {
            // The rest of the line is the language.
            if start >= line_end {
                let rest = text[start..].iter();
                line_end = start + rest.take_while(|s| **s != NEWLINE).count();
            }
            edits.push((line_end, 0, "\">".into()));
            positions.shift(line_end, 2);
            "<pre language=\"".to_string()
        } else if opening {
            format!("<{tag}>")
        } else {
            format!("</{tag}>")
        };
        positions.shift(at + delim.len(), tag.len() - delim.len());
        edits.push((at, delim.len(), tag));
    }
    // Stable: the ends of the languages of one line stay in order.
    edits.sort_by_key(|(at, ..)| *at);
    let mut out = Vec::with_capacity(text.len() * 2);
    let mut copied = 0;
    for (at, len, tag) in edits {
        out.extend_from_slice(&text[copied..at]);
        out.extend(symbols(&tag));
        copied = at + len;
    }
    out.extend_from_slice(&text[copied..]);
    out
}

/// A link or custom emoji: ranges of the text.
struct Link {
    is_emoji: bool,
    label: Range<usize>,
    url: Range<usize>,
    full: Range<usize>,
}

fn find_links(text: &[Symbol]) -> Vec<Link> {
    let [open, bang, close] = ['[', '!', ')'].map(Symbol::from);
    let middle = [']', '('].map(Symbol::from);
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut line_end: isize = -1;
    let n = text.len();
    loop {
        let Some(opening) = find(text, &[open], start.min(n), n) else {
            return out;
        };
        if opening as isize > line_end {
            line_end = find(text, &[NEWLINE], opening, n).map_or(n as isize, |p| p as isize);
        }
        let le = line_end as usize;
        let closing = find(text, &middle, opening + 2, le.min(n));
        let end = closing.and_then(|c| find(text, &[close], c + 3, le.min(n)));
        let (Some(closing), Some(end)) = (closing, end) else {
            start = le + 1;
            if start > n {
                return out;
            }
            continue;
        };
        let is_emoji = opening > start && text[opening - 1] == bang;
        out.push(Link {
            is_emoji,
            label: opening + 1..closing,
            url: closing + 2..end,
            full: opening - usize::from(is_emoji)..end + 1,
        });
        start = end + 1;
    }
}

impl Link {
    /// The tag of this link of `text`, or None when it stays as it is written.
    fn markup(&self, text: &[Symbol]) -> Result<Option<Vec<Symbol>>, ParseError> {
        let label = &text[self.label.clone()];
        let tag = |open: &str, close: &str| -> Vec<Symbol> {
            let label = label.iter().copied();
            symbols(open).chain(label).chain(symbols(close)).collect()
        };
        if !self.is_emoji {
            if label.is_empty() {
                return Ok(None);
            }
            let mut markup: Vec<Symbol> = symbols("<a href=\"").collect();
            markup.extend_from_slice(&text[self.url.clone()]);
            markup.extend(tag("\">", "</a>"));
            return Ok(Some(markup));
        }
        let url = string(&text[self.url.clone()]);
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
            let open = format!("<tg-time unix=\"{unix}\" format=\"{format}\">");
            return Ok(Some(tag(&open, "</tg-time>")));
        }
        let id = url
            .strip_prefix("tg://emoji?id=")
            .and_then(|v| custom_emoji_id(Some(v)));
        Ok(id.map(|id| tag(&format!("<emoji id={id}>"), "</emoji>")))
    }
}

/// The first place of `needle` in `text`, in time proportional to both (Knuth-Morris-Pratt).
fn search<'a>(text: impl Iterator<Item = &'a Symbol>, needle: &[Symbol]) -> Option<usize> {
    // For each prefix of the needle, the longest shorter one that ends it.
    let mut shorter = vec![0; needle.len()];
    let mut matched = 0;
    for i in 1..needle.len() {
        while matched > 0 && needle[i] != needle[matched] {
            matched = shorter[matched - 1];
        }
        matched += usize::from(needle[i] == needle[matched]);
        shorter[i] = matched;
    }
    matched = 0;
    for (i, s) in text.enumerate() {
        while matched > 0 && *s != needle[matched] {
            matched = shorter[matched - 1];
        }
        matched += usize::from(*s == needle[matched]);
        if matched == needle.len() {
            return Some(i + 1 - matched);
        }
    }
    None
}

/// What may be spent, in characters read or copied, on links that pyrofork may not replace where
/// they are. A link costs at most the text as it is by then and twice the link. In 4096
/// characters there are at most 682 links; with quotes, which grow the most (`>` and two line
/// breaks become 27 characters), around fewer of them, that adds up to 11 million.
const LINK_WORK: usize = 1 << 24;

/// Links to tags. pyrofork replaces the first text equal to the link from the link's position in
/// the text before any replacement. That is the link itself, unless the text got shorter before it
/// or an equal text was left before it. Once [`LINK_WORK`] is spent on those cases, the links are
/// replaced where they are.
fn replace_links(text: Vec<Symbol>) -> Result<Vec<Symbol>, ParseError> {
    let open = Symbol::from('[');
    let links = find_links(&text);
    let mut work = LINK_WORK;
    let mut out: Vec<Symbol> = Vec::with_capacity(text.len());
    let mut copied = 0;
    // The places in `out` where a text equal to a link could start.
    let mut brackets: Vec<usize> = Vec::new();
    let append = |out: &mut Vec<Symbol>, brackets: &mut Vec<usize>, part: &[Symbol]| {
        let from = out.len();
        let opens = part.iter().enumerate().filter(|(_, s)| **s == open);
        brackets.extend(opens.map(|(i, _)| from + i));
        out.extend_from_slice(part);
    };
    for (i, link) in links.iter().enumerate() {
        let Some(markup) = link.markup(&text)? else {
            continue;
        };
        let start = link.full.start;
        append(&mut out, &mut brackets, &text[copied..start]);
        let full = &text[link.full.clone()];
        let before = usize::from(link.is_emoji);
        let first = brackets.partition_point(|b| *b < start + before);
        let mut elsewhere = start > out.len();
        if let Some(bracket) = brackets.get(first) {
            let from = bracket - before;
            let cost = out.len() - from + 2 * full.len();
            if cost > work {
                return replace_links_in_place(out, &text, start, &links[i..]);
            }
            work -= cost;
            // Without the last character of the link, only a text before it can be found.
            let there = out[from..].iter().chain(&full[..full.len() - 1]);
            elsewhere = search(there, full).is_some();
        }
        if elsewhere {
            out.extend_from_slice(&text[start..]);
            return replace_links_elsewhere(out, &text, &links[i..], work);
        }
        append(&mut out, &mut brackets, &markup);
        copied = link.full.end;
    }
    out.extend_from_slice(&text[copied..]);
    Ok(out)
}

/// The rest of [`replace_links`] from the first link that isn't replaced where it is: `out` is the
/// text so far, with `text` from that link on at its end.
fn replace_links_elsewhere(
    mut out: Vec<Symbol>,
    text: &[Symbol],
    links: &[Link],
    mut work: usize,
) -> Result<Vec<Symbol>, ParseError> {
    // How much of the end of `out` is still the end of `text`.
    let mut same = links.first().map_or(0, |l| text.len() - l.full.start);
    for (i, link) in links.iter().enumerate() {
        let Some(markup) = link.markup(text)? else {
            continue;
        };
        let full = &text[link.full.clone()];
        let cost = out.len() + 2 * full.len();
        if cost > work {
            out.truncate(out.len() - same);
            return replace_links_in_place(out, text, text.len() - same, &links[i..]);
        }
        work -= cost;
        let start = link.full.start.min(out.len());
        if let Some(at) = search(out[start..].iter(), full).map(|p| start + p) {
            same = same.min(out.len() - at - full.len());
            out.splice(at..at + full.len(), markup);
        }
    }
    Ok(out)
}

/// `out` and `text` from `copied` on, with the links from there replaced where they are.
fn replace_links_in_place(
    mut out: Vec<Symbol>,
    text: &[Symbol],
    mut copied: usize,
    links: &[Link],
) -> Result<Vec<Symbol>, ParseError> {
    for link in links {
        let Some(markup) = link.markup(text)? else {
            continue;
        };
        // One before `copied` was replaced already, or its place taken by another.
        if link.full.start >= copied {
            out.extend_from_slice(&text[copied..link.full.start]);
            out.extend(markup);
            copied = link.full.end;
        }
    }
    out.extend_from_slice(&text[copied..]);
    Ok(out)
}

/// Parses Markdown (`strict` escapes HTML first, i.e. ParseMode::Markdown).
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
    let text = blockquote_parser(&text);
    let (text, sections) = take_code_sections(&text);
    let text = replace_links(replace_delimiters(text))?;
    html::parse(&restore_code_sections(&text, &sections))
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

/// Text and entities to Markdown.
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
