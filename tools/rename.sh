#!/bin/bash
# The name of the tool stands in the file NAME: line 1 the name (command, crates, address), line 2 the Arabic name, line 3 the owner on GitHub.
#   tools/rename.sh                      writes what NAME says into every file that is in Git
#   tools/rename.sh newname "اسم جديد"    the same, and changes NAME first
#   tools/rename.sh --look               only says whether every file has the name of NAME
# Afterwards: ./build.sh, ./check.sh, and the pictures and the film once more (they show the name). The project on GitHub is renamed by its owner.
set -euo pipefail
cd "$(dirname "$0")/.."
line() { sed -n "$1p" "$2"; }
old=$(sed -n 's/^name = "\(.*\)"/\1/p' cli/Cargo.toml | head -1); old_ar=$(sed -n 's/^app\.name,[^,]*,\([^,]*\),.*/\1/p' page/texts.csv)
owner=$(sed -n 's|.*https://github\.com/\([A-Za-z0-9-]*\)/'"$old"'.*|\1|p' action/main.mjs | head -1)
if [ "${1:-}" != --look ] && [ $# -gt 0 ]; then
  [ $# = 2 ] || { sed -n '2,6p' "$0"; exit 2; }
  printf '%s\n%s\n%s\n' "$1" "$2" "$(line 3 NAME)" > NAME
fi
new=$(line 1 NAME); new_ar=$(line 2 NAME); new_owner=$(line 3 NAME)
[[ "$new" =~ ^[a-z][a-z0-9]{1,30}$ ]] || { echo "the name needs 2 to 31 small letters and digits, a letter first: $new"; exit 2; }
[[ "$new_owner" =~ ^[A-Za-z0-9-]+$ ]] && [ -n "$new_ar" ] && [ -n "$old" ] && [ -n "$old_ar" ] && [ -n "$owner" ] || { echo "a name is missing: NAME has three lines"; exit 2; }
if [ "${1:-}" = --look ]; then
  [ "$old|$old_ar|$owner" = "$new|$new_ar|$new_owner" ] && { echo "ok   every file has the name $new"; exit 0; }
  echo "BAD  NAME says $new, $new_ar, $new_owner; the files say $old, $old_ar, $owner. Run tools/rename.sh"; exit 1
fi
[ "$old|$old_ar|$owner" != "$new|$new_ar|$new_owner" ] || { echo "nothing to do: the name is $new already"; exit 0; }
# In code and texts the name stands as it is, in Python's help in capitals. Pictures and other files that are no text stay.
export OLD="$old" NEW="$new" OLD_AR="$old_ar" NEW_AR="$new_ar" OWNER="$owner" NEW_OWNER="$new_owner"
git grep -zlIiF -e "$old" -e "$old_ar" -e "$owner" -- . ':!NAME' | while IFS= read -r -d '' f; do
  [ -L "$f" ] || perl -0777 -pi -e 's/\Q$ENV{OLD}\E/$ENV{NEW}/g; s/\Q\U$ENV{OLD}\E/\U$ENV{NEW}/g; s/\Q$ENV{OLD_AR}\E/$ENV{NEW_AR}/g; s/\Q$ENV{OWNER}\E(?=[\/.])/$ENV{NEW_OWNER}/g; my ($a, $b) = (lc $ENV{OWNER}, lc $ENV{NEW_OWNER}); s/\Q$a\E(?=\.github\.io)/$b/g' "$f"
done
git ls-files -z | while IFS= read -r -d '' f; do
  case "${f##*/}" in *"$old"*) mv "$f" "$(dirname "$f")/$(basename "$f" | sed "s/$old/$new/g")"; echo "moved: $f" ;; esac
done
. tools/env.sh
cargo fmt --all 2>/dev/null || echo "cargo fmt did not run: run it before ./check.sh"
case "$new" in *"$old"*) old_left="$old_ar" ;; *) old_left="$old" ;; esac
left=$(git grep -IiF -e "$old_left" -e "$old_ar" -- . ':!NAME' | head -5 || true)
[ -z "$left" ] && echo "ok   $old is now $new, $old_ar is now $new_ar" || { echo "BAD  the old name still stands here:"; echo "$left"; exit 1; }
echo "     Pictures and the film still show the old name: node tools/pictures.mjs, node film/film.mjs"
