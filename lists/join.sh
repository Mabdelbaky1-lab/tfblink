#!/usr/bin/env bash
# join.sh WORK PARTS DATE    adds the versions that one.sh has read (PARTS/one, PARTS/two, PARTS/said) to the store on the branch "lists".
# WORK/result/store and WORK/result/lists.bin.gz. Stops before the store when a machine failed or is missing: VERSIONS holds what was planned, as JSON.
set -euo pipefail
cd "$(dirname "$0")/.."; work="$1"; parts="$2"; date="$3"; store="$work/result/store"; mkdir -p "$store" "$parts/one" "$parts/two" "$parts/said" "$work/later"
if git fetch --depth 1 origin lists; then git archive FETCH_HEAD store | tar -x -C "$work/result"; fi
if grep -h '^RESULT bad' "$parts"/said/*.txt 2> /dev/null; then echo "RESULT bad: a machine failed or the two ways differ"; exit 1; fi
missing=
for v in $(python3 -I -c 'import json, os; print(" ".join(json.loads(os.environ.get("VERSIONS") or "[]")))'); do [ -s "$parts/one/$v.json.gz" ] || missing="$missing $v"; done
[ -z "$missing" ] || { echo "RESULT bad: planned and not read:$missing"; exit 1; }
if ls "$parts"/one/*.json.gz > /dev/null 2>&1; then python3 -I lists/lists.py add "$store" "$parts"/one/*.json.gz --second "$parts/two"; fi
git clone --quiet --bare https://github.com/lonegunmanb/terraform-aws-schema "$work/public"
for v in $(awk -F '\t' '$4 == "one way" { print $1 }' "$store/sources.txt"); do
  if git -C "$work/public" rev-parse -q --verify "refs/tags/v$v" > /dev/null; then python3 -I lists/lists.py public "$work/public" "$v" "$work/later/$v.json.gz"; fi
done
python3 -I lists/lists.py second "$store" "$work/later"
python3 -I lists/lists.py check "$store" lists/truths.txt
python3 -I lists/facts.py "$store" data
wc -c "$store"/*; awk -F '\t' '{ n[$4]++ } END { for (k in n) print n[k], "versions:", k }' "$store/sources.txt"
cargo run -q --release --offline -p tfblink-pack -- "$work/result/lists.bin" --store "$store" --date "$date" --source "https://github.com/opentofu/terraform-provider-aws"
gzip -9nf "$work/result/lists.bin"; bytes=$(wc -c < "$work/result/lists.bin.gz"); [ "$bytes" -le 1200000 ] || { echo "RESULT bad: $bytes bytes packed, the limit is 1200000"; exit 1; }
echo "RESULT ok $(wc -l < "$store/sources.txt") versions, $bytes bytes packed"
