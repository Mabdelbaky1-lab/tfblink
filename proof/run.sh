#!/bin/bash
# All proofs with real code. proof/run.sh MODULES_A MODULES_B FRESH OLD PULLREQUEST_DIFF      (folders with public modules, one project in each folder)
set -uo pipefail
. "$(dirname "$0")/../tools/env.sh"; B=target/release/tfblink; P=target/release/tfblink-proof; L=data/lists.bin.gz
run cargo build --offline --release -p tfblink -p tfblink-proof 2>&1 | grep -E '^(error|warning)' -A9
END='^([0-9]+ places? |Nothing)'; A="$1"; C="$2"; F="$3"; O="$4"; D="$5"
echo "== 1. Public modules, each with the version that it asks for itself"
n=0; bad=0; files=0
for d in "$A"/* "$C"/* "$F"/*; do
  j=$("$B" check "$d" --format json); n=$((n + 1))
  k=$(printf %s "$j" | /usr/bin/python3 -I -c 'import json,sys; j=json.load(sys.stdin); print(j["counts"]["breaks"], j["counts"]["files"], j["counts"]["names_checked"], j["counts"]["names"], j["counts"]["look"], ",".join(sorted({r["version"] or "?" for r in j["roots"]})))')
  set -- $k; [ "$1" = 0 ] || { bad=$((bad + 1)); echo "BREAKS $1 in $(basename "$d") ($6)"; }; [ "$5" = 0 ] || echo "look   $5 in $(basename "$d")"
done; echo "$n projects, $bad with breaks"
"$B" check "$A" "$C" "$F" | grep -E '^([0-9]+ places? |Nothing|Checked)'
echo "== 2. The old modules with the list before the big step, and after it"
for v in 5.100.0 6.75.0; do echo "$v: $("$B" check "$O" --version $v | grep -E "$END")"; done
echo "== 3. A real project and the pull request that somebody made by hand later"
/usr/bin/python3 -I proof/real_project.py "$PWD/$B" "$F/outerbounds__terraform-aws-metaflow" "$D" 5.100.0 6
echo "== 4. The patch, written and checked again: first only what works today (checked with 5.100.0), then the rest"
rm -rf target/work/patched; mkdir -p target/work; cp -R "$F/outerbounds__terraform-aws-metaflow" target/work/patched
(cd target/work/patched && ../../../$B patch 6 --from 5.100.0 --write 2>&1 | tail -2; ../../../$B check --version 5.100.0 | grep -E "$END"; ../../../$B patch 6 --from 5.100.0 --with-update --write 2>&1 | tail -3; ../../../$B upgrade 6 --from 5.100.0 | grep -E "$END")
echo "== 5. Planted mistakes"; run "$P" plant $L 6.75.0 "${COUNT:-300}" "$A"/* "$C"/* "$F"/* | cut -c1-200
echo "== 6. Times"; "$P" speed $L 6.75.0 "$A" "$C"
