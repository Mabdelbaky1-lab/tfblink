#!/bin/bash
# ONLY FOR TRYING, until all lists were fetched: makes data/lists.bin.gz from the lists that are on this computer.
#   trial-lists.sh FOLDER       in it: 5.100.0/resource.aws_eip.json ...; names of all types in target/names_VERSION.txt (trial/trial-names.py)
set -euo pipefail
cd "$(dirname "$0")/.."; a=()
for v in 4.67.0 5.3.0 5.100.0 6.0.0 6.20.0 6.75.0; do a+=("$v=$1/$v"); [ -f "target/names_$v.txt" ] && a+=(--names "$v=target/names_$v.txt"); done
./target/release/tfblink-pack target/lists.bin "${a[@]}" --date 2026-12-28 --source "github.com/lonegunmanb/terraform-aws-schema (MIT), made from the AWS provider (MPL-2.0)"
gzip -9nc target/lists.bin > data/lists.bin.gz; ls -l data/lists.bin.gz | awk '{print "packed:", $5, "bytes"}'
