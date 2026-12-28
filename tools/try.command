#!/bin/bash
# Double click. Shows the best commands on a small invented project. Nothing is changed, nothing is sent.
cd "$(dirname "$0")" || exit 1
bold=$(printf '\033[1m'); off=$(printf '\033[0m')
step() { printf '\n%s%s%s\n' "$bold" "$1" "$off"; [ -t 0 ] && { printf 'Press Enter to see it. '; read -r _; }; printf '\n%s$ %s%s\n\n' "$bold" "${*:2}" "$off"; "./${@:2}"; }
clear 2>/dev/null
echo "A small project (harbour-map) uses version 5 of the AWS plug-in. What happens with version 6?"
step "1. Which lines break, and what to write instead" tfblink upgrade 6 harbour-map
step "2. The changes that already work with version 5, as a patch. It is only shown; --write would change the files" tfblink patch 6 harbour-map
step "3. The same with the changes that work only together with the update, and the version rule" tfblink patch 6 harbour-map --with-update
step "4. Everything the lists know about one resource" tfblink history aws_eip
printf '\n%sYour own code:%s  ./tfblink upgrade 6 FOLDER      All commands:  ./tfblink --help\n' "$bold" "$off"
[ -t 0 ] && { printf 'Press Enter to close. '; read -r _; }
exit 0
