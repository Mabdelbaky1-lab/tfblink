#!/usr/bin/python3 -I
"""Only for the trial lists: which types exist in a version, also those whose content was not fetched.
   trial-names.py TREE.tsv REGISTER.go... > names.txt       The tree names files (awsEip.go), the registers know the real names (aws_eip)."""
import re, sys
names = {}
for f in sys.argv[2:]:
    for part, name, fn in re.findall(r'\b(\w+)\["(\w+)"\] = \w+\.(\w+?)Schema\(\)', open(f).read()):
        kind = {"resources": "resource", "dataSources": "data", "ephemeralResources": "ephemeral"}[part]
        names[kind, fn.lower()] = name
lost = 0
for l in open(sys.argv[1]):
    if not re.match(r"generated/\w+/\w+\.go\t", l): continue
    kind, file = l.split("\t")[0].split("/")[1:3]
    n = names.get((kind, file[:-3].lower()))
    if n: print(kind, n)
    else: lost += 1; print("unknown file:", kind, file, file=sys.stderr)
print(lost, "files without a name", file=sys.stderr)
