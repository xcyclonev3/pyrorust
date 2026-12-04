//! MIME types of file names and extensions of MIME types (pyrofork
//! `Client.guess_mime_type` / `Client.guess_extension`, which use Python's
//! `mimetypes` with pyrofork's table).

#[path = "mime_table.rs"]
mod table;

/// `posixpath.splitext`: the extension is from the last dot of the last
/// component, leading dots of the component excluded.
fn split_ext(path: &str) -> (&str, &str) {
    let name_start = path.rfind('/').map_or(0, |i| i + 1);
    match path.rfind('.') {
        Some(dot) if dot >= name_start && path[name_start..dot].bytes().any(|b| b != b'.') => {
            (&path[..dot], &path[dot..])
        }
        _ => (path, ""),
    }
}

fn lookup(map: &'static [(&'static str, &'static str)], key: &str) -> Option<&'static str> {
    map.binary_search_by(|(k, _)| (*k).cmp(key))
        .ok()
        .map(|i| map[i].1)
}

/// The MIME type of a file name, as pyrofork guesses it: `.tgz` and the
/// like stand for `.tar.gz`, a compression suffix (`.gz`, `.bz2` ...) is
/// skipped, the extension is case insensitive. URLs are not parsed (pyrofork
/// only guesses for file names).
pub fn guess_mime_type(file_name: &str) -> Option<&'static str> {
    let (base, ext) = split_ext(file_name);
    let (mut base, mut ext) = (base.to_string(), ext.to_string());
    // Each suffix stands for a name ending in a compression suffix, so this
    // stops after one round; bounded anyway.
    for _ in 0..=table::SUFFIXES.len() {
        let Some(full) = lookup(table::SUFFIXES, &ext.to_lowercase()) else {
            break;
        };
        let joined = format!("{base}{full}");
        let (b, e) = split_ext(&joined);
        (base, ext) = (b.to_string(), e.to_string());
    }
    if lookup(table::ENCODINGS, &ext).is_some() {
        ext = split_ext(&base).1.to_string();
    }
    lookup(table::TYPES, &ext.to_lowercase())
}

/// The first extension (with the dot) of a MIME type, as pyrofork's
/// `guess_extension`; the type is case insensitive.
pub fn guess_extension(mime_type: &str) -> Option<&'static str> {
    lookup(table::EXTENSIONS, &mime_type.to_lowercase())
}
