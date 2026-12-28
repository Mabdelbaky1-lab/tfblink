#!/usr/bin/env python3
"""Compares our answers with the official check (tofu validate). Python 3.9 or newer, nothing else.

  compare.py TFBLINK PROOF LISTS WORK COUNT MODULES.txt [ODD]

MODULES.txt: one public project in each line: OWNER/NAME COMMIT [FOLDER]. For each one:
  1. fetch this commit, run "tofu init -backend=false", read the version of the AWS provider from the new lock file
  2. "tofu validate -json" and "tfblink check --version V": does one of them see an error where the other one sees none?
  3. COUNT planted mistakes, one at a time: the same question
ODD: a folder with small invented projects (proof/odd): code that looks strange and is right. Only the official check can say whether
it is really right, so each one is shown to both.
Ends with 1 when there is a single false alarm: we say "breaks", and the official check says that the code is valid.
"""
import json, os, re, shutil, subprocess, sys

tool, proof, lists, work, count, modules = sys.argv[1:7]
tofu = os.environ.get("TOFU", "tofu")
os.makedirs(work, exist_ok=True)
cache = os.path.abspath(os.path.join(work, "plugins")); os.makedirs(cache, exist_ok=True)
env = dict(os.environ, TF_PLUGIN_CACHE_DIR=cache, TF_PLUGIN_CACHE_MAY_BREAK_DEPENDENCY_LOCK_FILE="1", TF_IN_AUTOMATION="1")


def run(args, cwd=None):
    return subprocess.run(args, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)


def official(folder):
    out = json.loads(run([tofu, "validate", "-json"], folder).stdout or b"{}")
    return [d for d in out.get("diagnostics", []) if d["severity"] == "error"], out.get("valid")


def ours(folder, version):
    out = json.loads(run([tool, "check", ".", "--version", version, "--format", "json"], folder).stdout)
    # the official check looks at the folder and at what it calls, we look at all folders: only the first ones can be compared
    return [p for p in out.get("places", []) if p["level"] == "breaks"], [p for p in out.get("places", []) if p["level"] == "look"]


def show(d):
    r = d.get("range") or {}
    return "%s:%s %s" % (r.get("filename", "?"), (r.get("start") or {}).get("line", "?"), (d.get("summary", "") + ": " + d.get("detail", ""))[:200].replace("\n", " "))


false_alarms = missed = agreed = checked = 0
kinds = {}
for line in open(modules, encoding="utf-8"):
    part = line.split("#")[0].split()
    if not part: continue
    name, commit, sub = part[0], part[1], part[2] if len(part) > 2 else "."
    if not re.fullmatch(r"[\w.-]+/[\w.-]+", name) or not re.fullmatch(r"[0-9a-f]{40}", commit): raise SystemExit("bad line: " + line)
    folder = os.path.join(work, name.replace("/", "__"))
    if not os.path.isdir(folder):
        os.makedirs(folder)
        for c in (["git", "init", "-q"], ["git", "fetch", "-q", "--depth", "1", "https://github.com/%s.git" % name, commit], ["git", "checkout", "-q", "FETCH_HEAD"]): run(c, folder).check_returncode()
    root = os.path.normpath(os.path.join(folder, sub))
    i = run([tofu, "init", "-backend=false", "-input=false", "-no-color"], root)
    if i.returncode: print("NOT COMPARED %s: init failed: %s" % (name, i.stderr.decode()[-300:])); continue
    lock = open(os.path.join(root, ".terraform.lock.hcl"), encoding="utf-8").read()
    v = re.search(r'provider "[^"]*/hashicorp/aws" \{\s*version\s*=\s*"([^"]+)"', lock)
    if not v: print("NOT COMPARED %s: no AWS provider" % name); continue
    v = v[1]; checked += 1
    errors, valid = official(root)
    breaks, look = ours(root, v)
    print("%s, provider %s: official %d errors, we %d breaks, %d to look at" % (name, v, len(errors), len(breaks), len(look)))
    if valid and breaks:
        false_alarms += len(breaks)
        for p in breaks: print("  FALSE ALARM %s:%d %s" % (p["file"], p["line"], p["text"]))
    if errors and not breaks:
        for d in errors: print("  MISSED", show(d))
    if not valid or breaks: continue  # planted mistakes only in code that both call right
    for l in run([proof, "variants", lists, v, count, root]).stdout.decode().splitlines():
        x = json.loads(l)
        # a mistake in a folder that this one does not call is not seen by the official check
        old = open(x["file"], "rb").read()
        try:
            with open(x["file"], "wb") as f: f.write(x["text"].encode())
            errors, valid = official(root); breaks, look = ours(root, v)
        finally:
            with open(x["file"], "wb") as f: f.write(old)
        k = kinds.setdefault(x["kind"], [0, 0, 0, 0, 0]); k[0] += 1
        here = os.path.dirname(os.path.abspath(x["file"])) == os.path.abspath(root)
        if not valid and breaks: k[1] += 1; agreed += 1
        elif not valid and look: k[2] += 1
        elif not valid: k[3] += 1; missed += 1; print("  MISSED (%s) %s" % (x["kind"], show(errors[0]) if errors else ""))
        elif breaks and here:
            k[4] += 1; false_alarms += 1
            print("  FALSE ALARM? (%s) %s:%d" % (x["kind"], x["file"], x["line"]), breaks[0]["text"])
# the invented pieces: a copy, because init writes into the folder
odd = sorted(os.scandir(sys.argv[7]), key=lambda e: e.name) if len(sys.argv) > 7 else []
right = 0
for e in odd:
    folder = os.path.join(work, "odd", e.name)
    shutil.rmtree(folder, ignore_errors=True); shutil.copytree(e.path, folder)
    i = run([tofu, "init", "-backend=false", "-input=false", "-no-color"], folder)
    if i.returncode: print("NOT COMPARED odd/%s: init failed: %s" % (e.name, i.stderr.decode()[-300:].replace("\n", " "))); continue
    lock = os.path.join(folder, ".terraform.lock.hcl")
    v = re.search(r'provider "[^"]*/hashicorp/aws" \{\s*version\s*=\s*"([^"]+)"', open(lock, encoding="utf-8").read()) if os.path.exists(lock) else None
    errors, valid = official(folder)
    breaks, look = ours(folder, v[1] if v else "latest")
    if valid: right += 1
    else: print("  odd/%s is wrong for the official check: %s" % (e.name, show(errors[0]) if errors else ""))
    if valid and breaks:
        false_alarms += len(breaks)
        for p in breaks: print("  FALSE ALARM odd/%s %s:%d %s" % (e.name, p["file"], p["line"], p["text"]))
if odd: print("\n%d odd pieces, %d of them right for the official check" % (len(odd), right))
print("\n%-40s%8s%8s%8s%8s%14s" % ("planted", "all", "both", "look", "missed", "only we"))
for k, x in sorted(kinds.items()): print("%-40s%8d%8d%8d%8d%14d" % ((k,) + tuple(x)))
print("\n%d projects compared, %d false alarms, %d planted mistakes that both see, %d that only the official check sees" % (checked, false_alarms, agreed, missed))
sys.exit(1 if false_alarms or not checked else 0)
