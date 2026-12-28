#!/usr/bin/env bash
# try-own.sh FOLDER    tries the way of lists.yml with three versions: an old one, one that the public project does not have, and the newest one.
set -euo pipefail
cd "$(dirname "$0")/.."; out="$1"; mkdir -p "$out"
lists/one.sh "$out" 5.3.0 6.57.1 6.75.0
python3 -I lists/lists.py add "$out/store" "$out"/one/*.json.gz --second "$out/two"
python3 -I lists/lists.py check "$out/store" lists/truths.txt
python3 -I - "$out/store" <<'P'
import sys; sys.path.insert(0, "lists")
from lists import Store, find
s = Store(sys.argv[1]); o = s.one("6.75.0"); print({k: len(v) for k, v in o.things.items()}, "own words for old names:", len(o.advice)); print([(k, v) for k, v in sorted(o.advice.items())][:12])
print("settings of the provider:", len(o.bodies[o.things["provider"]["aws"]]["a"]), "arguments; functions:", sorted(o.things["function"])); assert find(o, "provider.aws.region")
P
cargo run -q --release --offline -p tfblink-pack -- "$out/lists.bin" --store "$out/store" --date 2026-12-28 --source own
echo "RESULT ok three versions read from the provider itself; the two ways agree where both know the version"
