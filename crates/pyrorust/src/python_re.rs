//! Python's regular expressions (the `re` module that pyrofork's filters use) on fancy-regex.
//!
//! A pattern is rewritten into fancy-regex's syntax with Python's meaning: `$` also matches before
//! a final line break, `\Z` is the end, `\s` takes the separators `\x1c` to `\x1f`, `\w` is a
//! letter, a number or `_` (no combining marks), `\b` follows that `\w`, `{,n}` is a repeat, a
//! `{` that starts no repeat is a `{`, `[` in a set is a `[`, case-insensitive `i`, `I`, `İ` and
//! `ı` are one letter, and lookarounds can be repeated. The flag `x` drops spaces and comments as
//! Python does, and `a` makes the classes ASCII. Python's errors are errors: nothing to repeat,
//! multiple repeats, references to open or unknown groups, bad escapes.
//!
//! What still differs: `\N{...}` is refused, case-insensitive ASCII patterns (flags `a` and `i`)
//! fold the Kelvin sign and the long s as letters, and the Unicode tables are Rust's (Unicode 16;
//! Python 3.12 has 15).

use std::fmt;

/// A pattern that Python refuses, or that fancy-regex can't compile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegexError(String);

impl fmt::Display for RegexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RegexError {}

/// Compiles a Python pattern; `ignore_case` is `re.IGNORECASE`.
pub fn compile(pattern: &str, ignore_case: bool) -> Result<fancy_regex::Regex, RegexError> {
    let translated = translate(pattern, ignore_case)?;
    fancy_regex::Regex::new(&translated).map_err(|e| RegexError(e.to_string()))
}

/// Python's `finditer`: every match, where an empty match may follow a match right after it ends
/// (Rust skips it), and the search goes on a character after an empty match.
pub fn find_iter<'t>(re: &fancy_regex::Regex, text: &'t str) -> Vec<fancy_regex::Captures<'t>> {
    let mut found = Vec::new();
    let mut pos = 0;
    let mut after_empty = false;
    while pos <= text.len() {
        let Ok(Some(mut c)) = re.captures_from_pos(text, pos) else {
            break;
        };
        let Some(mut m) = c.get(0) else { break };
        if after_empty && m.start() == pos && m.end() == pos {
            // Python's `must_advance`: not the same empty match again.
            let Some(next) = text[pos..].chars().next() else {
                break;
            };
            match re.captures_from_pos(text, pos + next.len_utf8()) {
                Ok(Some(again)) => c = again,
                _ => break,
            }
            match c.get(0) {
                Some(again) => m = again,
                None => break,
            }
        }
        after_empty = m.start() == m.end();
        pos = m.end();
        found.push(c);
    }
    found
}

#[derive(Debug, Clone, Copy, Default)]
struct Flags {
    i: bool,
    m: bool,
    s: bool,
    x: bool,
    a: bool,
}

const WORD: &str = r"\p{L}\p{N}_";
const ASCII_WORD: &str = "0-9A-Za-z_";
const SPACE: &str = r"\s\x1C-\x1F";
const ASCII_SPACE: &str = r" \t\n\r\x0B\x0C";
/// The letters Python's case-insensitive matching takes as one (`str.lower` of each is `i`, or
/// it is the dotless `ı`).
const DOTTED_I: [char; 4] = ['i', 'I', 'İ', 'ı'];

fn error(message: impl Into<String>) -> RegexError {
    RegexError(message.into())
}

/// One item of a set: a character or a class.
enum ClassItem {
    Char(char),
    Range(char, char),
    /// A class's content (`\p{L}\p{N}_`) and whether it is negated.
    Class(&'static str, bool),
}

/// What a repeat would apply to.
#[derive(Debug, Clone, Copy)]
enum Prev {
    /// The start of a pattern, a group or a branch: nothing to repeat.
    Nothing,
    /// An anchor (`^`, `$`, `\A`, `\Z`, `\b`, `\B`): Python doesn't repeat it.
    Anchor,
    /// An item from `start` in the output; a zero-width one (a lookaround) can't be repeated in
    /// fancy-regex and is rewritten.
    Item { start: usize, zero_width: bool },
    /// A repeat.
    Repeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GroupKind {
    Capture(usize),
    /// `(?:...)` and `(?flags:...)`, which fancy-regex flattens.
    Plain,
    Lookaround,
    Other,
}

struct Frame {
    outer_flags: Flags,
    outer_prev: Prev,
    kind: GroupKind,
    start: usize,
    items: usize,
    zero_width_items: usize,
    branches: bool,
}

struct Group {
    /// Its name in the pattern.
    name: Option<String>,
    /// Its name in the output, if it has one.
    output_name: Option<String>,
    open: bool,
}

struct Translator {
    chars: Vec<char>,
    pos: usize,
    out: String,
    frames: Vec<Frame>,
    flags: Flags,
    prev: Prev,
    groups: Vec<Group>,
    /// fancy-regex refuses numbered references in a pattern with named groups: then every group
    /// gets a name.
    named: bool,
}

/// Rewrites a Python pattern into fancy-regex's syntax.
pub(crate) fn translate(pattern: &str, ignore_case: bool) -> Result<String, RegexError> {
    let mut t = Translator {
        chars: pattern.chars().collect(),
        pos: 0,
        out: String::with_capacity(pattern.len() + 16),
        frames: Vec::new(),
        flags: Flags {
            i: ignore_case,
            ..Flags::default()
        },
        prev: Prev::Nothing,
        groups: Vec::new(),
        named: pattern.contains("(?P<"),
    };
    t.global_flags()?;
    if t.flags.i {
        t.out.push_str("(?i)");
    }
    t.run()?;
    Ok(t.out)
}

impl Translator {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.pos + ahead).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek();
        self.pos += usize::from(c.is_some());
        c
    }

    fn eat(&mut self, c: char) -> bool {
        let found = self.peek() == Some(c);
        self.pos += usize::from(found);
        found
    }

    /// The `(?imsx)` groups at the start, the only place Python takes them.
    fn global_flags(&mut self) -> Result<(), RegexError> {
        loop {
            if self.flags.x {
                self.skip_verbose();
            }
            if self.peek() != Some('(') || self.peek_at(1) != Some('?') {
                return Ok(());
            }
            let mut end = self.pos + 2;
            while self.chars.get(end).is_some_and(|c| "aiLmsux".contains(*c)) {
                end += 1;
            }
            if end == self.pos + 2 || self.chars.get(end) != Some(&')') {
                return Ok(());
            }
            let letters: Vec<char> = self.chars[self.pos + 2..end].to_vec();
            self.pos = end + 1;
            for c in letters {
                self.set_flag(c, true)?;
            }
        }
    }

    fn set_flag(&mut self, c: char, on: bool) -> Result<(), RegexError> {
        match c {
            'i' => self.flags.i = on,
            'm' => self.flags.m = on,
            's' => self.flags.s = on,
            'x' => self.flags.x = on,
            'a' => self.flags.a = on,
            'u' => {}
            'L' => {
                return Err(error(
                    "bad inline flag: cannot use 'L' flag with a str pattern",
                ))
            }
            _ => return Err(error(format!("unknown flag {c}"))),
        }
        Ok(())
    }

    /// Skips the spaces and comments of a verbose pattern.
    fn skip_verbose(&mut self) {
        while let Some(c) = self.peek() {
            if c == '#' {
                while self.next().is_some_and(|c| c != '\n') {}
            } else if c.is_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    /// An item that ends here and started at `start` in the output.
    fn item(&mut self, start: usize, zero_width: bool) {
        self.prev = Prev::Item { start, zero_width };
        self.count(zero_width);
    }

    fn anchor(&mut self, text: &str) {
        self.out.push_str(text);
        self.prev = Prev::Anchor;
        self.count(true);
    }

    /// Counts an item of the innermost group.
    fn count(&mut self, zero_width: bool) {
        if let Some(frame) = self.frames.last_mut() {
            frame.items += 1;
            frame.zero_width_items += usize::from(zero_width);
        }
    }

    fn run(&mut self) -> Result<(), RegexError> {
        while let Some(c) = self.next() {
            let start = self.out.len();
            match c {
                c if self.flags.x && c.is_whitespace() => {}
                '#' if self.flags.x => while self.next().is_some_and(|c| c != '\n') {},
                '\\' => self.escape()?,
                '[' => {
                    self.class()?;
                    self.item(start, false);
                }
                '(' => self.group()?,
                ')' => self.close()?,
                '|' => {
                    self.out.push('|');
                    self.prev = Prev::Nothing;
                    if let Some(frame) = self.frames.last_mut() {
                        frame.branches = true;
                    }
                }
                '.' => {
                    self.out.push_str(if self.flags.s { "(?s:.)" } else { "." });
                    self.item(start, false);
                }
                '^' => self.anchor(if self.flags.m { "(?m:^)" } else { "^" }),
                '$' => self.anchor(if self.flags.m { "(?m:$)" } else { r"(?=\n?\z)" }),
                '*' => self.repeat("*", true)?,
                '+' => self.repeat("+", false)?,
                '?' => self.repeat("?", true)?,
                '{' => match self.brace() {
                    Some((quantifier, from_zero)) => self.repeat(&quantifier, from_zero)?,
                    None => {
                        self.out.push_str(r"\{");
                        self.item(start, false);
                    }
                },
                c => {
                    self.literal(c);
                    self.item(start, false);
                }
            }
        }
        if self.frames.is_empty() {
            Ok(())
        } else {
            Err(error("missing ), unterminated subpattern"))
        }
    }

    /// A repeat of the item before, with its `?` (lazy) or `+` (possessive).
    fn repeat(&mut self, quantifier: &str, from_zero: bool) -> Result<(), RegexError> {
        let (start, zero_width) = match self.prev {
            Prev::Nothing | Prev::Anchor => return Err(error("nothing to repeat")),
            Prev::Repeat => return Err(error("multiple repeat")),
            Prev::Item { start, zero_width } => (start, zero_width),
        };
        let modifier = match self.peek() {
            Some(c @ ('?' | '+')) => {
                self.pos += 1;
                Some(c)
            }
            _ => None,
        };
        if zero_width {
            // A zero-width item matches as often as asked once it matches once: repeated from
            // zero it is optional, else it is itself.
            if from_zero {
                let item = self.out.split_off(start);
                if modifier == Some('?') {
                    self.out.push_str(&format!("(?:|{item})"));
                } else {
                    self.out.push_str(&format!("(?:{item}|)"));
                }
            }
        } else {
            self.out.push_str(quantifier);
            if let Some(m) = modifier {
                self.out.push(m);
            }
        }
        self.prev = Prev::Repeat;
        Ok(())
    }

    /// A character to match as it is.
    fn literal(&mut self, c: char) {
        if self.flags.i && !self.flags.a && DOTTED_I.contains(&c) {
            self.out.push_str("[iIİı]");
        } else {
            if is_meta(c) {
                self.out.push('\\');
            }
            self.out.push(c);
        }
    }

    /// `{m,n}` (`{,n}` from 0) and whether it repeats from zero, or `None` when the `{` starts no
    /// repeat.
    fn brace(&mut self) -> Option<(String, bool)> {
        let start = self.pos;
        let digits = |t: &mut Self| {
            let mut s = String::new();
            while let Some(d) = t.peek().filter(char::is_ascii_digit) {
                s.push(d);
                t.pos += 1;
            }
            s
        };
        if self.peek() != Some('}') {
            let low = digits(self);
            let high = if self.eat(',') {
                Some(digits(self))
            } else {
                None
            };
            if self.eat('}') {
                let from_zero = low.trim_start_matches('0').is_empty();
                let low = if low.is_empty() { "0".to_string() } else { low };
                return Some(match high {
                    Some(high) => (format!("{{{low},{high}}}"), from_zero),
                    None => (format!("{{{low}}}"), from_zero),
                });
            }
        }
        self.pos = start;
        None
    }

    fn word(&self) -> &'static str {
        if self.flags.a {
            ASCII_WORD
        } else {
            WORD
        }
    }

    /// The class of `\d`, `\s` or `\w` (and their negations), if `c` names one.
    fn class_escape(&self, c: char) -> Option<(&'static str, bool)> {
        let a = self.flags.a;
        Some(match c {
            'd' | 'D' => (if a { "0-9" } else { r"\p{Nd}" }, c == 'D'),
            's' | 'S' => (if a { ASCII_SPACE } else { SPACE }, c == 'S'),
            'w' | 'W' => (self.word(), c == 'W'),
            _ => return None,
        })
    }

    /// The character of a `\x`, `\u`, `\U` or control escape, if `c` starts one.
    fn char_escape(&mut self, c: char) -> Result<Option<char>, RegexError> {
        let hex = |t: &mut Self, n: usize| -> Result<char, RegexError> {
            let digits: String = (0..n).filter_map(|_| t.next()).collect();
            if digits.chars().count() != n || !digits.chars().all(|d| d.is_ascii_hexdigit()) {
                return Err(error(format!("incomplete escape \\{c}{digits}")));
            }
            u32::from_str_radix(&digits, 16)
                .ok()
                .and_then(char::from_u32)
                .ok_or_else(|| error(format!("bad escape \\{c}{digits}")))
        };
        Ok(Some(match c {
            'a' => '\x07',
            'f' => '\x0C',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'v' => '\x0B',
            'x' => hex(self, 2)?,
            'u' => hex(self, 4)?,
            'U' => hex(self, 8)?,
            'N' => return Err(error(r"\N{...} is not supported")),
            _ => return Ok(None),
        }))
    }

    /// Up to `more` octal digits after `first`.
    fn octal(&mut self, first: char, more: usize) -> Result<char, RegexError> {
        let mut value = first.to_digit(8).unwrap_or(0);
        for _ in 0..more {
            match self.peek().and_then(|d| d.to_digit(8)) {
                Some(d) => {
                    value = value * 8 + d;
                    self.pos += 1;
                }
                None => break,
            }
        }
        if value > 0o377 {
            return Err(error(format!(
                "octal escape value \\{value:o} outside of range 0-0o377"
            )));
        }
        char::from_u32(value).ok_or_else(|| error("bad octal escape"))
    }

    /// An escape outside a set.
    fn escape(&mut self) -> Result<(), RegexError> {
        let start = self.out.len();
        let c = self
            .next()
            .ok_or_else(|| error("bad escape (end of pattern)"))?;
        if let Some((class, negated)) = self.class_escape(c) {
            self.out
                .push_str(&format!("[{}{class}]", if negated { "^" } else { "" }));
            self.item(start, false);
            return Ok(());
        }
        if let Some(ch) = self.char_escape(c)? {
            self.literal(ch);
            self.item(start, false);
            return Ok(());
        }
        match c {
            'A' => self.anchor(r"\A"),
            'Z' => self.anchor(r"\z"),
            'b' | 'B' => {
                let w = self.word();
                // \b: a word character on one side only; \B: on both or neither, and (Python
                // before 3.14) never in an empty text.
                self.anchor(&if c == 'b' {
                    format!("(?:(?<=[{w}])(?![{w}])|(?<![{w}])(?=[{w}]))")
                } else {
                    format!(
                        r"(?:(?<=[{w}])(?=[{w}])|(?<![{w}])(?![{w}])(?:(?<=[\s\S])|(?=[\s\S])))"
                    )
                });
            }
            '0' => {
                let ch = self.octal('0', 2)?;
                self.literal(ch);
                self.item(start, false);
            }
            '1'..='9' => {
                let three_octal = c <= '7'
                    && self.peek().is_some_and(|d| d.is_digit(8))
                    && self.peek_at(1).is_some_and(|d| d.is_digit(8));
                if three_octal {
                    let ch = self.octal(c, 2)?;
                    self.literal(ch);
                } else {
                    let mut number = c.to_string();
                    if let Some(d) = self.peek().filter(char::is_ascii_digit) {
                        number.push(d);
                        self.pos += 1;
                    }
                    let reference = self.reference(&number)?;
                    self.out.push_str(&reference);
                }
                self.item(start, false);
            }
            c if c.is_ascii_alphanumeric() => return Err(error(format!("bad escape \\{c}"))),
            c => {
                self.literal(c);
                self.item(start, false);
            }
        }
        Ok(())
    }

    /// A reference to the group of `number`, which Python takes only once the group is closed.
    fn reference(&self, number: &str) -> Result<String, RegexError> {
        let index: usize = number
            .parse()
            .map_err(|_| error(format!("invalid group reference {number}")))?;
        let group = index
            .checked_sub(1)
            .and_then(|i| self.groups.get(i))
            .ok_or_else(|| error(format!("invalid group reference {number}")))?;
        if group.open {
            return Err(error("cannot refer to an open group"));
        }
        Ok(match &group.output_name {
            Some(name) => format!("(?P={name})"),
            None => format!("\\{number}"),
        })
    }

    /// A group: `(`, `(?:`, `(?P<name>`, lookarounds, `(?P=name)`, comments, atomic groups,
    /// conditionals and scoped flags.
    fn group(&mut self) -> Result<(), RegexError> {
        let start = self.out.len();
        if !self.eat('?') {
            let name = self
                .named
                .then(|| format!("__group{}", self.groups.len() + 1));
            self.capture(name.as_deref(), name.clone());
            return Ok(());
        }
        let c = self
            .next()
            .ok_or_else(|| error("unexpected end of pattern"))?;
        match c {
            ':' => self.open("(?:", GroupKind::Plain),
            '=' => self.open("(?=", GroupKind::Lookaround),
            '!' => self.open("(?!", GroupKind::Lookaround),
            '>' => self.open("(?>", GroupKind::Other),
            '<' => match self.next() {
                Some('=') => self.open("(?<=", GroupKind::Lookaround),
                Some('!') => self.open("(?<!", GroupKind::Lookaround),
                other => {
                    return Err(error(format!(
                        "unknown extension ?<{}",
                        other.map(String::from).unwrap_or_default()
                    )))
                }
            },
            'P' => match self.next() {
                Some('<') => {
                    let name = self.until('>')?;
                    if !is_identifier(&name) {
                        return Err(error(format!("bad character in group name {name:?}")));
                    }
                    if self.groups.iter().any(|g| g.name.as_deref() == Some(&name)) {
                        return Err(error(format!("redefinition of group name {name:?}")));
                    }
                    self.capture(Some(&name), Some(name.clone()));
                }
                Some('=') => {
                    let name = self.until(')')?;
                    let group = self
                        .groups
                        .iter()
                        .find(|g| g.name.as_deref() == Some(&name))
                        .ok_or_else(|| error(format!("unknown group name {name:?}")))?;
                    if group.open {
                        return Err(error("cannot refer to an open group"));
                    }
                    self.out.push_str(&format!("(?P={name})"));
                    self.item(start, false);
                }
                other => {
                    return Err(error(format!(
                        "unknown extension ?P{}",
                        other.map(String::from).unwrap_or_default()
                    )))
                }
            },
            '#' => {
                self.until(')')?;
            }
            '(' => {
                let condition = self.until(')')?;
                let condition = match condition.parse::<usize>() {
                    Ok(n) if self.named => self
                        .groups
                        .get(n.wrapping_sub(1))
                        .and_then(|g| g.output_name.clone())
                        .unwrap_or(condition),
                    _ => condition,
                };
                self.open(&format!("(?({condition})"), GroupKind::Other);
            }
            c if "aiLmsux-".contains(c) => self.scoped_flags(c)?,
            c => return Err(error(format!("unknown extension ?{c}"))),
        }
        Ok(())
    }

    /// A capturing group, named `name` in the output.
    fn capture(&mut self, name: Option<&str>, python_name: Option<String>) {
        let index = self.groups.len() + 1;
        self.groups.push(Group {
            name: python_name,
            output_name: name.map(str::to_string),
            open: true,
        });
        match name {
            Some(name) => self.open(&format!("(?P<{name}>"), GroupKind::Capture(index)),
            None => self.open("(", GroupKind::Capture(index)),
        }
    }

    /// The text up to `end`, which is skipped.
    fn until(&mut self, end: char) -> Result<String, RegexError> {
        let mut text = String::new();
        loop {
            match self.next() {
                Some(c) if c == end => return Ok(text),
                Some(c) => text.push(c),
                None => return Err(error(format!("missing {end}"))),
            }
        }
    }

    fn open(&mut self, group: &str, kind: GroupKind) {
        self.frames.push(Frame {
            outer_flags: self.flags,
            outer_prev: self.prev,
            kind,
            start: self.out.len(),
            items: 0,
            zero_width_items: 0,
            branches: false,
        });
        self.out.push_str(group);
        self.prev = Prev::Nothing;
    }

    fn close(&mut self) -> Result<(), RegexError> {
        let frame = self
            .frames
            .pop()
            .ok_or_else(|| error("unbalanced parenthesis"))?;
        self.out.push(')');
        self.flags = frame.outer_flags;
        self.prev = frame.outer_prev;
        if let GroupKind::Capture(index) = frame.kind {
            if let Some(group) = self.groups.get_mut(index - 1) {
                group.open = false;
            }
        }
        // fancy-regex flattens a plain group: one of lookarounds and anchors only is zero-width.
        let zero_width = match frame.kind {
            GroupKind::Lookaround => true,
            GroupKind::Plain => !frame.branches && frame.items == frame.zero_width_items,
            _ => false,
        };
        self.item(frame.start, zero_width);
        Ok(())
    }

    /// `(?flags-flags:...)`: only the group's content has them.
    fn scoped_flags(&mut self, first: char) -> Result<(), RegexError> {
        let outer = self.flags;
        let mut on = true;
        let mut c = first;
        loop {
            if c == '-' {
                if !on {
                    return Err(error("bad inline flag"));
                }
                on = false;
            } else {
                if !on && !"imsx".contains(c) {
                    return Err(error(format!(
                        "bad inline flag: cannot turn off flag {c:?}"
                    )));
                }
                self.set_flag(c, on)?;
            }
            c = self.next().ok_or_else(|| error("missing -, : or )"))?;
            match c {
                ':' => break,
                ')' => return Err(error("global flags not at the start of the expression")),
                c if !"aiLmsux-".contains(c) => {
                    return Err(error(format!("unknown flag {c}")));
                }
                _ => {}
            }
        }
        let inner = self.flags;
        self.flags = outer;
        let group = match (outer.i, inner.i) {
            (false, true) => "(?i:",
            (true, false) => "(?-i:",
            _ => "(?:",
        };
        self.open(group, GroupKind::Plain);
        self.flags = inner;
        Ok(())
    }

    /// A set, `[...]`.
    fn class(&mut self) -> Result<(), RegexError> {
        let negated = self.eat('^');
        let mut items: Vec<ClassItem> = Vec::new();
        loop {
            let c = self
                .next()
                .ok_or_else(|| error("unterminated character set"))?;
            if c == ']' && !items.is_empty() {
                break;
            }
            let first = self.class_item(c)?;
            if self.peek() == Some('-') {
                self.pos += 1;
                let that = self
                    .next()
                    .ok_or_else(|| error("unterminated character set"))?;
                if that == ']' {
                    items.push(first);
                    items.push(ClassItem::Char('-'));
                    break;
                }
                let second = self.class_item(that)?;
                match (first, second) {
                    (ClassItem::Char(lo), ClassItem::Char(hi)) if lo <= hi => {
                        items.push(ClassItem::Range(lo, hi));
                    }
                    _ => return Err(error("bad character range")),
                }
            } else {
                items.push(first);
            }
        }
        self.out.push('[');
        if negated {
            self.out.push('^');
        }
        let fold_i = self.flags.i && !self.flags.a;
        for item in items {
            match item {
                ClassItem::Char(c) if fold_i && DOTTED_I.contains(&c) => {
                    DOTTED_I.iter().for_each(|&c| self.out.push(c));
                }
                ClassItem::Char(c) => push_class_char(&mut self.out, c),
                ClassItem::Range(lo, hi) => {
                    push_class_char(&mut self.out, lo);
                    self.out.push('-');
                    push_class_char(&mut self.out, hi);
                    if fold_i && DOTTED_I.iter().any(|c| (lo..=hi).contains(c)) {
                        DOTTED_I.iter().for_each(|&c| self.out.push(c));
                    }
                }
                ClassItem::Class(class, false) => self.out.push_str(class),
                ClassItem::Class(class, true) => self.out.push_str(&format!("[^{class}]")),
            }
        }
        self.out.push(']');
        Ok(())
    }

    /// One item of a set, from its first character.
    fn class_item(&mut self, c: char) -> Result<ClassItem, RegexError> {
        if c != '\\' {
            return Ok(ClassItem::Char(c));
        }
        let c = self
            .next()
            .ok_or_else(|| error("bad escape (end of pattern)"))?;
        if let Some((class, negated)) = self.class_escape(c) {
            return Ok(ClassItem::Class(class, negated));
        }
        if let Some(ch) = self.char_escape(c)? {
            return Ok(ClassItem::Char(ch));
        }
        match c {
            'b' => Ok(ClassItem::Char('\x08')),
            '0'..='7' => Ok(ClassItem::Char(self.octal(c, 2)?)),
            c if c.is_ascii_alphanumeric() => Err(error(format!("bad escape \\{c}"))),
            c => Ok(ClassItem::Char(c)),
        }
    }
}

/// Python's `str.isidentifier`, near enough for group names.
fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c == '_' || c.is_alphabetic())
        && chars.all(|c| c == '_' || c.is_alphanumeric())
}

/// Whether `c` has a meaning outside a set.
fn is_meta(c: char) -> bool {
    matches!(
        c,
        '\\' | '.'
            | '+'
            | '*'
            | '?'
            | '('
            | ')'
            | '|'
            | '['
            | ']'
            | '{'
            | '}'
            | '^'
            | '$'
            | '#'
            | '&'
            | '-'
            | '~'
    )
}

/// A character of a set, escaped where fancy-regex gives it a meaning (nested sets, `&&`, `--`,
/// `~~`).
fn push_class_char(out: &mut String, c: char) {
    if matches!(c, '\\' | '[' | ']' | '^' | '-' | '&' | '~') {
        out.push('\\');
    }
    out.push(c);
}

#[cfg(test)]
mod tests {
    use super::{compile, find_iter};

    #[test]
    fn python_meanings() {
        for (pattern, text, expected) in [
            ("^hi$", "hi\n", true),
            (r"^hi\Z", "hi\n", false),
            (r"^\s$", "\x1c", true),
            (r"^\w$", "\u{301}", false),
            (r"^\w$", "½", true),
            ("^a{,2}b$", "aab", true),
            ("^a{x}$", "a{x}", true),
            ("^[[:alpha:]]+$", "[:a]", false),
            ("[[:alpha:]]+$", "[:a]", true),
            ("(?i)^istanbul$", "İSTANBUL", true),
            ("(?i)^[h-j]$", "ı", true),
            (r"(\w)\1", "aa", true),
            (r"(?P<x>a)(?P=x)", "aa", true),
            (r"(?P<x>a)(b)\2\1", "abba", true),
            (r"\bfoo\b", "a foo.", true),
            (r"\bfoo\b", "éfoo", false),
            (r"(?x) a b # comment", "ab", true),
            (r"(?x)[ ]", " ", true),
            (r"(?m)^b$", "a\nb\nc", true),
            (r"(?s:a.b)c|^a.b$", "a\nb", false),
            (r"(?s:a.b)", "a\nb", true),
            (r"(?-i:a)", "a", true),
            (r"^\101\0$", "A\0", true),
            (r"[\d-]+$", "1-2", true),
            (r"(?=a)+a", "a", true),
            (r"(?=b)*a", "a", true),
            (r"x(?:(?<=x))*?y", "xy", true),
            (r"\B", "", false),
            (r"\B", " ", true),
        ] {
            let re = compile(pattern, false).unwrap_or_else(|e| panic!("{pattern}: {e}"));
            assert_eq!(
                re.is_match(text).unwrap(),
                expected,
                "{pattern} on {text:?}"
            );
        }
    }

    #[test]
    fn python_errors() {
        for pattern in [
            r"\p{L}",
            "a(",
            "a)",
            r"[a",
            r"\N{DIGIT ONE}",
            "(?<n>a)",
            "a(?i)b",
            "^{,2}",
            "a**",
            "^*",
            r"(a\1)",
            r"\1(a)",
            "(?P<x>a(?P=x))",
            "(?x)a{1} {2}",
        ] {
            assert!(compile(pattern, false).is_err(), "{pattern}");
        }
    }

    #[test]
    fn empty_matches_as_python() {
        let re = compile(r"\w{,2}", false).unwrap();
        let spans: Vec<(usize, usize)> = find_iter(&re, "ab,c")
            .iter()
            .filter_map(|c| c.get(0).map(|m| (m.start(), m.end())))
            .collect();
        assert_eq!(spans, [(0, 2), (2, 2), (3, 4), (4, 4)]);
    }
}
