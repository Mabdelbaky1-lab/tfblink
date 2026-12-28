#!/bin/bash
# The files of a release. Used by .github/workflows/release.yml, and good for trying here.
#   tools/pack.sh try FOLDER             the program in FOLDER says the known things about harbour-map
#   tools/pack.sh pack FOLDER SYSTEM     files/NAME-SYSTEM.tar.gz, or .zip for Windows: the program, the licences, the example, both first pages
#   tools/pack.sh action FOLDER          the action takes the program for this computer out of FOLDER, as from a release
set -euo pipefail
cd "$(dirname "$0")/.."; name=$(head -1 NAME); node=${NODE:-node}
case "${1:-}" in
  try)
    exe="$2/$name"; [ -f "$exe" ] || exe="$exe.exe"
    "$exe" --version; ways=(harbour-map ./harbour-map/ "$PWD/harbour-map")
    if command -v cygpath > /dev/null; then ways=(harbour-map '.\harbour-map\' "$(cygpath -w "$PWD/harbour-map")"); fi
    for way in "${ways[@]}"; do
      code=0; answer=$("$exe" upgrade 6.75.0 "$way") || code=$?
      [ $code = 1 ] && grep -q '^4 places break' <<< "$answer" && grep -q 'network/nat.tf' <<< "$answer" || { echo "$answer" | tail -40; echo "BAD  $way: code $code"; exit 1; }
      echo "ok   $way: 4 places break, network/nat.tf is one of them"
    done ;;
  pack)
    to="files/$name"; rm -rf "$to"; mkdir -p "$to"
    cp "$2/$name" "$to/" 2>/dev/null || cp "$2/$name.exe" "$to/"
    cp README.md README.ar.md LICENSE "$to/"; [ ! -f data/LICENCE-LISTS ] || cp data/LICENCE-LISTS "$to/"; cp -R harbour-map "$to/"
    case "$3" in *apple*) cp tools/try.command "$to/" ;; esac
    case "$3" in
      *windows*) (cd files && 7z a -bso0 "$name-$3.zip" "$name") ;;
      *) tar -czf "files/$name-$3.tar.gz" -C files "$name" ;;
    esac
    rm -rf "$to"; ls -l files ;;
  action)
    files="$(cd "$2" && pwd)"; temp=$(mktemp -d); version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1); mkdir "$temp/web" "$temp/run"; ln -s "$files" "$temp/web/v$version"
    python3 -I -c 'import functools, http.server, sys
s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(http.server.SimpleHTTPRequestHandler, directory=sys.argv[1])); print(s.server_port, flush=True); s.serve_forever()' "$temp/web" > "$temp/port" 2>/dev/null & server=$!
    trap 'kill $server; rm -rf "$temp"' EXIT; for _ in $(seq 50); do [ -s "$temp/port" ] && break; sleep 0.1; done
    code=0; env RELEASES="http://127.0.0.1:$(cat "$temp/port")" GITHUB_WORKSPACE="$PWD" RUNNER_TEMP="$temp/run" GITHUB_STEP_SUMMARY="$temp/summary" GITHUB_OUTPUT="$temp/output" INPUT_TO=6.75.0 INPUT_FOLDERS=harbour-map "$node" action/main.mjs > "$temp/screen" || code=$?
    head -3 "$temp/screen"; [ $code = 1 ] && grep -q '^breaks=[1-9]' "$temp/output" && echo "ok   loaded, compared with SHA256SUMS, started" ;;
  *) sed -n '2,5p' "$0"; exit 2 ;;
esac
