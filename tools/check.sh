#!/usr/bin/env bash
# Pre-commit gate: fails on the first red step.
set -euo pipefail
cd "$(dirname "$0")/.."
# Incremental artifacts of the generated TL crate fill disks fast (tens of GB
# with two toolchains); the gate builds without them unless asked.
export CARGO_INCREMENTAL="${CARGO_INCREMENTAL:-0}"
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --quiet
if [[ "${CHECK_MSRV:-1}" == "1" ]]; then
  msrv=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)
  if rustc --version | grep -q "^rustc ${msrv}[. ]"; then
    echo "MSRV ${msrv} is the active toolchain: tested above"
  elif rustup toolchain list | grep -q "^${msrv}"; then
    cargo "+${msrv}" test --workspace --all-features
  else
    echo "warning: MSRV toolchain ${msrv} not installed, skipping MSRV tests" >&2
  fi
fi
echo "check.sh: all green"
