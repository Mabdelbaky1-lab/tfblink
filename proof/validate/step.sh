#!/bin/bash
# step.sh NAME MINUTES COMMAND...   One step of a run on GitHub that must never end red and must never hide a failure.
# The output goes to out/NAME.txt, the end of it to the log, one line "RESULT ok: NAME ..." or "RESULT bad: NAME ..." to out/RESULT.txt.
# step.sh --end NAME...             The last line of a job: ok only when every step in the list is there and ok.
set -uo pipefail; mkdir -p out; touch out/RESULT.txt
if [ "$1" = --end ]; then
  shift; bad=
  for n in "$@"; do grep -q "^RESULT ok: $n:" out/RESULT.txt || bad="$bad $n"; done
  cat out/RESULT.txt; r="RESULT ok"; [ -z "$bad" ] || r="RESULT bad: not ok:$bad"
  { cat out/RESULT.txt; echo; echo "$r"; } | sed 's/^/    /' >> "${GITHUB_STEP_SUMMARY:-/dev/null}"; echo "$r"; exit 0
fi
name=$1 minutes=$2; shift 2; began=$SECONDS; code=0
timeout --kill-after=30s "${minutes}m" "$@" > "out/$name.txt" 2>&1 || code=$?
said=$(grep '^RESULT ' "out/$name.txt" | tail -1); said=${said#RESULT }
if [ $code = 124 ] || [ $code = 137 ]; then r="bad: $name: stopped after $minutes minutes"
elif [[ "$said" == bad* ]]; then r="bad: $name: ${said#bad: }"
elif [ $code != 0 ]; then r="bad: $name: ended with $code"
else r="ok: $name: ${said#ok}"; fi
tail -c 60000 "out/$name.txt" | cut -c1-600; echo "RESULT $r ($((SECONDS - began)) s)" | tee -a out/RESULT.txt; exit 0
