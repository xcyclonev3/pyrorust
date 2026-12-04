//! Generates the TL types and functions from `tl/*.tl` into `$OUT_DIR/generated.rs`.

use std::error::Error;
use std::path::Path;

const SCHEMAS: [&str; 3] = ["tl/auth_key.tl", "tl/sys_msgs.tl", "tl/main_api.tl"];

fn main() -> Result<(), Box<dyn Error>> {
    let mut definitions = Vec::new();
    let mut layer = None;
    for schema in SCHEMAS {
        println!("cargo:rerun-if-changed={schema}");
        let contents = std::fs::read_to_string(schema)?;
        layer = layer.or(pyrorust_tl_parser::parse_layer(&contents));
        for definition in pyrorust_tl_parser::parse_tl_file(&contents) {
            definitions.push(definition?);
        }
    }
    let layer = layer.ok_or("no \"// LAYER N\" line in the schema")?;
    let code = pyrorust_tl_gen::generate(&definitions, layer)?;
    let out = std::env::var("OUT_DIR")?;
    std::fs::write(Path::new(&out).join("generated.rs"), code)?;
    Ok(())
}
