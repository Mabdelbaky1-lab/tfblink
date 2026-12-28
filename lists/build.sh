#!/usr/bin/env bash
# build.sh OUT DATE    the complete lists out of the public project lonegunmanb/terraform-aws-schema at one fixed commit (needs network, git, cargo).
# OUT/store, OUT/lists.bin.gz. Runs on GitHub's computers. Limit for the packed lists: 1.2 MB.
set -euo pipefail
cd "$(dirname "$0")/.."; out="$1"; date="$2"; mkdir -p "$out"; COMMIT=38edd0fdbbdd1343b95ac1675a4fbb17710007c5; ADDRESS=https://github.com/lonegunmanb/terraform-aws-schema
python3 -I lists/lists.py selftest
git clone --quiet --bare "$ADDRESS" "$out/public"
[ "$(git -C "$out/public" rev-parse 'v6.75.0^{commit}')" = "$COMMIT" ] || { echo "RESULT bad: v6.75.0 is another commit now"; exit 1; }
# versions that came later stay out: the lists then always say the same
for t in $(git -C "$out/public" tag -l 'v*'); do git -C "$out/public" merge-base --is-ancestor "$t" "$COMMIT" 2>/dev/null || echo "not before v6.75.0: $t"; done > "$out/later.txt"; wc -l < "$out/later.txt"; head -3 "$out/later.txt"
versions=$(git -C "$out/public" tag -l 'v*' | sed 's/^v//' | grep -E '^[0-9]+\.[0-9]+\.[0-9]+$' | awk -F. '$1 == 5 || ($1 == 6 && $2 <= 75) || $0 == "4.67.0"')
python3 -I lists/lists.py whole "$out/store" "$out/public" $versions
python3 -I lists/lists.py check "$out/store" lists/truths.txt
for v in 4.67.0 5.100.0 6.75.0; do python3 -I lists/lists.py public "$out/public" $v "$out/$v.json.gz"; python3 -I lists/lists.py same "$out/store@$v" "$out/$v.json.gz"; done # read once more in the slow way
wc -c "$out"/store/*
python3 -I lists/facts.py "$out/store" data > "$out/facts.txt" || true; cat "$out/facts.txt" | sed 's/^RESULT/records:/' # contradictions are shown here and judged at the end
cargo run -q --release --offline -p tfblink-pack -- "$out/lists.bin" --store "$out/store" --date "$date" --source "$ADDRESS"
gzip -9nf "$out/lists.bin"; bytes=$(wc -c < "$out/lists.bin.gz"); n=$(wc -l < "$out/store/sources.txt")
[ "$bytes" -le 1200000 ] || { echo "RESULT bad: the packed lists have $bytes bytes, the limit is 1200000"; exit 1; }
[ "$n" -ge 190 ] || { echo "RESULT bad: only $n versions"; exit 1; }
facts=$(tail -1 "$out/facts.txt" | sed 's/^RESULT //'); [[ "$facts" == ok* ]] || { echo "RESULT bad: $facts"; exit 1; }
echo "RESULT ok $n versions, $bytes bytes packed"
