//! Line-oriented `.tl` parser.

use crate::error::{ParseError, ParseErrorKind};
use crate::tl::{Category, Definition, Flag, ParamType, Parameter, Type};

/// Telegram's constructor id for a definition written without its `#id`
/// and `;`: crc32 of the text with `bytes` spelled `string`, generic
/// brackets removed and `flags.N?true` parameters dropped.
pub fn infer_id(definition: &str) -> u32 {
    let tokens: Vec<String> = definition
        .split_whitespace()
        .filter(|token| !is_true_flag(token))
        .map(|token| match token.split_once(':') {
            Some((name, "bytes")) => format!("{name}:string"),
            Some((name, ty)) if ty.ends_with("?bytes") => {
                format!("{name}:{}?string", &ty[..ty.len() - "?bytes".len()])
            }
            _ => token.to_string(),
        })
        .collect();
    let repr = tokens
        .join(" ")
        .replace('<', " ")
        .replace(['>', '{', '}'], "");
    crc32fast::hash(repr.as_bytes())
}

/// `name:flagsN.M?true` parameter (not part of the crc32).
fn is_true_flag(token: &str) -> bool {
    match token.split_once(':') {
        Some((_, ty)) => ty.starts_with("flags") && ty.ends_with("?true") && ty.contains('.'),
        None => false,
    }
}

/// The `// LAYER N` line of a schema, if any.
pub fn parse_layer(contents: &str) -> Option<u32> {
    contents.lines().find_map(|line| {
        line.trim()
            .strip_prefix("//")
            .map(str::trim)
            .and_then(|rest| rest.strip_prefix("LAYER"))
            .and_then(|n| n.trim().parse().ok())
    })
}

/// Parses every definition of a `.tl` file, in order.
///
/// Comments (`//`), blank lines and section markers (`---types---`,
/// `---functions---`) are skipped; a definition may span several lines and
/// ends at `;`.
pub fn parse_tl_file(contents: &str) -> impl Iterator<Item = Result<Definition, ParseError>> + '_ {
    let mut category = Category::Types;
    let mut pending = String::new();
    let mut pending_line = 0;
    let mut lines = contents.lines().enumerate();

    std::iter::from_fn(move || {
        for (index, raw_line) in lines.by_ref() {
            let line = match raw_line.find("//") {
                Some(pos) => &raw_line[..pos],
                None => raw_line,
            }
            .trim();
            if line.is_empty() {
                continue;
            }
            if pending.is_empty() {
                match line {
                    "---types---" => {
                        category = Category::Types;
                        continue;
                    }
                    "---functions---" => {
                        category = Category::Functions;
                        continue;
                    }
                    _ => pending_line = index + 1,
                }
            }
            if !pending.is_empty() {
                pending.push(' ');
            }
            pending.push_str(line);
            if let Some(statement) = pending.strip_suffix(';') {
                let statement = statement.to_string();
                pending.clear();
                return Some(parse_definition(&statement, category, pending_line));
            }
        }
        if pending.is_empty() {
            None
        } else {
            let text = std::mem::take(&mut pending);
            Some(parse_definition(&text, category, pending_line))
        }
    })
}

fn parse_definition(text: &str, category: Category, line: usize) -> Result<Definition, ParseError> {
    let fail = |kind| ParseError {
        line,
        kind,
        text: text.to_string(),
    };

    let (left, right) = text
        .split_once('=')
        .ok_or_else(|| fail(ParseErrorKind::MissingEquals))?;
    let right = right.trim();
    if right.is_empty() {
        return Err(fail(ParseErrorKind::MissingType));
    }

    let mut tokens = left.split_whitespace();
    let head = tokens
        .next()
        .ok_or_else(|| fail(ParseErrorKind::MissingName))?;
    let (full_name, id) = match head.split_once('#') {
        Some((name, id)) => {
            if id.is_empty() || id.len() > 8 {
                return Err(fail(ParseErrorKind::InvalidId));
            }
            let id = u32::from_str_radix(id, 16).map_err(|_| fail(ParseErrorKind::InvalidId))?;
            (name, Some(id))
        }
        None => (head, None),
    };
    if full_name.is_empty() {
        return Err(fail(ParseErrorKind::MissingName));
    }
    let mut namespace: Vec<String> = full_name.split('.').map(str::to_string).collect();
    let name = namespace.pop().unwrap_or_default();
    if name.is_empty() || namespace.iter().any(String::is_empty) {
        return Err(fail(ParseErrorKind::MissingName));
    }

    let mut generic_params = Vec::new();
    let mut params = Vec::new();
    for token in tokens {
        if let Some(inner) = token.strip_prefix('{').and_then(|t| t.strip_suffix('}')) {
            match inner.split_once(':') {
                Some((g, "Type")) if !g.is_empty() => generic_params.push(g.to_string()),
                _ => return Err(fail(ParseErrorKind::InvalidParameter)),
            }
            continue;
        }
        let (pname, pty) = token
            .split_once(':')
            .filter(|(n, t)| !n.is_empty() && !t.is_empty())
            .ok_or_else(|| fail(ParseErrorKind::InvalidParameter))?;
        let ty = if pty == "#" {
            ParamType::Flags
        } else if let Some((cond, ty)) = pty.split_once('?') {
            let (flag_name, index) = cond
                .split_once('.')
                .ok_or_else(|| fail(ParseErrorKind::InvalidFlag))?;
            let index = index
                .parse()
                .map_err(|_| fail(ParseErrorKind::InvalidFlag))?;
            if !flag_name.starts_with("flags") {
                return Err(fail(ParseErrorKind::InvalidFlag));
            }
            ParamType::Normal {
                ty: parse_type(ty, &generic_params)
                    .ok_or_else(|| fail(ParseErrorKind::InvalidType))?,
                flag: Some(Flag {
                    name: flag_name.to_string(),
                    index,
                }),
            }
        } else {
            ParamType::Normal {
                ty: parse_type(pty, &generic_params)
                    .ok_or_else(|| fail(ParseErrorKind::InvalidType))?,
                flag: None,
            }
        };
        params.push(Parameter {
            name: pname.to_string(),
            ty,
        });
    }

    let ty = parse_type(right, &generic_params).ok_or_else(|| fail(ParseErrorKind::InvalidType))?;
    let mut definition = Definition {
        namespace,
        name,
        id: 0,
        generic_params,
        params,
        ty,
        category,
    };
    definition.id = id.unwrap_or_else(|| definition.inferred_id());
    Ok(definition)
}

fn parse_type(text: &str, generics: &[String]) -> Option<Type> {
    let (text, generic_ref) = match text.strip_prefix('!') {
        Some(rest) => (rest, true),
        None => (text, false),
    };
    let (text, percent) = match text.strip_prefix('%') {
        Some(rest) => (rest, true),
        None => (text, false),
    };
    let (base, generic_arg) = match text.split_once('<') {
        Some((base, rest)) => {
            let inner = rest.strip_suffix('>')?;
            (base, Some(Box::new(parse_type(inner, generics)?)))
        }
        None => (text, None),
    };
    if base.is_empty() || base.contains('>') {
        return None;
    }
    let mut ty = Type::named(base);
    if ty.name.is_empty() || ty.namespace.iter().any(String::is_empty) {
        return None;
    }
    ty.bare |= percent;
    ty.generic_ref = generic_ref || (ty.namespace.is_empty() && generics.contains(&ty.name));
    ty.generic_arg = generic_arg;
    Some(ty)
}
