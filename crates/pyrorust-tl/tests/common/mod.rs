//! Shared test helpers: the golden vectors recorded from pyrofork.

#![allow(dead_code, clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::io::Read;

/// One recorded combinator: `(section.name, mode, bytes written by pyrofork)`.
pub struct Golden {
    pub name: String,
    pub mode: String,
    pub bytes: Vec<u8>,
}

pub fn golden_vectors() -> Vec<Golden> {
    let gz = include_bytes!("../vectors/pyrofork_combinators.txt.gz");
    let mut text = String::new();
    flate2::read::GzDecoder::new(&gz[..])
        .read_to_string(&mut text)
        .expect("valid gzip");
    text.lines()
        .map(|line| {
            let mut parts = line.splitn(3, ' ');
            let name = parts.next().expect("name").to_string();
            let mode = parts.next().expect("mode").to_string();
            let bytes = hex::decode(parts.next().expect("hex")).expect("valid hex");
            Golden { name, mode, bytes }
        })
        .collect()
}

/// The bytes pyrofork wrote for `name` (e.g. "types.message") in `mode`.
pub fn golden(name: &str, mode: &str) -> Vec<u8> {
    golden_vectors()
        .into_iter()
        .find(|g| g.name == name && g.mode == mode)
        .unwrap_or_else(|| panic!("no golden vector {name} {mode}"))
        .bytes
}
