#!/usr/bin/env bash
# Builds core/ to web/slop.wasm. The web folder is then the whole site.
set -euo pipefail
cd "$(dirname "$0")"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/core/target/wasm}"
T=wasm32-unknown-unknown
if command -v rustup >/dev/null; then
  # A Homebrew rustc earlier on PATH has no wasm target, so pin the pair.
  RUSTC="$(rustup which rustc)"; export RUSTC
  "$(rustup which cargo)" build --release --target $T --manifest-path core/Cargo.toml
else
  cargo build --release --target $T --manifest-path core/Cargo.toml
fi
cp "$CARGO_TARGET_DIR/$T/release/slop_core.wasm" web/slop.wasm
ls -lh web/slop.wasm | awk '{print "web/slop.wasm", $5}'
