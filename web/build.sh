#!/bin/bash
# Makes the module of the engine for the page: target/web/engine.wasm. Needs "rustup target add wasm32-unknown-unknown" once.
set -euo pipefail
. "$(dirname "$0")/../tools/env.sh"; out="$T/web"; mkdir -p "$out"
[ -d "$(rustc --print sysroot)/lib/rustlib/wasm32-unknown-unknown" ] || { echo "Rust's part for the web is missing: rustup target add wasm32-unknown-unknown"; exit 1; }
run cargo build --release --offline --target wasm32-unknown-unknown -p tfblink-web
cp "$T/wasm32-unknown-unknown/release/tfblink_web.wasm" "$out/engine.wasm"
ls -l "$out/engine.wasm" | awk '{print "module:", $5, "bytes"}'
