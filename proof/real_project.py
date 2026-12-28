#!/usr/bin/python3 -I
"""Compares our places with what somebody changed by hand in a real pull request.
   real_project.py TFBLINK FOLDER DIFF FROM TO      DIFF: the changed files with their @@ parts, "--- path +1 -1" before each file"""
import json, os, re, subprocess, sys
tool, folder, diff, old, new = sys.argv[1:6]
changed, file, at = {}, None, 0
for l in open(diff, encoding="utf-8"):
    m = re.match(r"--- (\S+) \+\d+ -\d+$", l)
    if m: file = m[1]; continue
    m = re.match(r"@@ -(\d+)", l)
    if m: at = int(m[1]); continue
    if l[0] == "-": changed[(file, at)] = l[1:].strip(); at += 1
    elif l[0] == " ": at += 1
here = {k: v for k, v in changed.items() if os.path.exists(os.path.join(folder, k[0]))}
out = json.loads(subprocess.run([tool, "upgrade", new, ".", "--from", old, "--format", "json"], cwd=folder, stdout=subprocess.PIPE).stdout)
names = [p for p in out["places"] if p["level"] in ("breaks", "old")]
rules = [p for p in out["places"] if p["level"] == "rule"]
hit = [p for p in names if (p["file"], p["line"]) in here]
print("names that we call broken or old: %d; the author changed %d of these lines by hand" % (len(names), len(hit)))
for p in names:
    if p not in hit: print("  only we:  %s:%d %s" % (p["file"], p["line"], p["text"]))
print("version rules that we call too narrow: %d; changed by hand: %d" % (len(rules), sum((p["file"], p["line"]) in here for p in rules)))
ours = {(p["file"], p["line"]) for p in out["places"]}
for (f, n), t in sorted(here.items()):
    if (f, n) not in ours and f.endswith(".tf"): print("  only the author:  %s:%d  %s" % (f, n, t[:100]))
