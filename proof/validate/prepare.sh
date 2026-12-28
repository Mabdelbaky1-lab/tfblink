#!/bin/bash
# prepare.sh FOLDER     puts OpenTofu into FOLDER (checksum compared), builds program and proofs with the complete lists, and names the sizes.
set -euo pipefail; mkdir -p "$1"
versions=$(gunzip -c data/lists.bin.gz | wc -c); [ "$versions" -gt 400000 ] || { echo "RESULT bad: data/lists.bin.gz does not hold the complete lists ($versions bytes)"; exit 1; }
curl -fsSL --retry 3 --max-time 180 -o "$1/tofu.zip" "$TOFU_ADDRESS"; echo "$TOFU_SUM  $1/tofu.zip" | sha256sum -c -; unzip -qo "$1/tofu.zip" tofu -d "$1"; "$1/tofu" version
cargo build --release --offline -p tfblink -p tfblink-proof; target/release/tfblink versions
python3 -I proof/validate/selftest.py target/release/tfblink target/release/tfblink-proof data/lists.bin.gz
echo "bytes: tofu.zip $(wc -c < "$1/tofu.zip"), our program $(wc -c < target/release/tfblink), packed $(gzip -9c target/release/tfblink | wc -c)"
p=$(curl -fsSL --retry 3 --max-time 60 "https://registry.opentofu.org/v1/providers/hashicorp/aws/$TO/download/linux/amd64" | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["download_url"])')
echo "bytes: provider $TO $(curl -fsSLI --max-time 60 "$p" | tr -d '\r' | awk 'tolower($1) == "content-length:" { n = $2 } END { print n }')"; nproc; free -m | sed -n 2p; df -h . | tail -1
echo "RESULT ok"
