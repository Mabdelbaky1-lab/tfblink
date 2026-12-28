#!/bin/bash
# ONLY FOR TRYING, until Rust's part for the web is installed.   build-trial.sh OUT.wasm
# This Mac's compiler makes bitcode for itself, a small tool (retarget.c) turns it into WebAssembly with 64-bit memory,
# Apple's clang and the linker of the Rust toolchain do the rest.
set -euo pipefail
. "$(dirname "$0")/../tools/env.sh"; O="$T/trial"; mkdir -p "$O"
X=room,take_lists,take_facts,take_file,take_zip,not_read,forget,ask,answer,memory_is_full
TC="$(rustc --print sysroot)"; LD="$TC/lib/rustlib/aarch64-apple-darwin/bin/gcc-ld/wasm-ld"
[ "$O/retarget" -nt trial/retarget.c ] || clang -O2 trial/retarget.c -o "$O/retarget" -L"$TC/lib" -lLLVM -Wl,-rpath,"$TC/lib"
rm -rf "$O/cargo/release/deps" "$O/cargo/release/.fingerprint" # else an old piece of bitcode could be taken
CARGO_TARGET_DIR="$O/cargo" RUSTFLAGS="-C no-vectorize-loops -C no-vectorize-slp -C save-temps=yes" run cargo rustc --release --offline --manifest-path trial/Cargo.toml --lib
bc=$(find "$O/cargo" -name "*tfblink_web*.lto.after-restriction.bc" | head -1)
run "$O/retarget" "$bc" "$O/engine.o" "$X"
clang --target=wasm64-unknown-unknown -O2 -mbulk-memory -fno-builtin -nostdlib -c -o "$O/base.o" trial/base.c
"$LD" -mwasm64 --no-entry $(for e in ${X//,/ }; do echo --export=$e; done) --gc-sections -O2 --strip-all -z stack-size=1048576 -o "$1" "$O/engine.o" "$O/base.o"
rm -rf "$O/cargo/release/deps"
