//! Generates `RpcErrorKind` from `source/*.tsv` with pyrofork's class names
//! (port of pyrofork compiler/errors/compiler.py).

use std::collections::HashMap;
use std::error::Error;
use std::fmt::Write as _;
use std::path::Path;

/// pyrofork imports the code modules in this order; for an id under several
/// codes, the class of the module imported last is the one exported.
const IMPORT_ORDER: [&str; 8] = [
    "420_FLOOD",
    "303_SEE_OTHER",
    "406_NOT_ACCEPTABLE",
    "403_FORBIDDEN",
    "500_INTERNAL_SERVER_ERROR",
    "401_UNAUTHORIZED",
    "400_BAD_REQUEST",
    "503_SERVICE_UNAVAILABLE",
];

/// Exported later by pyrogram.errors itself, shadowing any sub class of that name.
const RESERVED: [&str; 1] = ["UnknownError"];

/// Python's `re.sub(r"(.)([A-Z][a-z]+)", r"\1_\2", s)` then
/// `re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", s)` then `.lower()`.
fn snek(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut first = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if i + 2 < c.len() && c[i + 1].is_ascii_uppercase() && c[i + 2].is_ascii_lowercase() {
            first.push(c[i]);
            first.push('_');
            first.push(c[i + 1]);
            let mut j = i + 2;
            while j < c.len() && c[j].is_ascii_lowercase() {
                first.push(c[j]);
                j += 1;
            }
            i = j;
        } else {
            first.push(c[i]);
            i += 1;
        }
    }
    let mut second = String::new();
    let mut i = 0;
    while i < first.len() {
        let a = first[i];
        if i + 1 < first.len()
            && (a.is_ascii_lowercase() || a.is_ascii_digit())
            && first[i + 1].is_ascii_uppercase()
        {
            second.push(a);
            second.push('_');
            second.push(first[i + 1]);
            i += 2;
        } else {
            second.push(a);
            i += 1;
        }
    }
    second.to_lowercase()
}

/// Python's `str.title()`: a letter is uppercased after a non-letter.
fn title(s: &str) -> String {
    let mut out = String::new();
    let mut prev_cased = false;
    for ch in s.chars() {
        if prev_cased {
            out.extend(ch.to_lowercase());
        } else {
            out.extend(ch.to_uppercase());
        }
        prev_cased = ch.is_alphabetic();
    }
    out
}

/// pyrofork's sub class name for an error id.
fn class_name(id: &str) -> String {
    let s = id.replace("_X", "_");
    let camel: String = snek(&s).split('_').map(title).collect();
    let camel = match camel.strip_prefix('2') {
        Some(rest) => format!("Two{rest}"),
        None => camel,
    };
    camel.replace(' ', "")
}

/// A csv field: quoted fields lose their quotes and `""` becomes `"`.
fn field(raw: &str) -> String {
    match raw.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        Some(inner) => inner.replace("\"\"", "\""),
        None => raw.to_string(),
    }
}

struct Row {
    code: i32,
    id: String,
    class: String,
    description: String,
}

fn rust_str(s: &str) -> String {
    format!("{s:?}")
}

/// Telegram's description as Markdown text: its `<...>` are placeholders,
/// not HTML tags.
fn doc_text(s: &str) -> String {
    s.replace('<', "&lt;").replace('>', "&gt;")
}

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=source");
    let mut files: Vec<String> = std::fs::read_dir("source")?
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .filter(|name| name.ends_with(".tsv") && name != "class_names.tsv")
        .collect();
    let rank = |name: &str| {
        let stem = name.trim_end_matches(".tsv");
        IMPORT_ORDER
            .iter()
            .position(|s| *s == stem)
            .map_or(-1, |p| p as i64)
    };
    files.sort_by_key(|f| (rank(f), f.clone()));

    let mut overrides = HashMap::new();
    for line in std::fs::read_to_string("source/class_names.tsv")?
        .lines()
        .skip(1)
    {
        let parts: Vec<&str> = line.split('\t').collect();
        if let [code, id, name] = parts[..] {
            overrides.insert((code.parse::<i32>()?, id.to_string()), name.to_string());
        }
    }

    let mut rows = Vec::new();
    let mut categories = Vec::new();
    for file in &files {
        let stem = file.trim_end_matches(".tsv");
        let (code, category) = stem.split_once('_').ok_or("bad file name")?;
        let code: i32 = code.parse()?;
        categories.push((code, category.to_string()));
        for line in std::fs::read_to_string(Path::new("source").join(file))?
            .lines()
            .skip(1)
        {
            if line.trim().is_empty() {
                continue;
            }
            let (id, description) = line
                .split_once('\t')
                .ok_or_else(|| format!("{file}: {line}"))?;
            let id = field(id);
            let class = overrides
                .get(&(code, id.clone()))
                .cloned()
                .unwrap_or_else(|| class_name(&id));
            rows.push(Row {
                code,
                id,
                class,
                description: field(description),
            });
        }
    }

    // The exported row of each class name: the last one in import order.
    let mut exported: HashMap<String, usize> = HashMap::new();
    for (index, row) in rows.iter().enumerate() {
        exported.insert(row.class.clone(), index);
    }
    let variant = |index: usize, row: &Row| {
        if exported.get(&row.class) == Some(&index) && !RESERVED.contains(&row.class.as_str()) {
            row.class.clone()
        } else {
            format!("{}{}", row.class, row.code)
        }
    };

    let mut code = String::new();
    writeln!(
        code,
        "/// A known RPC error: one variant per (code, id) of pyrofork's error tables."
    )?;
    writeln!(code, "///")?;
    writeln!(
        code,
        "/// Variant names are pyrofork's class names; an id that exists under several"
    )?;
    writeln!(
        code,
        "/// codes keeps the plain name for the code pyrofork exports and gets the code"
    )?;
    writeln!(
        code,
        "/// as suffix for the others (`PeerIdInvalid`, `PeerIdInvalid404`)."
    )?;
    writeln!(code, "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]")?;
    writeln!(code, "#[non_exhaustive]")?;
    writeln!(code, "pub enum RpcErrorKind {{")?;
    for (i, row) in rows.iter().enumerate() {
        writeln!(
            code,
            "    #[doc = {}]",
            rust_str(&format!(
                "`{} {}`: {}",
                row.code,
                row.id,
                doc_text(&row.description)
            ))
        )?;
        writeln!(code, "    {},", variant(i, row))?;
    }
    writeln!(code, "}}")?;
    writeln!(code, "impl RpcErrorKind {{")?;
    writeln!(code, "    /// Every known kind.")?;
    writeln!(code, "    pub const ALL: &'static [RpcErrorKind] = &[")?;
    for (i, row) in rows.iter().enumerate() {
        writeln!(code, "        RpcErrorKind::{},", variant(i, row))?;
    }
    writeln!(code, "    ];")?;
    writeln!(
        code,
        "    /// The kind of an error code and id (`_X` in place of numbers), if known."
    )?;
    writeln!(
        code,
        "    pub fn from_code_and_id(code: i32, id: &str) -> Option<Self> {{"
    )?;
    writeln!(code, "        match (code, id) {{")?;
    for (i, row) in rows.iter().enumerate() {
        writeln!(
            code,
            "            ({}, {}) => Some(RpcErrorKind::{}),",
            row.code,
            rust_str(&row.id),
            variant(i, row)
        )?;
    }
    writeln!(code, "            _ => None,\n        }}\n    }}")?;
    for (name, ty, f) in [
        ("code", "i32", 0usize),
        ("id", "&'static str", 1),
        ("name", "&'static str", 2),
        ("description_template", "&'static str", 3),
    ] {
        let doc = match f {
            0 => "The error code (303, 400, ...).",
            1 => "The error id with `_X` in place of the number.",
            2 => "The pyrofork class name (the variant name).",
            _ => "The description, with `{value}` where the number goes.",
        };
        writeln!(code, "    #[doc = {}]", rust_str(doc))?;
        writeln!(
            code,
            "    pub fn {name}(self) -> {ty} {{\n        match self {{"
        )?;
        for (i, row) in rows.iter().enumerate() {
            let value = match f {
                0 => row.code.to_string(),
                1 => rust_str(&row.id),
                2 => rust_str(&variant(i, row)),
                _ => rust_str(&row.description),
            };
            writeln!(
                code,
                "            RpcErrorKind::{} => {value},",
                variant(i, row)
            )?;
        }
        writeln!(code, "        }}\n    }}")?;
    }
    writeln!(code, "}}")?;

    let out = std::env::var("OUT_DIR")?;
    std::fs::write(Path::new(&out).join("kinds.rs"), code)?;
    Ok(())
}
