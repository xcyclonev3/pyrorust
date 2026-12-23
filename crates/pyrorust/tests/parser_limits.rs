//! The text parsers on hostile and on generated texts: the time and the output stay proportional to
//! the text, and what they return is what they returned when every replacement copied the whole
//! text (`vectors/parser_generated.txt`, recorded before that changed).

#![allow(clippy::unwrap_used, clippy::panic)]

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use pyrorust::parser::{parse, ParseMode};

const MODES: [ParseMode; 3] = [ParseMode::Default, ParseMode::Markdown, ParseMode::Html];

/// xorshift64*: the same texts on every machine.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 32) as usize) % n
    }

    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.below(from.len())]
    }
}

const DELIMITERS: &[&str] = &[
    "**", "__", "--", "~~", "||", "`", "```", "*", "_", "-", "~", "|", "***", "----", "````",
];
const LINKS: &[&str] = &[
    "[a](b)",
    "[link](https://example.com/?a=1&b=2)",
    "[**bold** link](http://x.y)",
    "[u](tg://user?id=123)",
    "![😀](tg://emoji?id=5368324170671202286)",
    "![e](tg://emoji?id=0000000000000000001)",
    "![e](tg://emoji?id=x)",
    "[e](tg://emoji?id=x)",
    "![x](http://no.emoji)",
    "[x](http://no.emoji)",
    "![t](tg://time?unix=1700000000&format=dT)",
    "![t](tg://time?unix=1700000000&other=a_long_ignored_value)",
    "![t](tg://time?unix=1&amp;format=r)",
    "[1]",
    "[[1]](u)",
    "[a[b](c)",
    "[a]([b](c)",
    "[](u)",
    "[a](",
    "[a](\nb)",
    "[q\">](</a>)",
    "[`](`)",
    "[a](b**c**)",
    "[a](<code>x</code>)",
    "[<code>x</code>](b)",
    "![<code>x</code>](tg://emoji?id=01)",
    "![",
    "[",
    "](",
    ")",
    "](x)",
];
const TAGS: &[&str] = &[
    "<b>",
    "</b>",
    "<i>",
    "</i>",
    "<u>",
    "<s>",
    "</s>",
    "<strong>",
    "</strong>",
    "<code>",
    "</code>",
    "<code>x</code>",
    "<code>**no**</code>",
    "<code>[a](b)</code>",
    "<pre>",
    "<pre language=\"py\">",
    "</pre>",
    "<spoiler>",
    "</spoiler>",
    "<blockquote>",
    "<blockquote expandable>",
    "</blockquote>",
    "<a href=\"https://t.me\">",
    "<a href='tg://user?id=42'>",
    "<a href=x>",
    "</a>",
    "<emoji id=\"1\">",
    "<emoji id=007>",
    "</emoji>",
    "<tg-time unix=\"1700000000\" format=\"r\">",
    "</tg-time>",
    "<br/>",
    "<unknown>",
    "<",
    "</",
    ">",
    "<a href=\"",
    "<!-- c -->",
    "<!--",
    "<!x>",
    "<?p>",
    "</ x>",
];
const TEXT: &[&str] = &[
    "word",
    "a b",
    "é",
    "😀",
    "👨\u{200d}👩\u{200d}👧",
    "日本",
    "\u{301}",
    "&amp;",
    "&lt;b&gt;",
    "&#x1F600;",
    "&notit;",
    "&",
    "&gt;",
    "\"",
    "'",
    "x",
    ".",
    "{",
    "}",
    "{0}",
    "\u{1c}",
    "\u{85}",
    "\0",
    "\u{10ffff}",
];
const LINES: &[&str] = &[
    "\n",
    "\n>",
    "\n> quote",
    "\n**>",
    "\n**> more",
    "\n&gt;",
    "\n```py\n",
    "\n```\n",
    "\n\n",
    "\u{2028}",
];
const SPACES: &[&str] = &[" ", " ", "  ", "\t", "\u{a0}"];

/// The text number `n`: markup of every kind, mostly broken, dense in one kind or mixed.
fn generated(n: u64) -> String {
    let mut rng = Rng(n.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let all = [DELIMITERS, LINKS, TAGS, TEXT, LINES, SPACES];
    // Few kinds in most texts, so that some are made of delimiters or links only.
    let kinds: Vec<&[&str]> = (0..1 + rng.below(6))
        .map(|_| all[rng.below(all.len())])
        .collect();
    let pieces = match rng.below(50) {
        0 => 400 + rng.below(400),
        1..=9 => 40 + rng.below(80),
        _ => 1 + rng.below(30),
    };
    let mut text = String::new();
    if n.is_multiple_of(1000) {
        // As long as a message, and the links aren't where they were: the most work there is.
        text.push_str("![x](tg://emoji?id=01)");
        while text.chars().count() < 4050 {
            let kind = kinds[rng.below(kinds.len())];
            let from = if rng.below(2) == 0 { LINKS } else { kind };
            text.push_str(rng.pick(from));
        }
        return text;
    }
    for _ in 0..pieces {
        let kind = kinds[rng.below(kinds.len())];
        text.push_str(rng.pick(kind));
    }
    text
}

/// Everything a parse returns, written out without depending on the `Debug` of an entity.
fn written(text: &str, mode: ParseMode) -> String {
    match parse(text, mode) {
        Ok(parsed) => {
            let mut out = format!("{}\n", parsed.text);
            for e in &parsed.entities {
                writeln!(
                    out,
                    "{:?} {} {} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?}",
                    e.kind,
                    e.offset,
                    e.length,
                    e.url,
                    e.user_id,
                    e.language,
                    e.custom_emoji_id,
                    e.collapsed,
                    e.date,
                    e.relative,
                    e.short_time,
                    e.long_time,
                    e.short_date,
                    e.long_date,
                    e.day_of_week,
                )
                .unwrap();
            }
            out
        }
        Err(e) => format!("error {e}"),
    }
}

fn fnv(hash: &mut u64, text: &str) {
    for b in text.bytes().chain([0xff]) {
        *hash = (*hash ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
    }
}

const BATCHES: u64 = 300;
const BATCH: u64 = 100;

fn digests() -> Vec<String> {
    (0..BATCHES)
        .map(|batch| {
            let mut hash = 0xcbf2_9ce4_8422_2325;
            for n in batch * BATCH..(batch + 1) * BATCH {
                let text = generated(n);
                for mode in MODES {
                    fnv(&mut hash, &written(&text, mode));
                }
            }
            format!("{hash:016x}")
        })
        .collect()
}

#[test]
fn generated_texts_parse_as_recorded() {
    let recorded: Vec<&str> = include_str!("vectors/parser_generated.txt")
        .lines()
        .collect();
    let now = digests();
    assert_eq!(recorded.len(), now.len());
    let changed: Vec<usize> = (0..now.len()).filter(|&i| recorded[i] != now[i]).collect();
    assert!(
        changed.is_empty(),
        "texts of these batches of {BATCH} parse differently: {changed:?}"
    );
}

/// Writes the file `generated_texts_parse_as_recorded` reads. Only for a wanted change of results.
#[test]
#[ignore = "records the results of the parser as it is"]
fn record_generated_texts() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/vectors/parser_generated.txt"
    );
    std::fs::write(path, digests().join("\n") + "\n").unwrap();
}

/// `<code>` sections that each hold three names of the next section's placeholder.
fn bomb(levels: usize) -> String {
    (1..=levels)
        .map(|i| {
            let name = format!("{{CODE_SECTION_{i}}}");
            format!("<code>{}</code>", name.repeat(3))
        })
        .collect()
}

#[test]
fn a_placeholder_written_by_the_user_stays_text() {
    let parsed = parse(
        "{CODE_SECTION_0} <code>a {CODE_SECTION_1}</code> <code>b</code>",
        ParseMode::Default,
    )
    .unwrap();
    assert_eq!(parsed.text, "{CODE_SECTION_0} a {CODE_SECTION_1} b");
    let at: Vec<(i32, i32)> = parsed
        .entities
        .iter()
        .map(|e| (e.offset, e.length))
        .collect();
    assert_eq!(at, [(17, 18), (36, 1)]);

    // Inside a link the sections move with the label.
    let parsed = parse(
        "[<code>a</code>{CODE_SECTION_0}](u) <code>b</code>",
        ParseMode::Default,
    )
    .unwrap();
    assert_eq!(parsed.text, "a{CODE_SECTION_0} b");
}

#[test]
fn nested_placeholders_do_not_multiply() {
    // Few levels first: three more multiplied the output by 27, and 64 would exhaust the memory of
    // the machine if they ever did again.
    for levels in [2, 5, 8, 64] {
        let text = bomb(levels);
        assert!(text.chars().count() <= 4096, "{}", text.len());
        let parsed = parse(&text, ParseMode::Default).unwrap();
        assert!(
            parsed.text.len() <= text.len(),
            "{levels} levels: {} bytes became {}",
            text.len(),
            parsed.text.len()
        );
        assert_eq!(parsed.entities.len(), levels);
    }
}

/// The most work links can ask for in a text as long as a message: hundreds of them, none where it
/// was, in a text that quotes make nine times longer. All are replaced as pyrofork does.
#[test]
fn links_of_a_long_message_are_replaced_as_recorded() {
    let text = format!(
        "![x](tg://emoji?id=01){}\n{}z",
        "[`](`)".repeat(400),
        ">\n\n".repeat(557)
    );
    assert_eq!(text.chars().count(), 4095);
    let parsed = parse(&text, ParseMode::Default).unwrap();
    assert_eq!((parsed.text.len(), parsed.entities.len()), (1121, 559));
}

/// Past the work allowed, links are replaced where they are: each by its own label and address.
#[test]
fn links_past_the_work_allowed_keep_their_own_labels() {
    let links: String = (0..20_000).map(|i| format!("[l{i}](u{i}) ")).collect();
    let parsed = parse(
        &format!("![x](tg://emoji?id=0000000000000000001){links}"),
        ParseMode::Default,
    )
    .unwrap();
    let units: Vec<u16> = parsed.text.encode_utf16().collect();
    let mut checked = 0;
    for e in &parsed.entities {
        let Some(url) = &e.url else { continue };
        let at = e.offset as usize..(e.offset + e.length) as usize;
        let label = String::from_utf16(&units[at]).unwrap();
        assert_eq!(label.replace('l', "u"), *url);
        checked += 1;
    }
    assert!(checked > 19_000, "{checked} links");

    // The brackets left in the labels make no links with the text after them.
    for repeats in [1000, 3000, 20_000] {
        let text = format!("![x](tg://emoji?id=01){}", "[[`](`)".repeat(repeats));
        let parsed = parse(&text, ParseMode::Default).unwrap();
        let longest = parsed.entities.iter().map(|e| e.length).max();
        assert_eq!(longest, Some(2), "{repeats} links");
    }
}

/// The time for four times the text is about four times as long, up to 256 KiB: sixteen times when
/// a pass copies or searches the whole text for each match.
#[test]
fn time_grows_with_the_text() {
    let patterns = [
        ("", "||"),
        ("", "**"),
        ("", "`"),
        ("", "```\n"),
        ("", "```"),
        ("", "**__--~~||"),
        ("", "`--`||"),
        ("", "[a](b)"),
        ("", "[[a](b)"),
        ("", "[a]([b)"),
        ("", "![x](y)[x](y)"),
        ("![x](tg://emoji?id=01)", "[a](b)"),
        ("", "![a](tg://emoji?id=1)"),
        ("", "![a](tg://emoji?id=01)"),
        (
            "",
            "![a](tg://time?unix=1&x=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa)",
        ),
        ("", "["),
        ("", "[a]("),
        ("", "<code>x</code>"),
        ("", "<code>"),
        ("", "<b>x"),
        ("", "<b><i><u><s><a href=x>&lt;"),
        ("", "</b>"),
        ("", "<a x='"),
        ("<a", " x='\" y=\"'"),
        ("", "<!--"),
        ("", "<!-->"),
        ("", "&"),
        ("", "&#1"),
        ("", "\n>a"),
        ("", "**>a\nb\n"),
    ];
    // The default mode goes through every pass, the HTML parser included.
    let time = |text: &str| {
        let runs = (0..3).map(|_| {
            let from = Instant::now();
            let _ = std::hint::black_box(parse(text, ParseMode::Default));
            from.elapsed()
        });
        // Below a millisecond the clock and the caches weigh more than the text.
        runs.min().unwrap().max(Duration::from_millis(1))
    };
    let check = |name: &str, text: &dyn Fn(usize) -> String| {
        let mut before: Option<Duration> = None;
        for size in [16, 64, 256] {
            let now = time(&text(size * 1024));
            if let Some(before) = before {
                let ratio = now.as_secs_f64() / before.as_secs_f64();
                assert!(
                    ratio < 10.0,
                    "{name}: {size} KiB took {now:?}, a quarter {before:?}"
                );
            }
            before = Some(now);
        }
    };
    for (start, unit) in patterns {
        check(&format!("{start:?}{unit:?}"), &|size| {
            start.to_string() + &unit.repeat((size - start.len()) / unit.len())
        });
    }
    // Few long links that aren't where they were, almost found at each place.
    check("long links", &|size| {
        let run = "[".repeat(size / 8);
        let lines: String = (0..8).map(|i| format!("{run}](b{i})\n")).collect();
        format!("![x](tg://emoji?id=0000000000000000001){lines}")
    });
}
