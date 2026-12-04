//! The parsed representation of TL combinators.

use std::fmt;

use crate::parser::infer_id;

/// Whether a definition is a constructor (type) or a function (method).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    /// Defined under `---types---` (the default).
    Types,
    /// Defined under `---functions---`.
    Functions,
}

/// A TL type reference, e.g. `messages.Messages`, `Vector<long>`, `!X`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Type {
    /// Namespace parts (`["messages"]` for `messages.Messages`).
    pub namespace: Vec<String>,
    /// Type name without namespace (`Messages`, `long`, `Vector`).
    pub name: String,
    /// Bare type (lowercase first letter, or `%` prefix).
    pub bare: bool,
    /// Reference to a generic parameter (`!X` or `X` declared by `{X:Type}`).
    pub generic_ref: bool,
    /// Generic argument (`long` in `Vector<long>`).
    pub generic_arg: Option<Box<Type>>,
}

impl Type {
    /// A non-generic type named `name` (may contain dots for namespaces).
    pub fn named(name: &str) -> Self {
        let mut parts: Vec<String> = name.split('.').map(str::to_string).collect();
        let name = parts.pop().unwrap_or_default();
        let bare = name.starts_with(|c: char| c.is_ascii_lowercase());
        Type {
            namespace: parts,
            name,
            bare,
            ..Type::default()
        }
    }

    /// Name including the namespace (`messages.Messages`), without generic argument.
    pub fn full_name(&self) -> String {
        let mut s = self.namespace.join(".");
        if !s.is_empty() {
            s.push('.');
        }
        s.push_str(&self.name);
        s
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.generic_ref && !self.name.is_empty() {
            // Parameters print as !X; the result type prints as X (handled by Definition).
            write!(f, "!")?;
        }
        write!(f, "{}", self.full_name())?;
        if let Some(arg) = &self.generic_arg {
            write!(f, "<{arg}>")?;
        }
        Ok(())
    }
}

/// A `flags.N?` / `flags2.N?` condition on a parameter.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Flag {
    /// Name of the flags parameter (`flags`, `flags2`).
    pub name: String,
    /// Bit index.
    pub index: u32,
}

/// The type of a parameter.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ParamType {
    /// A `flags:#` bit field, computed from the flagged parameters.
    Flags,
    /// A value, optionally conditional on a flag bit.
    Normal {
        /// The value's type.
        ty: Type,
        /// Present only when this flag bit is set.
        flag: Option<Flag>,
    },
}

/// One `name:type` parameter.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Parameter {
    /// Parameter name as written in the schema.
    pub name: String,
    /// Its type.
    pub ty: ParamType,
}

impl fmt::Display for Parameter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.ty {
            ParamType::Flags => write!(f, "{}:#", self.name),
            ParamType::Normal { ty, flag: None } => write!(f, "{}:{ty}", self.name),
            ParamType::Normal {
                ty,
                flag: Some(flag),
            } => {
                write!(f, "{}:{}.{}?{ty}", self.name, flag.name, flag.index)
            }
        }
    }
}

/// A constructor or function definition.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Definition {
    /// Namespace parts of the combinator name.
    pub namespace: Vec<String>,
    /// Combinator name without namespace (`sendMessage`).
    pub name: String,
    /// Constructor id (the `#xxxxxxxx` part, or its crc32 when omitted).
    pub id: u32,
    /// Generic parameters declared with `{X:Type}`.
    pub generic_params: Vec<String>,
    /// Parameters in schema order.
    pub params: Vec<Parameter>,
    /// Result type.
    pub ty: Type,
    /// Constructor or function.
    pub category: Category,
}

impl Definition {
    /// Name including the namespace (`messages.sendMessage`).
    pub fn full_name(&self) -> String {
        let mut s = self.namespace.join(".");
        if !s.is_empty() {
            s.push('.');
        }
        s.push_str(&self.name);
        s
    }

    /// The crc32 Telegram derives the id from (see [`infer_id`]).
    pub fn inferred_id(&self) -> u32 {
        infer_id(&self.canonical())
    }

    /// The definition without its id and trailing `;`, single-spaced.
    pub fn canonical(&self) -> String {
        let mut s = self.full_name();
        for g in &self.generic_params {
            s.push_str(&format!(" {{{g}:Type}}"));
        }
        for p in &self.params {
            s.push_str(&format!(" {p}"));
        }
        let mut ty = self.ty.to_string();
        if self.ty.generic_ref {
            ty = ty.trim_start_matches('!').to_string();
        }
        s.push_str(&format!(" = {ty}"));
        s
    }
}
