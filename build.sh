#!/bin/bash
# Builds everything into the folder dist:   ./build.sh            for trying on this computer
#                                           ./build.sh --release  for others: stops when a trial part is in it
#   dist/tfblink                 the program, with the lists inside
#   dist/tfblink-offline.html    the page as one file. It opens with a double click and works without internet
#   dist/site                    the same page as separate files, for the web
#   dist/harbour-map, dist/try.command    an invented project, and a double click (macOS) that shows the commands on it
# Needs Rust and Node, nothing else. Nothing is downloaded.
set -euo pipefail
. "$(dirname "$0")/tools/env.sh"; mkdir -p dist
[ $# = 0 ] || [ "$*" = --release ] || { sed -n '2,3p' build.sh; exit 2; }
run cargo build --release --offline
web/build.sh
"$NODE" tools/build.mjs dist "$@"
cp target/release/tfblink dist/; cp tools/try.command dist/; rm -rf dist/harbour-map; cp -R harbour-map dist/
