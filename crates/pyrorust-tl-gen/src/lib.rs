//! Rust code generator for TL schemas parsed by pyrorust-tl-parser.
//!
//! [`generate`] turns the definitions of a schema into one Rust source
//! file with three modules: `types` (one struct per constructor),
//! `enums` (one enum per boxed type, a variant per constructor) and
//! `functions` (one struct per function, implementing `RemoteCall`).
//! The code refers to the runtime of the `pyrorust-tl` crate through
//! `crate::` paths, so it is meant to be `include!`d there.
//!
//! Every boxed type also implements `crate::Peers`: the users and chats a
//! value carries in its `users` / `chats` fields, and in an `updates` field
//! of type `Updates` (what pyrofork's `invoke` caches after each request).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::collections::{BTreeMap, HashSet};

use pyrorust_tl_parser::{Category, Definition, ParamType, Type};

/// Why a schema cannot be turned into Rust code.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum GenError {
    /// A construct the generator does not support (e.g. a bare type reference).
    #[error("{definition}: unsupported {what}")]
    Unsupported {
        /// The definition using it.
        definition: String,
        /// What is unsupported.
        what: String,
    },
    /// Two definitions map to the same Rust item.
    #[error("{first} and {second} both become {rust}")]
    DuplicateName {
        /// First definition.
        first: String,
        /// Second definition.
        second: String,
        /// The Rust path they share.
        rust: String,
    },
}

const KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "else", "enum", "extern", "false", "fn", "for", "if",
    "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "static",
    "struct", "trait", "true", "type", "unsafe", "use", "where", "while", "async", "await", "dyn",
    "abstract", "become", "box", "do", "final", "macro", "override", "priv", "typeof", "unsized",
    "virtual", "yield", "try", "gen",
];

/// Field name in Rust: keywords become raw identifiers; `self` becomes `is_self`
/// (as in pyrofork), since it cannot be a raw identifier.
fn field_name(name: &str) -> String {
    match name {
        "self" => "is_self".to_string(),
        "super" | "crate" | "Self" => format!("{name}_"),
        n if KEYWORDS.contains(&n) => format!("r#{n}"),
        n => n.to_string(),
    }
}

/// `p_q_inner_data` -> `PQInnerData`, `sendMessage` -> `SendMessage`.
fn camel(name: &str) -> String {
    name.split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

fn doc(text: &str) -> String {
    let escaped = text.replace('\\', "\\\\").replace('"', "\\\"");
    format!("#[doc = \"{escaped}\"]\n")
}

fn path(module: &str, namespace: &[String], name: &str) -> String {
    let mut p = format!("crate::{module}::");
    for ns in namespace {
        p.push_str(ns);
        p.push_str("::");
    }
    p.push_str(name);
    p
}

fn struct_path(def: &Definition) -> String {
    let module = match def.category {
        Category::Types => "types",
        Category::Functions => "functions",
    };
    path(module, &def.namespace, &camel(&def.name))
}

fn enum_path(ty: &Type) -> String {
    path("enums", &ty.namespace, &camel(&ty.name))
}

/// How a constructor field carries peers.
enum PeerField {
    /// `Vector<User>`.
    Users,
    /// `Vector<Chat>`.
    Chats,
    /// `Updates` (its own users and chats).
    Updates,
}

/// The fields of a constructor that carry peers, with whether they are optional.
fn peer_fields(def: &Definition) -> Vec<(String, PeerField, bool)> {
    let mut out = Vec::new();
    for p in &def.params {
        let ParamType::Normal { ty, flag } = &p.ty else {
            continue;
        };
        let vector_of = |name: &str| {
            ty.namespace.is_empty()
                && ty.name == "Vector"
                && ty
                    .generic_arg
                    .as_deref()
                    .is_some_and(|a| a.namespace.is_empty() && a.name == name && !a.bare)
        };
        let kind = match p.name.as_str() {
            "users" if vector_of("User") => PeerField::Users,
            "chats" if vector_of("Chat") => PeerField::Chats,
            "updates" if ty.namespace.is_empty() && ty.name == "Updates" && !ty.bare => {
                PeerField::Updates
            }
            _ => continue,
        };
        out.push((field_name(&p.name), kind, flag.is_some()));
    }
    out
}

struct Gen {
    out: String,
}

impl Gen {
    fn unsupported(def: &Definition, what: &str) -> GenError {
        GenError::Unsupported {
            definition: def.full_name(),
            what: what.to_string(),
        }
    }

    /// Rust type of a TL type (inside a definition with the given generics).
    fn rust_type(def: &Definition, ty: &Type) -> Result<String, GenError> {
        if ty.generic_ref {
            return Ok(ty.name.clone());
        }
        let simple = match (ty.namespace.is_empty(), ty.name.as_str()) {
            (true, "int") => Some("i32"),
            (true, "long") => Some("i64"),
            (true, "int128") => Some("[u8; 16]"),
            (true, "int256") => Some("[u8; 32]"),
            (true, "double") => Some("f64"),
            (true, "string") => Some("::std::string::String"),
            (true, "bytes") => Some("::std::vec::Vec<u8>"),
            (true, "Bool") | (true, "true") => Some("bool"),
            (true, "FutureSalts") => Some("crate::core::FutureSalts"),
            _ => None,
        };
        if let Some(simple) = simple {
            return Ok(simple.to_string());
        }
        if ty.namespace.is_empty() && (ty.name == "Vector" || ty.name == "vector") {
            let inner = ty
                .generic_arg
                .as_deref()
                .ok_or_else(|| Self::unsupported(def, "Vector without argument"))?;
            return Ok(format!("::std::vec::Vec<{}>", Self::rust_type(def, inner)?));
        }
        if ty.bare || ty.name == "Object" {
            return Err(Self::unsupported(def, &format!("type {}", ty.full_name())));
        }
        Ok(enum_path(ty))
    }

    fn generics(def: &Definition, bound: Option<&str>) -> String {
        if def.generic_params.is_empty() {
            return String::new();
        }
        let params: Vec<String> = def
            .generic_params
            .iter()
            .map(|g| match bound {
                Some(b) => format!("{g}: {b}"),
                None => g.clone(),
            })
            .collect();
        format!("<{}>", params.join(", "))
    }

    fn write_struct(&mut self, def: &Definition) -> Result<(), GenError> {
        let name = camel(&def.name);
        let line = format!(
            "{}#{:08x} {}",
            def.full_name(),
            def.id,
            def.canonical()
                .split_once(' ')
                .map(|(_, r)| r)
                .unwrap_or("")
        );
        let mut s = String::new();
        s.push_str(&doc(&format!("TL `{}`.", line.trim())));
        if def.category == Category::Types {
            s.push_str(&doc(""));
            s.push_str(&doc(&format!("Constructor of [`{}`].", enum_path(&def.ty))));
        }
        s.push_str("#[derive(Clone, Debug, PartialEq)]\n");
        let g = Self::generics(def, None);
        s.push_str(&format!("pub struct {name}{g} {{\n"));
        for p in &def.params {
            if let ParamType::Normal { ty, flag } = &p.ty {
                let rust = Self::rust_type(def, ty)?;
                let rust = match flag {
                    Some(_) if ty.name == "true" && ty.namespace.is_empty() => "bool".to_string(),
                    Some(_) => format!("::std::option::Option<{rust}>"),
                    None => rust,
                };
                s.push_str(&doc(&format!("`{}`", p)));
                s.push_str(&format!("    pub {}: {rust},\n", field_name(&p.name)));
            }
        }
        s.push_str("}\n");

        // Identifiable
        s.push_str(&format!(
            "impl{g} crate::Identifiable for {name}{g} {{\n    const CONSTRUCTOR_ID: u32 = 0x{:08x};\n}}\n",
            def.id
        ));

        // serialize_bare + Serializable
        let gs = Self::generics(def, Some("crate::Serializable"));
        s.push_str(&format!("impl{gs} {name}{g} {{\n"));
        s.push_str("    /// Writes the fields, without the constructor id.\n");
        s.push_str("    #[allow(unused_variables)]\n");
        s.push_str("    pub fn serialize_bare(&self, buf: &mut ::std::vec::Vec<u8>) {\n");
        for p in &def.params {
            match &p.ty {
                ParamType::Flags => {
                    s.push_str("        let mut __flags: u32 = 0;\n");
                    for q in &def.params {
                        if let ParamType::Normal {
                            ty,
                            flag: Some(flag),
                        } = &q.ty
                        {
                            if flag.name != p.name {
                                continue;
                            }
                            let field = field_name(&q.name);
                            let is_true = ty.name == "true" && ty.namespace.is_empty();
                            let cond = if is_true {
                                format!("self.{field}")
                            } else {
                                format!("self.{field}.is_some()")
                            };
                            s.push_str(&format!(
                                "        if {cond} {{ __flags |= 1 << {}; }}\n",
                                flag.index
                            ));
                        }
                    }
                    s.push_str("        crate::Serializable::serialize(&__flags, buf);\n");
                }
                ParamType::Normal { ty, flag } => {
                    let field = field_name(&p.name);
                    match flag {
                        Some(_) if ty.name == "true" && ty.namespace.is_empty() => {}
                        Some(_) => s.push_str(&format!(
                            "        if let ::std::option::Option::Some(v) = &self.{field} {{ crate::Serializable::serialize(v, buf); }}\n"
                        )),
                        None => s.push_str(&format!("        crate::Serializable::serialize(&self.{field}, buf);\n")),
                    }
                }
            }
        }
        s.push_str("    }\n}\n");
        s.push_str(&format!("impl{gs} crate::Serializable for {name}{g} {{\n"));
        s.push_str("    fn serialize(&self, buf: &mut ::std::vec::Vec<u8>) {\n");
        s.push_str(&format!(
            "        crate::Serializable::serialize(&0x{:08x}_u32, buf);\n",
            def.id
        ));
        s.push_str("        self.serialize_bare(buf);\n    }\n}\n");

        // deserialize_bare + Deserializable
        let gd = Self::generics(def, Some("crate::Deserializable"));
        s.push_str(&format!("impl{gd} {name}{g} {{\n"));
        s.push_str("    /// Reads the fields; the constructor id was already read.\n");
        s.push_str("    #[allow(unused_variables)]\n");
        s.push_str("    pub fn deserialize_bare(reader: &mut crate::Reader<'_>) -> ::std::result::Result<Self, crate::DeserializeError> {\n");
        let mut fields = Vec::new();
        for p in &def.params {
            match &p.ty {
                ParamType::Flags => {
                    s.push_str(&format!(
                        "        let __{}: u32 = crate::Deserializable::deserialize(reader)?;\n",
                        p.name
                    ));
                }
                ParamType::Normal { ty, flag } => {
                    let field = field_name(&p.name);
                    let local = format!("__f_{}", p.name);
                    let rust = Self::rust_type(def, ty)?;
                    match flag {
                        Some(flag) if ty.name == "true" && ty.namespace.is_empty() => s.push_str(&format!(
                            "        let {local} = __{} & (1 << {}) != 0;\n",
                            flag.name, flag.index
                        )),
                        Some(flag) => s.push_str(&format!(
                            "        let {local} = if __{} & (1 << {}) != 0 {{ ::std::option::Option::Some(<{rust} as crate::Deserializable>::deserialize(reader)?) }} else {{ ::std::option::Option::None }};\n",
                            flag.name, flag.index
                        )),
                        None => s.push_str(&format!(
                            "        let {local} = <{rust} as crate::Deserializable>::deserialize(reader)?;\n"
                        )),
                    }
                    fields.push(format!("{field}: {local}"));
                }
            }
        }
        s.push_str(&format!(
            "        ::std::result::Result::Ok(Self {{ {} }})\n    }}\n}}\n",
            fields.join(", ")
        ));
        s.push_str(&format!(
            "impl{gd} crate::Deserializable for {name}{g} {{\n"
        ));
        s.push_str("    fn deserialize(reader: &mut crate::Reader<'_>) -> ::std::result::Result<Self, crate::DeserializeError> {\n");
        s.push_str("        let id: u32 = crate::Deserializable::deserialize(reader)?;\n");
        s.push_str(&format!(
            "        if id != 0x{:08x} {{ return ::std::result::Result::Err(crate::DeserializeError::UnexpectedConstructor {{ id }}); }}\n",
            def.id
        ));
        s.push_str("        Self::deserialize_bare(reader)\n    }\n}\n");

        let peers = peer_fields(def);
        if def.category == Category::Types && !peers.is_empty() {
            s.push_str(&format!("impl crate::Peers for {name} {{\n"));
            s.push_str("    #[allow(unused_variables)]\n");
            s.push_str("    fn collect_peers<'a>(&'a self, users: &mut ::std::vec::Vec<&'a crate::enums::User>, chats: &mut ::std::vec::Vec<&'a crate::enums::Chat>) {\n");
            for (field, kind, optional) in &peers {
                let value = if *optional {
                    s.push_str(&format!(
                        "        if let ::std::option::Option::Some(v) = &self.{field} {{\n    "
                    ));
                    "v".to_string()
                } else {
                    format!("self.{field}")
                };
                match kind {
                    PeerField::Users => {
                        s.push_str(&format!("        users.extend({value}.iter());\n"))
                    }
                    PeerField::Chats => {
                        s.push_str(&format!("        chats.extend({value}.iter());\n"))
                    }
                    PeerField::Updates => s.push_str(&format!(
                        "        crate::Peers::collect_peers(&{value}, users, chats);\n"
                    )),
                }
                if *optional {
                    s.push_str("        }\n");
                }
            }
            s.push_str("    }\n}\n");
        }

        if def.category == Category::Functions {
            let ret = if def.ty.generic_ref {
                format!("{}::Return", def.ty.name)
            } else {
                Self::rust_type(def, &def.ty)?
            };
            let gr = Self::generics(def, Some("crate::RemoteCall"));
            s.push_str(&format!(
                "impl{gr} crate::RemoteCall for {name}{g} {{\n    type Return = {ret};\n}}\n"
            ));
        }
        self.out.push_str(&s);
        Ok(())
    }

    fn write_enum(&mut self, ty: &Type, ctors: &[&Definition]) {
        let name = camel(&ty.name);
        let mut s = String::new();
        s.push_str(&doc(&format!(
            "Boxed TL type `{}` ({} constructor{}).",
            ty.full_name(),
            ctors.len(),
            if ctors.len() == 1 { "" } else { "s" }
        )));
        s.push_str("#[derive(Clone, Debug, PartialEq)]\n");
        s.push_str(&format!("pub enum {name} {{\n"));
        for c in ctors {
            let variant = camel(&c.name);
            s.push_str(&doc(&format!("[`{}`]", struct_path(c))));
            if c.params.is_empty() {
                s.push_str(&format!("    {variant},\n"));
            } else {
                s.push_str(&format!(
                    "    {variant}(::std::boxed::Box<{}>),\n",
                    struct_path(c)
                ));
            }
        }
        s.push_str("}\n");
        s.push_str(&format!("impl crate::Serializable for {name} {{\n"));
        s.push_str(
            "    fn serialize(&self, buf: &mut ::std::vec::Vec<u8>) {\n        match self {\n",
        );
        for c in ctors {
            let variant = camel(&c.name);
            if c.params.is_empty() {
                s.push_str(&format!("            Self::{variant} => crate::Serializable::serialize(&0x{:08x}_u32, buf),\n", c.id));
            } else {
                s.push_str(&format!("            Self::{variant}(x) => crate::Serializable::serialize(x.as_ref(), buf),\n"));
            }
        }
        s.push_str("        }\n    }\n}\n");
        s.push_str(&format!("impl crate::Deserializable for {name} {{\n"));
        s.push_str("    fn deserialize(reader: &mut crate::Reader<'_>) -> ::std::result::Result<Self, crate::DeserializeError> {\n");
        s.push_str("        reader.nested(|reader| {\n");
        s.push_str("            let id: u32 = crate::Deserializable::deserialize(reader)?;\n            match id {\n");
        for c in ctors {
            let variant = camel(&c.name);
            if c.params.is_empty() {
                s.push_str(&format!(
                    "                0x{:08x} => ::std::result::Result::Ok(Self::{variant}),\n",
                    c.id
                ));
            } else {
                s.push_str(&format!(
                    "                0x{:08x} => ::std::result::Result::Ok(Self::{variant}(::std::boxed::Box::new({}::deserialize_bare(reader)?))),\n",
                    c.id,
                    struct_path(c)
                ));
            }
        }
        s.push_str("                _ => ::std::result::Result::Err(crate::DeserializeError::UnexpectedConstructor { id }),\n");
        s.push_str("            }\n        })\n    }\n}\n");
        let with_peers: Vec<&&Definition> = ctors
            .iter()
            .filter(|c| !peer_fields(c).is_empty())
            .collect();
        if with_peers.is_empty() {
            s.push_str(&format!("impl crate::Peers for {name} {{}}\n"));
        } else {
            s.push_str(&format!("impl crate::Peers for {name} {{\n"));
            s.push_str("    #[allow(unreachable_patterns)]\n");
            s.push_str("    fn collect_peers<'a>(&'a self, users: &mut ::std::vec::Vec<&'a crate::enums::User>, chats: &mut ::std::vec::Vec<&'a crate::enums::Chat>) {\n        match self {\n");
            for c in with_peers {
                s.push_str(&format!(
                    "            Self::{}(x) => crate::Peers::collect_peers(x.as_ref(), users, chats),\n",
                    camel(&c.name)
                ));
            }
            s.push_str("            _ => {}\n        }\n    }\n}\n");
        }
        for c in ctors {
            let variant = camel(&c.name);
            let sp = struct_path(c);
            if c.params.is_empty() {
                s.push_str(&format!("impl ::std::convert::From<{sp}> for {name} {{\n    fn from(_: {sp}) -> Self {{ Self::{variant} }}\n}}\n"));
                s.push_str(&format!(
                    "impl ::std::convert::TryFrom<{name}> for {sp} {{\n    type Error = {name};\n    #[allow(unreachable_patterns)]\n    fn try_from(value: {name}) -> ::std::result::Result<Self, {name}> {{\n        match value {{ {name}::{variant} => ::std::result::Result::Ok({sp} {{}}), other => ::std::result::Result::Err(other) }}\n    }}\n}}\n"
                ));
            } else {
                s.push_str(&format!("impl ::std::convert::From<{sp}> for {name} {{\n    fn from(x: {sp}) -> Self {{ Self::{variant}(::std::boxed::Box::new(x)) }}\n}}\n"));
                s.push_str(&format!(
                    "impl ::std::convert::TryFrom<{name}> for {sp} {{\n    type Error = {name};\n    #[allow(unreachable_patterns)]\n    fn try_from(value: {name}) -> ::std::result::Result<Self, {name}> {{\n        match value {{ {name}::{variant}(x) => ::std::result::Result::Ok(*x), other => ::std::result::Result::Err(other) }}\n    }}\n}}\n"
                ));
            }
        }
        self.out.push_str(&s);
    }
}

/// Definitions pyrofork handles by hand (`pyrogram/raw/core`) are skipped:
/// those using the untyped `Object` (rpc_result).
fn is_generated(def: &Definition) -> bool {
    !def.params.iter().any(|p| matches!(&p.ty, ParamType::Normal { ty, .. } if ty.name == "Object" && ty.namespace.is_empty()))
}

/// Groups items by namespace and writes nested modules.
fn write_modules(
    out: &mut String,
    module: &str,
    module_doc: &str,
    items: &BTreeMap<Vec<String>, Vec<String>>,
) {
    out.push_str(&doc(module_doc));
    out.push_str(&format!("pub mod {module} {{\n"));
    if let Some(root) = items.get(&Vec::new()) {
        for item in root {
            out.push_str(item);
        }
    }
    for (ns, code) in items {
        if ns.is_empty() {
            continue;
        }
        out.push_str(&doc(&format!("Namespace `{}`.", ns.join("."))));
        out.push_str(&format!("pub mod {} {{\n", ns.join("::")));
        for item in code {
            out.push_str(item);
        }
        out.push_str("}\n");
    }
    out.push_str("}\n");
}

/// Constructors grouped by their boxed type: (namespace, Rust name) -> (type, constructors).
type TypeIndex<'a> = BTreeMap<(Vec<String>, String), (Type, Vec<&'a Definition>)>;

/// Generates the Rust source for `definitions`.
pub fn generate(definitions: &[Definition], layer: u32) -> Result<String, GenError> {
    let defs: Vec<&Definition> = definitions.iter().filter(|d| is_generated(d)).collect();

    // Rust names must be unique.
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for d in &defs {
        if let Some(first) = seen.insert(struct_path(d), d.full_name()) {
            return Err(GenError::DuplicateName {
                first,
                second: d.full_name(),
                rust: struct_path(d),
            });
        }
    }

    let mut types: BTreeMap<Vec<String>, Vec<String>> = BTreeMap::new();
    let mut functions: BTreeMap<Vec<String>, Vec<String>> = BTreeMap::new();
    let mut by_type: TypeIndex<'_> = BTreeMap::new();

    for d in &defs {
        let mut g = Gen { out: String::new() };
        g.write_struct(d)?;
        match d.category {
            Category::Types => {
                types.entry(d.namespace.clone()).or_default().push(g.out);
                by_type
                    .entry((d.ty.namespace.clone(), camel(&d.ty.name)))
                    .or_insert_with(|| (d.ty.clone(), Vec::new()))
                    .1
                    .push(d);
            }
            Category::Functions => functions
                .entry(d.namespace.clone())
                .or_default()
                .push(g.out),
        }
    }

    let mut enums: BTreeMap<Vec<String>, Vec<String>> = BTreeMap::new();
    for ((ns, _), (ty, ctors)) in &by_type {
        let mut g = Gen { out: String::new() };
        g.write_enum(ty, ctors);
        enums.entry(ns.clone()).or_default().push(g.out);
    }

    let mut out = String::new();
    out.push_str("// Generated by pyrorust-tl-gen from the TL schema. Do not edit.\n");
    out.push_str(&doc("TL layer of the generated schema."));
    out.push_str(&format!("pub const LAYER: i32 = {layer};\n"));
    write_modules(
        &mut out,
        "types",
        "Constructors: one struct per TL constructor.",
        &types,
    );
    write_modules(
        &mut out,
        "enums",
        "Boxed types: one enum per TL type, a variant per constructor.",
        &enums,
    );
    write_modules(
        &mut out,
        "functions",
        "Functions (RPC methods): one struct per TL function.",
        &functions,
    );

    // Name lookup and the roundtrip helper used by tests and fuzzing.
    out.push_str(&doc(
        "TL name of a constructor or function id, for logs and errors.",
    ));
    out.push_str(
        "pub fn name_for_id(id: u32) -> ::std::option::Option<&'static str> {\n    match id {\n",
    );
    let mut ids = HashSet::new();
    for d in &defs {
        if ids.insert(d.id) {
            out.push_str(&format!(
                "        0x{:08x} => ::std::option::Option::Some(\"{}\"),\n",
                d.id,
                d.full_name()
            ));
        }
    }
    out.push_str("        _ => ::std::option::Option::None,\n    }\n}\n");

    out.push_str("#[doc(hidden)]\n");
    out.push_str(&doc("Reads any non-generic constructor or function by its id and writes it again; returns the bytes written and the bytes read. Used by tests and fuzz targets."));
    out.push_str("pub fn roundtrip_any(data: &[u8]) -> ::std::result::Result<(::std::vec::Vec<u8>, usize), crate::DeserializeError> {\n");
    out.push_str("    let mut reader = crate::Reader::new(data);\n");
    out.push_str(
        "    let id: u32 = crate::Deserializable::deserialize(&mut crate::Reader::new(data))?;\n",
    );
    out.push_str("    let bytes = match id {\n");
    for d in &defs {
        if !d.generic_params.is_empty() {
            continue;
        }
        out.push_str(&format!(
            "        0x{:08x} => crate::Serializable::to_bytes(&<{} as crate::Deserializable>::deserialize(&mut reader)?),\n",
            d.id,
            struct_path(d)
        ));
    }
    out.push_str("        _ => return ::std::result::Result::Err(crate::DeserializeError::UnexpectedConstructor { id }),\n");
    out.push_str("    };\n    ::std::result::Result::Ok((bytes, reader.position()))\n}\n");
    Ok(out)
}
