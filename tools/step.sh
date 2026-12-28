#!/bin/bash
# One step of a run on GitHub, with a true result that is not a colour:   tools/step.sh NAME MINUTES COMMAND...
#   out/NAME.txt      everything that the command wrote
#   out/NAME.result   one line: "RESULT ok: NAME" or "RESULT bad: NAME: reason". The same line is the last one on the screen.
# The step is green in any case, as long as GATE is not "closed". GATE=closed (in the workflows: as soon as the project is public) makes a bad result red.
#   tools/step.sh --all NAME...      the last word: every NAME must have a good result below the folder out
set -uo pipefail
summary() { [ -z "${GITHUB_STEP_SUMMARY:-}" ] || printf '%s\n' "$1" >> "$GITHUB_STEP_SUMMARY"; }
finish() { echo "$1"; summary "- $1"; case $1 in "RESULT ok"*) exit 0 ;; esac; [ "${GATE:-open}" = closed ] && exit 1; exit 0; }
mkdir -p out
if [ "${1:-}" = --all ]; then
  shift; reason=
  for name in "$@"; do
    found=$(find out -name "$name.result" -exec cat {} +)
    echo "     ${found:-no result: $name}"
    case $found in "") reason="$reason, $name has no result" ;; *"RESULT bad"*) reason="$reason, $name" ;; esac
  done
  reason=${reason#, }
  [ -z "$reason" ] && ok=yes || ok=no
  [ -z "${GITHUB_OUTPUT:-}" ] || echo "ok=$ok" >> "$GITHUB_OUTPUT"
  [ $ok = yes ] && line="RESULT ok" || line="RESULT bad: $reason"
  echo "$line" > out/result.txt; finish "$line"
fi
[ $# -ge 3 ] || { sed -n '2,6p' "$0"; exit 2; }
name=$1 minutes=$2; shift 2
if command -v timeout > /dev/null && timeout --version > /dev/null 2>&1; then limit=(timeout -k 20 "${minutes}m"); else limit=(perl -e 'alarm shift; exec @ARGV or exit 127' $((minutes * 60))); fi
"${limit[@]}" "$@" 2>&1 | tee "out/$name.txt"; code=${PIPESTATUS[0]}
case $code in
  0) line="RESULT ok: $name" ;;
  124|137|142) line="RESULT bad: $name: stopped after $minutes minutes" ;;
  *) line="RESULT bad: $name: code $code, $(grep -E '^(BAD|RESULT bad|error|FAILED)|panicked' "out/$name.txt" | head -1 | tr -d '\r' | cut -c1-160)" ;;
esac
echo "$line" > "out/$name.result"; finish "$line"
