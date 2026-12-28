#!/bin/bash
# May this project be shown to others?   tools/ready.sh      after ./build.sh. Called by "./check.sh ready" and by the workflows.
# Red as long as something is only a promise. Every line says what is missing.
set -uo pipefail
. "$(dirname "$0")/env.sh"; bad=0; name=$(head -1 NAME)
no() { echo "BAD  $1"; bad=1; }
for f in README.md README.ar.md; do
  l=$(grep -n 'WAITS-FOR' "$f" | cut -d: -f1 | tr '\n' ' '); [ -z "$l" ] || no "$f, line $l: this place waits for a result that was not measured yet (WAITS-FOR)"
  ! grep -qE 'Not released yet|لم تصدر بعد' "$f" || no "$f still says that nothing is released"
done
[ -f dist/site/index.html ] || no "dist/site is missing: ./build.sh"
! grep -rqsE '(github\.com/|uses: |//)OWNER[/.]' dist/site dist/*.html || no "OWNER still stands in the page, in the place of the name on GitHub"
n=$(dist/"$name" versions --format json 2>/dev/null | sed -n 's/.*"count":\([0-9]*\).*/\1/p'); [ "${n:-0}" -ge 190 ] || no "the lists hold ${n:-no} versions, not all of them"
[ -f data/LICENCE-LISTS ] || no "data/LICENCE-LISTS is missing"
v=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); grep -q "^## $v (20[0-9-]*)" CHANGELOG.md || no "CHANGELOG.md has no day for version $v"
for f in README.md README.ar.md page/page.js; do # the example for GitHub names the short tag that release.yml really sets
  ! grep -oE '(tfblink|\$\{n\}|\$\{[A-Za-z.]*\}[A-Za-z]*)@v[0-9]+' "$f" | grep -vq "@v${v%%.*}$" || no "$f: the example for GitHub has to say @v${v%%.*} for version $v"
done
grep -qE '^  push:' .github/workflows/check-and-publish.yml || no "check-and-publish.yml starts only by hand: take the # away from push and pull_request"
grep -qE '^  push:' .github/workflows/release.yml || no "release.yml starts only by hand: take the # away from push"
grep -qE '^  release:' .github/workflows/release.yml || no "release.yml does not move the short tag after a release: take the # away from release"
# The last word of the run asks for results by name. A name without its step would keep the page back for ever.
w=.github/workflows/check-and-publish.yml
for n in $(sed -n 's/^ *tools\/step\.sh --all \(words .*\)/\1/p' $w); do grep -qE "step\.sh $n [0-9]" $w || no "$w asks for the result \"$n\", and no step gives it"; done
[ $bad = 0 ] && echo "ok   ready for the public"; exit $bad
