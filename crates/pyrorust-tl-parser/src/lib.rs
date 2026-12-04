//! Parser for Telegram `.tl` schema files (port of pyrofork compiler/api/compiler.py).
//!
//! [`parse_tl_file`] yields one [`Definition`] per combinator (constructor or
//! function). Unlike pyrofork's regular expressions, malformed lines are
//! reported as [`ParseError`]s instead of being skipped, and constructor ids
//! can be checked against the crc32 of their definition ([`infer_id`]).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod error;
mod parser;
mod tl;

pub use error::ParseError;
pub use parser::{infer_id, parse_layer, parse_tl_file};
pub use tl::{Category, Definition, Flag, ParamType, Parameter, Type};
