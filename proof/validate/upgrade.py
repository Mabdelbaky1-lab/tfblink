#!/usr/bin/env python3
"""The strongest proof: what do we say BEFORE an update, and what does the official check say AFTER it? Python 3.9 or newer, nothing else.

  upgrade.py TFBLINK WORK VERSION MINUTES COLD PROJECTS.txt OUT.json

PROJECTS.txt: OWNER/NAME COMMIT [FOLDER] in each line: public code whose own rule allows version 5 of the AWS provider and not version 6.
For each one, in this order:
  1. the code as it was published, nothing prepared: "tfblink upgrade VERSION". This is our answer, it is not changed any more
  2. the official check with the version that the rule of the code asks for: errors that were there before are not counted
  3. the version rule is changed to VERSION by an override file in every folder that has one, and the official check is asked again
  4. one error can hide another one (the official check does not look at what depends on a broken resource). So the lines that it names are
     emptied and it is asked again, until nothing new comes. Line numbers stay as they are.
  5. code that was wrong before the update hides places too. Where a place that we name is still open, the blocks with other errors are emptied
     as well, never the block of the place itself, and it is asked again. Only an error about this very line counts, and only one that says the
     argument, block, attribute or type does not exist. In a project with such errors this goes on until nothing is left to empty, also when all
     our places are found: a name that only the official check knows must not stay hidden either.
The errors of step 2 are compared as well: does our answer name what was wrong already?
Compared are places: file and line, both directions. COLD: for so many projects the provider is downloaded again without a store, to measure the time.
The last line begins with RESULT. Ends with 1 when we name a place that the official check never names, or miss a name.
"""
import collections, json, os, re, shutil, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from official import NAMES, NoAnswer, Official, ask, block_of, by_file, clear, end_of, fetch, folders, lines, ours, pin, show, version

tool, work, want, minutes, cold, projects, out = sys.argv[1:8]
tool, cold, end = os.path.abspath(tool), int(cold), time.monotonic() + 60 * float(minutes)
os.makedirs(work, exist_ok=True); T = Official(work); done = []


def repair(root, errors):
    """Empties the lines of names that are gone. Gives the number of places."""
    n = 0
    for file, l in by_file(errors).items():
        if not file or not os.path.exists(os.path.join(root, file)): continue
        t = lines(os.path.join(root, file)); had = list(t)
        for e in l:
            i = e["line"] - 1
            if not had[i].strip() or not t[i].strip(): continue
            if e["summary"] in ("Unsupported argument", "Unsupported block type"): j = end_of(had, i)
            elif e["summary"] == "Unsupported attribute" and re.match(r'\s*[\w"-]+\s*[=:]\s*\S', had[i]):
                t[i] = re.sub(r"\b(?:data\.)?aws_\w+\.\w+(?:\[[^\]]*\])?\.\w+(?:\[[^\]]*\])?", '"x"' if "${" not in had[i] else "null", had[i]); n += t[i] != had[i]; continue
            else: continue
            t[i:j + 1] = [""] * (j + 1 - i); n += 1
        with open(os.path.join(root, file), "w", encoding="utf-8") as f: f.write("\n".join(t))
    return n


def calls_others(root, e):
    """Is this error in a line that hands something to a module of others? Before init nobody without network can know its variables."""
    p = os.path.join(root, e["file"])
    if not e["file"] or not os.path.exists(p) or not e["summary"].startswith(("Unsupported argument", "Missing required")): return False
    t = lines(p); a, b = block_of(t, e["line"] - 1); m = re.search(r'(?m)^\s*source\s*=\s*"([^"]*)"', "\n".join(t[a:b + 1]))
    return bool(re.match(r"\s*module\s", t[a]) and m and not m[1].startswith("."))


def key(e): return e["file"], e["line"], e["summary"], e["detail"]


def one(name, commit, sub):
    top = os.path.join(work, (name + ("/" + sub if sub != "." else "")).replace("/", "__")); root = os.path.normpath(os.path.join(top, sub)); d = {"project": name, "commit": commit, "folder": sub}
    fetch(name, commit, top)
    before, d["our_seconds"] = ask(tool, ["upgrade", want, "."], root)
    d["rules"] = sorted({p["source_line"].strip() for p in before["places"] if p["level"] == "rule"})
    T.modules(root); where, foreign = folders(root); own = {f for f in where if f not in foreign}
    d["version_before"] = T.init(root)[1]
    if not d["version_before"].startswith("5."): raise NoAnswer("its own rule leads to %s, not to version 5" % d["version_before"])
    first = T.validate(root); old = {key(e) for e in first}; d["errors_before"] = len(old)
    said = {(p["file"], p["line"]) for l in ("breaks", "look") for p in ours(before, root, own, l) + ours({"places": before["wrong_before"]}, root, own, l)}
    # named: the same line, or a line inside a block that we name as a whole. Measured now, before any line is emptied
    spans = [(f, n, end_of(lines(os.path.join(root, f)), n - 1) + 1) for f, n in said]
    named = lambda e: any(f == e["file"] and (n == e["line"] or n < e["line"] <= last) for f, n, last in spans)
    d["before_both"] = sum(map(named, first)); left = [e for e in first if not named(e)]
    d["before_in_calls"] = [show(e) for e in left if calls_others(root, e)]; left = [e for e in left if not calls_others(root, e)]
    d["before_missed_names"] = [show(e) for e in left if NAMES.search(e["summary"]) and (os.path.dirname(e["file"]) or ".") in own]
    d["before_others"] = [show(e) for e in left if not NAMES.search(e["summary"])]
    again = ask(tool, ["upgrade", want, "."], root)[0]; d["foreign_after_init"] = sum(p["code"] == "foreign_breaks" for p in again["places"])
    d["calls_after_init"] = sum((p["file"], p["line"]) in {(e["file"], e["line"]) for e in first if calls_others(root, e)} for l in ("breaks", "look") for p in ours(again, root, own, l) + ours({"places": again["wrong_before"]}, root, own, l))
    pin(root, want); measure = sum("cold_init_seconds" in x for x in done) < cold
    if measure: d["cold_init_seconds"], v = T.init(root, cache=False); shutil.rmtree(os.path.join(root, ".terraform", "providers"), ignore_errors=True)
    d["init_seconds"], v = T.init(root)
    if v != want: raise NoAnswer("after the change the provider is %s, not %s" % (v, want))
    found = {}; rounds = 0
    while rounds < 6:
        errors = T.validate(root); rounds += 1
        if rounds == 1: d["validate_seconds"] = T.took
        fresh = [e for e in errors if key(e) not in old and key(e) not in found]
        for e in fresh: found[key(e)] = dict(e, round=rounds)
        if not fresh or not repair(root, fresh): break
    d["rounds"] = rounds; d["still"] = len([e for e in errors if key(e) not in old])
    where_own = lambda e: not e["file"] or (os.path.dirname(e["file"]) or ".") in own
    official = [e for e in found.values() if where_own(e)]; d["in_modules_of_others"] = len(found) - len(official)
    # what the removal itself has brought (a needed name is missing now) is no finding
    official = [e for e in official if e["round"] == 1 or NAMES.search(e["summary"]) and not e["summary"].startswith(("Missing", "Insufficient"))]
    places = {(p["file"], p["line"]): p for p in ours(before, root, own)}; hints = {(p["file"], p["line"]) for p in ours(before, root, own, "look")}
    theirs = {}
    for e in official: theirs.setdefault((e["file"], e["line"]), e)
    cleared = 0; late = {}
    while (old or places.keys() - theirs.keys()) and errors and cleared < 12 and clear(root, errors, places.keys() - theirs.keys()):
        cleared += 1; errors = T.validate(root)
        for e in errors:
            k = (e["file"], e["line"])
            if k in theirs or not re.match(r"Unsupported |Invalid (resource type|data source)", e["summary"]): continue
            if k in places: theirs[k] = dict(e, round=100 + cleared)
            elif key(e) not in old and where_own(e) and not named(e) and not calls_others(root, e): late[k] = e
    d["left_after_clearing"] = len(errors)
    d["cleared_rounds"] = cleared; d["after_clearing"] = sum(e["round"] > 100 for e in theirs.values()); d["open_errors"] = [show(e) for e in errors] if old or places.keys() - theirs.keys() else []
    d["both"] = sorted(places.keys() & theirs.keys()); d["first_round"] = sum(theirs[k]["round"] == 1 for k in d["both"])
    d["only_we"] = ["%s:%d %s" % (k + (places[k]["text"],)) for k in sorted(places.keys() - theirs.keys())]
    rest = [theirs[k] for k in sorted(theirs.keys() - places.keys())]
    d["only_a_hint"] = [show(e) for e in rest if (e["file"], e["line"]) in hints]; rest = [e for e in rest if (e["file"], e["line"]) not in hints]
    d["missed_names"] = [show(e) for e in rest if NAMES.search(e["summary"])] + [show(late[k]) for k in sorted(late)]
    d["missed_others"] = [show(e) for e in rest if not NAMES.search(e["summary"])]
    d["kinds"] = sorted(places[k].get("name") or places[k]["code"] for k in d["both"]); d["checked"] = [before["counts"]["names_checked"], before["counts"]["names"]]; d["lines"] = before["counts"]["lines"]
    d["other_folders"] = len([p for p in before["places"] if p["level"] == "breaks"]) - len(ours(before, root, own))
    shutil.rmtree(os.path.join(root, ".terraform"), ignore_errors=True)
    return d


unread = []
for l in open(projects, encoding="utf-8"):
    p = l.split("#")[0].split()
    if not p: continue
    title = " ".join([p[0]] + p[2:])
    if time.monotonic() > end: unread.append(title + ": no time left"); continue
    try: d = one(p[0], p[1], p[2] if len(p) > 2 else ".")
    except (NoAnswer, subprocess.TimeoutExpired, OSError) as e: unread.append("%s: %s" % (title, e)); print("NOT COMPARED %s: %s" % (title, e), flush=True); continue
    done.append(d)
    print("%-76s %s, official %d (%d rounds), both %d, only we %d, only official %d names and %d others, before %d, in others' modules %d; we %.2f s, init %.0f s, validate %.1f s" % (
        title, d["version_before"], len(d["both"]) + len(d["missed_names"]) + len(d["missed_others"]), d["rounds"], len(d["both"]), len(d["only_we"]), len(d["missed_names"]), len(d["missed_others"]), d["errors_before"], d["in_modules_of_others"], d["our_seconds"], d["init_seconds"], d["validate_seconds"]), flush=True)
    if d["errors_before"]: print("  wrong before the update: official %d, we name %d of them" % (d["errors_before"], d["before_both"]))
    for k in ("only_we", "open_errors", "only_a_hint", "missed_names", "missed_others", "before_missed_names", "before_in_calls", "before_others"):
        for x in d[k]: print("  %s: %s" % (k.upper().replace("_", " "), x), flush=True)

n = lambda k: sum(len(d[k]) for d in done)
middle = lambda k: sorted(d[k] for d in done if k in d)[len([d for d in done if k in d]) // 2] if any(k in d for d in done) else 0
kinds = collections.Counter(k for d in done for k in d["kinds"])
print("\nplaces that both name, by name:"); print("".join("  %4d  %s\n" % (c, k) for k, c in kinds.most_common()), end="")
print("NOT COMPARED: %d" % len(unread)); print("".join("  %s\n" % x for x in unread), end="")
print("\nprojects compared: %d; places that both name: %d in %d projects (%d of them in the first answer of the official check, %d after its first errors were taken out, %d after errors from before the update were taken out too)" % (len(done), n("both"), sum(bool(d["both"]) for d in done), sum(d["first_round"] for d in done), n("both") - sum(d["first_round"] + d["after_clearing"] for d in done), sum(d["after_clearing"] for d in done)))
print("wrong already before the update: the official check names %d places in %d projects, we name %d of them; it alone: %d names, %d arguments of modules of others (%d of them we name when the modules are there, after init), %d others" % (sum(d["errors_before"] for d in done), sum(bool(d["errors_before"]) for d in done), sum(d["before_both"] for d in done), n("before_missed_names"), n("before_in_calls"), sum(d["calls_after_init"] for d in done), n("before_others")))
print("projects with errors from before the update: %d, emptied until the official check had nothing left to say in %d of them" % (sum(bool(d["errors_before"]) for d in done), sum(bool(d["errors_before"]) and not d["left_after_clearing"] for d in done)))
print("the official check names it, we say \"look here yourself\": %d" % n("only_a_hint"))
print("only we: %d; only the official check: %d names, %d others (values, files, rules); in modules of others, which are not there before init: %d in %d projects (after init we name such modules in %d projects); ours in folders that the official check was not asked about: %d" % (n("only_we"), n("missed_names"), n("missed_others"), sum(d["in_modules_of_others"] for d in done), sum(bool(d["in_modules_of_others"]) for d in done), sum(bool(d["foreign_after_init"]) for d in done), sum(d["other_folders"] for d in done)))
print("seconds, the middle one: we %.3f; official: preparing with the download %.1f (measured %d times), preparing with the provider in a store %.1f, the check itself %.1f" % (middle("our_seconds"), middle("cold_init_seconds"), sum("cold_init_seconds" in d for d in done), middle("init_seconds"), middle("validate_seconds")))
json.dump({"form": 1, "to": want, "projects": done, "not_compared": unread}, open(out, "w"), indent=1)
bad = [t for c, t in ((n("only_we"), "%d places that only we name" % n("only_we")), (n("missed_names"), "%d names that we miss" % n("missed_names")), (n("before_missed_names"), "%d names wrong before the update that we miss" % n("before_missed_names")), (not done, "nothing was compared")) if c]
print("\nRESULT %s; %d projects compared, %d not, %d places that both name" % ("bad: " + ", ".join(bad) if bad else "ok", len(done), len(unread), n("both")))
sys.exit(1 if bad else 0)
