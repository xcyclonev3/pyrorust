//! Parser tests: unit cases plus the full schema shipped in pyrorust-tl/tl.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::{HashMap, HashSet};
use std::path::Path;

use pyrorust_tl_parser::{
    infer_id, parse_layer, parse_tl_file, Category, Definition, Flag, ParamType, ParseError, Type,
};

fn parse_all(src: &str) -> Vec<Definition> {
    parse_tl_file(src)
        .map(|d| d.expect("valid definition"))
        .collect()
}

fn one(src: &str) -> Definition {
    let mut defs = parse_all(src);
    assert_eq!(defs.len(), 1, "{src}");
    defs.remove(0)
}

#[test]
fn parses_a_plain_constructor() {
    let d = one("inputPeerUser#dde8a54c user_id:long access_hash:long = InputPeer;");
    assert_eq!(d.namespace, Vec::<String>::new());
    assert_eq!(d.name, "inputPeerUser");
    assert_eq!(d.id, 0xdde8a54c);
    assert_eq!(d.category, Category::Types);
    assert_eq!(d.params.len(), 2);
    assert_eq!(d.params[0].name, "user_id");
    assert_eq!(
        d.params[0].ty,
        ParamType::Normal {
            ty: Type::named("long"),
            flag: None
        }
    );
    assert_eq!(d.ty, Type::named("InputPeer"));
    assert!(d.generic_params.is_empty());
}

#[test]
fn parses_namespaces_flags_and_vectors() {
    let d = one("---functions---\nmessages.getMessages#63c66506 flags:# id:Vector<InputMessage> x:flags2.3?true y:flags.0?Vector<long> = messages.Messages;");
    assert_eq!(d.category, Category::Functions);
    assert_eq!(d.namespace, vec!["messages".to_string()]);
    assert_eq!(d.name, "getMessages");
    assert_eq!(d.params[0].ty, ParamType::Flags);
    let vector = Type {
        name: "Vector".into(),
        generic_arg: Some(Box::new(Type::named("InputMessage"))),
        ..Type::default()
    };
    assert_eq!(
        d.params[1].ty,
        ParamType::Normal {
            ty: vector,
            flag: None
        }
    );
    assert_eq!(
        d.params[2].ty,
        ParamType::Normal {
            ty: Type::named("true"),
            flag: Some(Flag {
                name: "flags2".into(),
                index: 3
            })
        }
    );
    match &d.params[3].ty {
        ParamType::Normal {
            ty,
            flag: Some(flag),
        } => {
            assert_eq!(ty.name, "Vector");
            assert_eq!(
                flag,
                &Flag {
                    name: "flags".into(),
                    index: 0
                }
            );
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(d.ty.namespace, vec!["messages".to_string()]);
    assert_eq!(d.ty.name, "Messages");
}

#[test]
fn parses_generic_functions() {
    let d = one("---functions---\ninvokeWithLayer#da9b0d0d {X:Type} layer:int query:!X = X;");
    assert_eq!(d.generic_params, vec!["X".to_string()]);
    assert_eq!(d.params.len(), 2);
    match &d.params[1].ty {
        ParamType::Normal { ty, flag: None } => {
            assert!(ty.generic_ref);
            assert_eq!(ty.name, "X");
        }
        other => panic!("{other:?}"),
    }
    assert!(d.ty.generic_ref, "result X refers to the generic parameter");
}

#[test]
fn skips_comments_blank_lines_and_reads_the_layer() {
    let src = "// comment\n\n// boolFalse#bc799737 = Bool;\n---types---\npong#347773c5 msg_id:long ping_id:long = Pong;\n// LAYER 234\n";
    assert_eq!(parse_all(src).len(), 1);
    assert_eq!(parse_layer(src), Some(234));
    assert_eq!(parse_layer("nothing"), None);
}

#[test]
fn reports_malformed_definitions() {
    let bad = [
        "noEquals#12345678 a:int",
        "badId#xyz a:int = T;",
        "badFlag#12345678 a:flags.x?int = T;",
        "noType#12345678 a:int = ;",
        "#12345678 a:int = T;",
    ];
    for src in bad {
        let results: Vec<Result<Definition, ParseError>> = parse_tl_file(src).collect();
        assert_eq!(results.len(), 1, "{src}");
        assert!(results[0].is_err(), "{src} should fail: {:?}", results[0]);
    }
}

#[test]
fn infers_ids_like_telegram() {
    assert_eq!(infer_id("pong msg_id:long ping_id:long = Pong"), 0x347773c5);
    assert_eq!(
        infer_id("message msg_id:long seqno:int bytes:int body:Object = Message"),
        0x5bb8e511
    );
    assert_eq!(infer_id("ipPort ipv4:int port:int = IpPort"), 0xd433ad73);
}

fn schema_files() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../pyrorust-tl/tl");
    ["auth_key.tl", "sys_msgs.tl", "main_api.tl"]
        .iter()
        .map(|f| {
            (
                f.to_string(),
                std::fs::read_to_string(dir.join(f)).expect("schema file"),
            )
        })
        .collect()
}

fn full_schema() -> Vec<Definition> {
    schema_files()
        .iter()
        .flat_map(|(_, src)| parse_all(src))
        .collect()
}

/// Lines that look like definitions: not comments, contain "#<hex>" and end with ';'.
fn definition_lines() -> usize {
    schema_files()
        .iter()
        .flat_map(|(_, src)| src.lines().map(str::trim).collect::<Vec<_>>())
        .filter(|l| !l.starts_with("//") && l.ends_with(';') && l.contains('#'))
        .count()
}

#[test]
fn parses_every_definition_of_the_schema() {
    let defs = full_schema();
    assert_eq!(defs.len(), definition_lines());
    assert!(defs.len() > 2600, "{}", defs.len());
    let main = &schema_files()[2].1;
    assert_eq!(parse_layer(main), Some(234));
}

#[test]
fn every_id_matches_its_crc32() {
    // The MTProto-only "configSimple" family (sys_msgs.tl, copied from tdesktop) uses ids that were not
    // derived from this text; they match what servers send, so they are kept as known exceptions.
    let known = ["ipPortSecret", "accessPointRule", "help.configSimple"];
    let mismatches: Vec<String> = full_schema()
        .iter()
        .filter(|d| d.id != d.inferred_id() && !known.contains(&d.full_name().as_str()))
        .map(|d| format!("{} {:08x} != {:08x}", d.full_name(), d.id, d.inferred_id()))
        .collect();
    assert!(
        mismatches.is_empty(),
        "{} mismatches:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

#[test]
fn ids_are_unique() {
    let mut seen = HashMap::new();
    for d in full_schema() {
        if let Some(other) = seen.insert(d.id, d.full_name()) {
            panic!("{:08x} used by {} and {}", d.id, other, d.full_name());
        }
    }
}

#[test]
fn every_referenced_type_is_defined() {
    let defs = full_schema();
    let defined: HashSet<String> = defs
        .iter()
        .filter(|d| d.category == Category::Types)
        .map(|d| d.ty.full_name())
        .collect();
    // Primitives, plus FutureSalts which pyrofork parses by hand (commented out in sys_msgs.tl).
    let builtin = [
        "int",
        "long",
        "int128",
        "int256",
        "double",
        "string",
        "bytes",
        "true",
        "Bool",
        "Object",
        "Vector",
        "vector",
        "FutureSalts",
    ];
    let mut missing = HashSet::new();
    let mut check = |ty: &Type| {
        let mut t = Some(ty);
        while let Some(ty) = t {
            if !ty.generic_ref
                && !builtin.contains(&ty.name.as_str())
                && !defined.contains(&ty.full_name())
            {
                missing.insert(ty.full_name());
            }
            t = ty.generic_arg.as_deref();
        }
    };
    for d in &defs {
        for p in &d.params {
            if let ParamType::Normal { ty, .. } = &p.ty {
                check(ty);
            }
        }
        check(&d.ty);
    }
    assert!(missing.is_empty(), "undefined types: {missing:?}");
}
