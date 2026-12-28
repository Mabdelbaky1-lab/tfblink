#!/usr/bin/env python3
"""get_public.py FOLDER     fetches the projects of public.txt into FOLDER/a, b, fresh and old, for proof/run.sh, and one public pull request
as FOLDER/pr124.txt. Only on GitHub's computers. Ends with 1 when one is missing."""
import os, re, shutil, sys, urllib.request
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from official import NoAnswer, fetch
to, bad, n = sys.argv[1], 0, 0
for l in open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "public.txt"), encoding="utf-8"):
    p = l.split("#")[0].split()
    if not p: continue
    d = os.path.join(to, p[0], p[1].replace("/", "__") if p[0] == "fresh" else p[1].split("/")[1])
    try: fetch(p[1], p[2], d); n += 1
    except NoAnswer as e: print("MISSING %s: %s" % (p[1], e)); bad += 1; continue
    for x in ("examples", "test", "tests", "wrappers", ".git"): shutil.rmtree(os.path.join(d, x), ignore_errors=True)
# the form that proof/real_project.py reads: "--- path +1 -1" before the changes of each file
text = urllib.request.urlopen("https://github.com/outerbounds/terraform-aws-metaflow/pull/124.diff", timeout=60).read().decode(); out = []
for part in re.split(r"(?m)^diff --git .*\n", text)[1:]:
    name, at = re.search(r"(?m)^\+\+\+ b/(.*)$", part), part.find("@@")
    if not name or at < 0: continue
    body = part[at:].rstrip("\n"); out.append("--- %s +%d -%d\n%s\n" % (name[1], len(re.findall(r"(?m)^\+", body)), len(re.findall(r"(?m)^-", body)), body))
open(os.path.join(to, "pr124.txt"), "w", encoding="utf-8").write("".join(out))
print("%d projects fetched, %d missing, %d files in the pull request" % (n, bad, len(out))); sys.exit(1 if bad or not out else 0)
