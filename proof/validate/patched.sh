#!/bin/bash
# patched.sh TFBLINK WORK    writes our patch into harbour-map and into two old public modules and asks the official formatter whether it would change a line
# that was in order before. A missing program or a patch that changes nothing is bad.
set -uo pipefail; tool="$PWD/$1"; work="$2"; bad=; rm -rf "$work"; mkdir -p "$work"; cp -R harbour-map "$work/harbour-map"
while read -r set name commit; do
  [ "$set" = old ] || continue; case "$name" in *ec2-instance|*vpc) ;; *) continue ;; esac
  d="$work/$(basename "$name")"; mkdir -p "$d"; (cd "$d" && git init -q && git fetch -q --depth 1 "https://github.com/$name.git" "$commit" && git checkout -q FETCH_HEAD) || { bad="$bad fetch"; continue; }
done < proof/validate/public.txt
"$tool" --version && "$TOFU" version > /dev/null || { echo "RESULT bad: a program is missing"; exit 1; }
for d in "$work"/*/; do
  ( cd "$d" || exit; before=$("$TOFU" fmt -check -recursive | sort)
    cp -R . "$work.before"; "$tool" patch "$TO" --from 5.100.0 --with-update --write | tail -4
    diff -r . "$work.before" > "$work.diff"; changed=$(grep -c '^diff' "$work.diff"); lines=$(grep -c '^>' "$work.diff"); rm -rf "$work.before"; after=$("$TOFU" fmt -check -recursive | sort)
    new=$(comm -13 <(echo "$before") <(echo "$after")); echo "$(basename "$d"): formatter unhappy before: $(echo "$before" | grep -c .), new: ${new:-none}; the patch changed $lines lines in $changed files"
    [ "$changed" -gt 0 ] || exit 1
    [ -z "$new" ] || { "$TOFU" fmt -check -diff -recursive | head -80; exit 1; } ) || bad="$bad $(basename "$d")"
done
[ -z "$bad" ] && echo "RESULT ok" || { echo "RESULT bad: formatter:$bad"; exit 1; }
