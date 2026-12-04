# Phase 0 — Bootstrap Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An empty-but-green cargo workspace for pyrorust with licensing, CI and a complete porting inventory.

**Architecture:** One cargo workspace with the nine crates named in the spec, each an empty library that
already carries the crate-level policy attributes. A workspace policy test enforces those attributes so
later phases cannot drop them. PORTING.md is generated once from a pyrofork checkout by a committed script.

**Tech Stack:** Rust (edition 2021, MSRV 1.85), cargo workspace, GitHub Actions, Python 3 (inventory script only).

**Spec:** the PyroRust Porter system prompt (phases, architecture, stability rules) — mirrored in PORTING.md.

## Global Constraints

- License LGPL-3.0-or-later; keep Pyrogram/pyrofork/tgcrypto attribution (NOTICE).
- Every crate: `#![forbid(unsafe_code)]`; `#![warn(missing_docs)]` (CI turns warnings into errors).
- Edition 2021, `rust-version` pinned in the workspace `Cargo.toml`.
- Before each commit: `cargo fmt --all`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test --workspace`.
- CI: fmt, clippy, test on stable + MSRV, ubuntu-latest + macos-latest.
- Commit subjects `pyrorust: <what>`; phase 0 commits go straight to main.

## Review Focus

1. A future crate added without the policy attributes → the policy test must fail (Task 1 test enumerates `crates/*`, not a fixed list).
2. A crate that forgets `license.workspace = true` / `rust-version.workspace = true` → policy test fails.
3. MSRV drift: a dependency raising MSRV silently → CI MSRV job (Task 3) catches it.
4. PORTING.md missing a pyrofork methods/types category → inventory script derives rows from the directory listing, not by hand.
5. Secrets in the repo → .gitignore covers session files (`*.session`, `*.session-journal`) and `.env`.

---

### Task 1: Workspace skeleton + policy test

**Files:** Create `Cargo.toml`, `rust-toolchain` (none: CI picks toolchains), `crates/<name>/{Cargo.toml,src/lib.rs}` for
pyrorust-crypto, pyrorust-tl-parser, pyrorust-tl-gen, pyrorust-tl, pyrorust-errors, pyrorust-mtproto,
pyrorust-session, pyrorust-storage, pyrorust; Test: `crates/pyrorust/tests/workspace_policy.rs`.

- [ ] Write `every_crate_forbids_unsafe_code`, `every_crate_warns_on_missing_docs`, `every_crate_inherits_workspace_metadata`
      (scan `CARGO_MANIFEST_DIR/../*/`; assert at least 9 crates found).
- [ ] Run `cargo test --workspace` → FAIL (lib.rs files lack the attributes).
- [ ] Add attributes + crate docs to every lib.rs, workspace metadata to every Cargo.toml.
- [ ] Run fmt / clippy / test → PASS. Also `cargo +1.85 test --workspace` → PASS.

### Task 2: License, NOTICE, README, .gitignore

- [ ] `LICENSE` = LGPL-3.0 text, `COPYING` = GPL-3.0 text (copied from pyrofork COPYING.lesser / COPYING).
- [ ] `NOTICE` credits Pyrogram (Dan), pyrofork (Mayuri-Chan), tgcrypto, states derivative-work status.
- [ ] `README.md`: status (pre-alpha, nothing usable yet), crate map, license, link to PORTING.md.

### Task 3: CI

- [ ] `.github/workflows/ci.yml`: jobs fmt, clippy (stable), test matrix {stable, 1.85} × {ubuntu-latest, macos-latest}.

### Task 4: PORTING.md

- [ ] `tools/porting_inventory.py <pyrofork>` prints markdown rows: one per pyrofork top-level module/package,
      one per methods/<category> (with file count), one per types/<category>, one per tests/ file.
- [ ] PORTING.md = spec summary, phase table, status tables (generated rows), decisions log, known gaps, "Next session starts here".
- [ ] Commit, push main.
