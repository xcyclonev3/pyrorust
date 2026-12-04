//! Workspace-wide policy checks: every crate must keep the safety and
//! documentation attributes required by PORTING.md, and inherit the shared
//! package metadata (license, MSRV) from the workspace.

// Test-only code: panicking on a broken checkout is the desired failure mode.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};

/// Directories of every crate under `crates/`.
fn crate_dirs() -> Vec<PathBuf> {
    let crates_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/ directory")
        .to_path_buf();
    let mut dirs: Vec<PathBuf> = fs::read_dir(&crates_root)
        .expect("read crates/")
        .map(|entry| entry.expect("dir entry").path())
        .filter(|path| path.join("Cargo.toml").is_file())
        .collect();
    dirs.sort();
    assert!(
        dirs.len() >= 9,
        "expected at least 9 crates under {}, found {}",
        crates_root.display(),
        dirs.len()
    );
    dirs
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// `rust-version` from the workspace `Cargo.toml`.
fn workspace_msrv() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifest = read(&root.join("Cargo.toml"));
    manifest
        .lines()
        .find_map(|line| line.strip_prefix("rust-version = "))
        .map(|value| value.trim().trim_matches('"').to_string())
        .expect("workspace.package.rust-version")
}

/// The CI workflow: active location first, pending location second (see PORTING.md D9).
fn ci_workflow() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let active = root.join(".github/workflows/ci.yml");
    let pending = root.join("ci/github-actions/ci.yml");
    if active.is_file() {
        read(&active)
    } else {
        read(&pending)
    }
}

#[test]
fn ci_tests_the_pinned_msrv() {
    let ci = ci_workflow();
    let msrv = workspace_msrv();
    assert!(
        ci.contains(&format!("\"{msrv}\"")),
        "CI test matrix must include the MSRV {msrv} pinned in Cargo.toml"
    );
}

#[test]
fn every_crate_forbids_unsafe_code() {
    for dir in crate_dirs() {
        let lib = read(&dir.join("src/lib.rs"));
        assert!(
            lib.contains("#![forbid(unsafe_code)]"),
            "{} is missing #![forbid(unsafe_code)]",
            dir.display()
        );
    }
}

#[test]
fn every_crate_warns_on_missing_docs() {
    for dir in crate_dirs() {
        let lib = read(&dir.join("src/lib.rs"));
        assert!(
            lib.contains("#![warn(missing_docs)]"),
            "{} is missing #![warn(missing_docs)]",
            dir.display()
        );
    }
}

#[test]
fn every_crate_inherits_workspace_metadata() {
    for dir in crate_dirs() {
        let manifest = read(&dir.join("Cargo.toml"));
        for key in [
            "license.workspace = true",
            "rust-version.workspace = true",
            "edition.workspace = true",
        ] {
            assert!(
                manifest.contains(key),
                "{} Cargo.toml is missing `{key}`",
                dir.display()
            );
        }
        assert!(
            manifest.contains("[lints]") && manifest.contains("workspace = true"),
            "{} Cargo.toml must opt into workspace lints",
            dir.display()
        );
    }
}
