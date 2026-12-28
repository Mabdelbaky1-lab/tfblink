#!/bin/bash
# Runs all checks, after ./build.sh.   ./check.sh            everything
#                                      ./check.sh engine     only one part: words, engine, module, page, action
#                                      ./check.sh ready      may it be shown to others? Not part of "everything"
# Each part ends with "RESULT ok" or "RESULT bad"; the exit code is 0 only when all are ok.
set -uo pipefail
. "$(dirname "$0")/tools/env.sh"; bad=0
JSC=/System/Library/Frameworks/JavaScriptCore.framework/Versions/Current/Helpers/jsc
words() { # nothing of one computer, and no trial part outside of its folder
  ! git grep -nIE '/(Users|home)/[a-z]|/private/(tmp|var)' -- . ':!check.sh' && ! git ls-files | grep -E '^(local\.sh|dist/|target/)' && tools/rename.sh --look
}
engine() { # formatter, linter, tests; the numbers of harbour-map are in cli/tests/harbour_map.rs
  cargo fmt --all -- --check && run cargo clippy --offline --workspace --all-targets -- -D warnings && run cargo test --offline || return 1
  run cargo build --release --offline -p "$(head -1 NAME)" -p "$(head -1 NAME)"-proof || return 1
  # the scripts that make the lists and that ask the official check, with small invented lists and a stand-in for OpenTofu
  python3 -I lists/lists.py selftest | tail -1 && python3 -I proof/validate/selftest.py target/release/"$(head -1 NAME)" target/release/"$(head -1 NAME)"-proof data/lists.bin.gz | tail -1
}
module() { # program and module say the same, and so does the JavaScript engine of Safari (macOS only)
  "$NODE" web/try.mjs harbour-map || return 1
  [ -x "$JSC" ] || { echo "     no jsc here, Safari's engine was not tried"; return 0; }
  gunzip -c data/lists.bin.gz > "$T/lists.bin"; local a=("$T/web/engine.wasm" "$T/lists.bin" data/replacements.json data/hints.json harbour-map/*.tf harbour-map/*/*.tf harbour-map/.terraform.lock.hcl)
  "$JSC" tools/safari.js -- "${a[@]}" > "$T/jsc.txt" && "$NODE" tools/safari.js "${a[@]}" > "$T/node.txt" && cmp "$T/jsc.txt" "$T/node.txt" && echo "ok   Safari's engine and Node: the same $(wc -c < "$T/jsc.txt" | tr -d ' ') bytes for $(wc -l < "$T/jsc.txt" | tr -d ' ') questions"
}
page() { # a real Chrome without a window: opened by double click, and from an address
  "$NODE" tools/paste.mjs && run "$NODE" tools/try.mjs "$@" && run "$NODE" tools/address.mjs && run "$NODE" tools/states.mjs
}
action() { # the action for GitHub, with small Git projects and a stand-in for GitHub
  "$NODE" action/try.mjs
}
ready() { tools/ready.sh; }
for part in ${*:-words engine module page action}; do
  case $part in words|engine|module|page|action|ready) ;; *) sed -n '2,4p' check.sh; exit 2 ;; esac
  echo "== $part"; if $part; then echo "RESULT ok: $part"; else echo "RESULT bad: $part"; bad=1; fi
done
exit $bad
