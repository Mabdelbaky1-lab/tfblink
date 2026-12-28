# Only for trying

This folder makes a module for the page on a Mac that does not have Rust's part for the web (`wasm32-unknown-unknown`), and the
trial lists. Nothing here gets into a release: `build.sh --release` refuses it.

To remove it: `rustup target add wasm32-unknown-unknown`, delete this folder, and take the line `trial)` out of `web/build.sh`.

| File | What it does |
|---|---|
| `build-trial.sh`, `Cargo.toml`, `lib.rs`, `bare.rs`, `retarget.c`, `base.c` | the module with 64-bit memory |
| `narrow.mjs` | makes ordinary 32-bit memory of it, so that every browser can run it |
| `trial-lists.sh`, `trial-names.py` | `data/lists.bin.gz` out of a few lists, until all of them are there |
