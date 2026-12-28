#!/bin/bash
# Makes the module of the engine for the page: target/web/engine.wasm.
#
# THE ONE SWITCH.  real:  for every browser of today; needs "rustup target add wasm32-unknown-unknown" once.
#                  trial: made by a detour (folder trial), only on a Mac with this Rust, larger and slower, NOT for the public.
# It stands on "real" by itself as soon as Rust's part for the web is there. MODULE=real or MODULE=trial decides by hand.
set -euo pipefail
. "$(dirname "$0")/../tools/env.sh"; out="$T/web"; mkdir -p "$out"
[ -d "$(rustc --print sysroot)/lib/rustlib/wasm32-unknown-unknown" ] && there=real || there=trial
case ${MODULE:=$there} in
  real) run cargo build --release --offline --target wasm32-unknown-unknown -p tfblink-web; cp "$T/wasm32-unknown-unknown/release/tfblink_web.wasm" "$out/engine.wasm" ;;
  trial) trial/build-trial.sh "$out/engine64.wasm"; "$NODE" trial/narrow.mjs "$out/engine64.wasm" "$out/engine.wasm" ;;
  *) echo "MODULE is real or trial"; exit 2 ;;
esac
echo "$MODULE" > "$out/kind"
ls -l "$out/engine.wasm" | awk -v k="$MODULE" '{print "module:", $5, "bytes,", k}'
