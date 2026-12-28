#!/bin/bash
# Runs all checks, after ./build.sh.   ./check.sh            everything
#                                      ./check.sh engine     only one part: words, engine, module, page
# Each part ends with "RESULT ok" or "RESULT bad"; the exit code is 0 only when all are ok.
set -uo pipefail
. "$(dirname "$0")/tools/env.sh"; bad=0
JSC=/System/Library/Frameworks/JavaScriptCore.framework/Versions/Current/Helpers/jsc
words() { # nothing of one computer, and no trial part outside of its folder
  ! git grep -nIE '/(Users|home)/[a-z]|/private/(tmp|var)' -- . ':!check.sh' && ! git ls-files | grep -E '^(local\.sh|dist/|target/)'
}
engine() { # formatter, linter, tests; the numbers of harbour-map are in cli/tests/harbour_map.rs
  cargo fmt --all -- --check && run cargo clippy --offline --workspace --all-targets -- -D warnings && run cargo test --offline
}
module() { # program and module say the same, and so does the JavaScript engine of Safari (macOS only)
  "$NODE" web/try.mjs harbour-map || return 1
  [ -x "$JSC" ] || { echo "     no jsc here, Safari's engine was not tried"; return 0; }
  gunzip -c data/lists.bin.gz > "$T/lists.bin"; local a=("$T/web/engine.wasm" "$T/lists.bin" data/replacements.json data/hints.json harbour-map/*.tf harbour-map/*/*.tf harbour-map/.terraform.lock.hcl)
  "$JSC" tools/safari.js -- "${a[@]}" > "$T/jsc.txt" && "$NODE" tools/safari.js "${a[@]}" > "$T/node.txt" && cmp "$T/jsc.txt" "$T/node.txt" && echo "ok   Safari's engine and Node: the same $(wc -c < "$T/jsc.txt" | tr -d ' ') bytes for $(wc -l < "$T/jsc.txt" | tr -d ' ') questions"
}
page() { # a real Chrome without a window: opened by double click, and from an address
  run "$NODE" tools/try.mjs "$@" && run "$NODE" tools/address.mjs
}
for part in ${*:-words engine module page}; do
  case $part in words|engine|module|page) ;; *) sed -n '2,3p' check.sh; exit 2 ;; esac
  echo "== $part"; if $part; then echo "RESULT ok: $part"; else echo "RESULT bad: $part"; bad=1; fi
done
exit $bad
