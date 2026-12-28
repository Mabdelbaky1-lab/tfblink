#!/usr/bin/env python3
"""proofs.py PUBLIC COUNT    runs proof/run.sh with the lists in data/ and judges the numbers that must hold with complete lists.
Then random damage in the same code for 40 seconds: the engine may never stop."""
import os, re, subprocess, sys
d, count = sys.argv[1], sys.argv[2]
r = subprocess.run(["proof/run.sh"] + [os.path.join(d, x) for x in ("a", "b", "fresh", "old", "pr124.txt")], env=dict(os.environ, COUNT=count), stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
t = r.stdout.decode("utf-8", "replace"); print(t); bad = []
m = re.search(r"(?m)^(\d+) projects, (\d+) with breaks", t)
if not m or int(m[1]) != 50 or int(m[2]): bad.append("public modules: %s" % (m[0] if m else "no answer"))
m = re.search(r"broken or old: (\d+); the author changed (\d+) of", t)
if not m or int(m[2]) < 16: bad.append("the real project: %s" % (m[0] if m else "no answer"))
m = re.search(r"(?m)^all numbered kinds\s+(\d+)\s+(\d+)\s+(\d+)\s+(\d+)", t)
if not m: bad.append("no planted mistakes")
else:
    n, breaks, look = map(int, m.groups()[:3]); said = "planted %d: breaks %.1f %%, with hints %.1f %%" % (n, 100 * breaks / n, 100 * (breaks + look) / n); print(said)
    if breaks < 0.88 * n or breaks + look < 0.98 * n: bad.append(said)
r = subprocess.run(["cargo", "run", "-q", "--offline", "--profile", "strict", "-p", "tfblink-proof", "--", "damage", "data/lists.bin.gz", "40", "harbour-map", "proof/odd"] + [os.path.join(d, x) for x in ("a", "b", "fresh")], stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
t = r.stdout.decode("utf-8", "replace"); print(t)
if r.returncode or "stops: 0;" not in t: bad.append("damage: " + " ".join(t.split())[-200:])
print("RESULT " + ("bad: " + "; ".join(bad) if bad else "ok 50 projects without a break; " + said)); sys.exit(1 if bad else 0)
