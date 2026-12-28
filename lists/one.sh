#!/usr/bin/env bash
# one.sh OUT VERSION...   gets the list of each version in two ways and compares them. Runs on GitHub's computers (Linux).
#   way 1: OpenTofu asks the provider that OpenTofu's registry gives out ("tofu providers schema -json")
#   way 2: the public project lonegunmanb/terraform-aws-schema, made with Terraform from HashiCorp's own files
# OUT/one/VERSION.json.gz and, when way 2 knows the version, OUT/two/VERSION.json.gz
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; out="$1"; shift; mkdir -p "$out/one" "$out/two"; out="$(cd "$out" && pwd)"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
git clone --quiet --bare https://github.com/lonegunmanb/terraform-aws-schema "$tmp/public"
bad=0
for v in "$@"; do
  [[ "$v" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "not a version: $v"; exit 2; }
  began=$SECONDS; w="$tmp/w"; rm -rf "$w"; mkdir "$w"
  printf 'terraform {\n  required_providers {\n    aws = {\n      source  = "hashicorp/aws"\n      version = "= %s"\n    }\n  }\n}\n' "$v" > "$w/main.tf"
  for try in 1 2 3; do ( cd "$w" && tofu init -input=false -no-color > init.txt 2>&1 ) && break; cat "$w/init.txt"; [ "$try" = 3 ] && exit 1; sleep $((try * 20)); done
  ( cd "$w" && tofu providers schema -json > schema.json )
  bytes=$(stat -c %s "$w/schema.json"); rm -rf "$w/.terraform"
  python3 "$here/lists.py" official "$w/schema.json" "$v" "$out/one/$v.json.gz"
  if git -C "$tmp/public" rev-parse -q --verify "refs/tags/v$v" > /dev/null; then
    python3 "$here/lists.py" public "$tmp/public" "$v" "$out/two/$v.json.gz"
    python3 "$here/lists.py" same "$out/one/$v.json.gz" "$out/two/$v.json.gz" || bad=1
  else echo "$v: only one way"; fi
  echo "$v: $bytes bytes from the provider, $(stat -c %s "$out/one/$v.json.gz") bytes kept, $((SECONDS - began)) s"
done
exit $bad
