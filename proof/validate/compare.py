#!/usr/bin/env python3
"""Compares our answers with the official check (tofu validate), place by place. Python 3.9 or newer, nothing else.

  compare.py TFBLINK PROOF LISTS WORK VERSION COUNT MINUTES MODULES.txt [ODD]

MODULES.txt: one public project in each line: OWNER/NAME COMMIT [FOLDER]. Each one is fetched, its version rule is set to VERSION by an override file,
and both are asked: "tofu validate" and "tfblink check --version VERSION". Only folders that the official check looks at are compared.
Then COUNT planted mistakes in each project: a few at a time in different blocks; where the two answers differ, one alone.
ODD: a folder with small invented projects (proof/odd): code that looks strange and is right. The official check judges whether it is really right.

A "false alarm" is a place that we call "breaks" and for which the official check has no error, also not when it is made to look: it passes by
everything after a "dynamic" block that it cannot count yet, and names after "[*]" or "[each.key]". Then the earlier blocks are taken out, or the
first member is asked for, and it is asked once more. Such a place is counted apart ("asleep"). Every project, piece and mistake ends in one of the
counts below; what could not be compared is counted too and never as agreement. The last line begins with RESULT.
Ends with 1 for a false alarm, or when more than one of twenty projects or pieces could not be compared.
"""
import json, os, re, shutil, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from official import NAMES, NoAnswer, Official, ask, awake, block_of, clear, fetch, folders, lines, norm, ours, pin, show

tool, proof, lists, work, want, count, minutes, modules = sys.argv[1:9]
odd = sys.argv[9] if len(sys.argv) > 9 else None
tool, proof, lists, count, end = os.path.abspath(tool), os.path.abspath(proof), os.path.abspath(lists), int(count), time.monotonic() + 60 * float(minutes)
os.makedirs(work, exist_ok=True); T = Official(work)
alarms, hidden, unread, late = [], [], [], 0
asleep = []  # the official check looks away at first, and names the same line as soon as it is made to look
# right for newer versions of Terraform only: OpenTofu does not know the word, so it cannot judge this piece
OTHER_LANGUAGE = {"04_action_trigger": "OpenTofu 1.13 has no actions"}
kinds = {}  # kind -> planted, both, only a hint of ours, missed, asleep, false alarm, not compared


def prepare(root):
    T.modules(root); pin(root, want); _, v = T.init(root)
    if v != want: raise NoAnswer("the provider is %s, not %s" % (v, want))


def both(root, name=None):
    """Errors of the official check, our breaks, our hints. With a name: also counts what does not agree."""
    where = folders(root)[0]
    errors = T.validate(root); answer = ask(tool, ["check", ".", "--version", want], root)[0]
    breaks = ours(answer, root, where)
    if name:
        theirs = {(e["file"], e["line"]) for e in errors}
        foreign = {k.split(".")[0] for f, k in folders(root)[1].items() if any(os.path.dirname(e["file"]) == f for e in errors)}
        fits = lambda p: (p["file"], p["line"]) in theirs or p["code"] == "foreign_breaks" and p["text"].split("`")[1] in foreign
        only = [p for p in breaks if not fits(p)]; left, now, n = {(p["file"], p["line"]) for p in only}, errors, 0
        while left and now and n < 6 and clear(root, now, left):  # errors elsewhere are taken out, then it is asked again
            n += 1; now = T.validate(root); seen = {(e["file"], e["line"]) for e in now if re.match(r"Unsupported |Invalid (resource type|data source)", e["summary"])}
            asleep.extend("%s %s:%d hidden by another error" % (name, f, l) for f, l in left & seen); left -= seen
        only = [p for p in only if (p["file"], p["line"]) in left]
        # when the official check has errors elsewhere it may have stopped before this place: that is no proof against us, and none for us
        for p in only: (hidden if errors else alarms).append("%s %s:%d %s" % (name, p["file"], p["line"], p["text"]))
        for e in errors:
            if not any((p["file"], p["line"]) == (e["file"], e["line"]) for p in breaks) and not any(p["code"] == "foreign_breaks" and ".terraform" in e["file"] for p in breaks): print("  only the official check (%s): %s" % ("a name" if NAMES.search(e["summary"]) else "no name", show(e)))
        c = answer["counts"]
        print("%-70s official %d, we %d, names checked %d of %d, %.1f s" % (name, len(errors), len(breaks), c["names_checked"], c["names"], T.took), flush=True)
    return errors, breaks, ours(answer, root, where, "look")


def planted(root, name):
    """COUNT mistakes, spread over the kinds as they come."""
    global late
    r = subprocess.run([proof, "variants", lists, want, str(count * 6), root], stdout=subprocess.PIPE, timeout=120)
    if r.returncode: raise NoAnswer("no planted mistakes: code %d" % r.returncode)
    where, spots = {d for d in folders(root)[0] if ".terraform" not in d.split(os.sep)}, []
    for l in r.stdout.decode().splitlines():
        x = json.loads(l); file = norm(x["file"], root)
        if (os.path.dirname(file) or ".") not in where or x["kind"].startswith("(") or len(spots) == count: continue
        old = open(os.path.join(root, file), "rb").read().decode("utf-8", "replace"); a = lines(os.path.join(root, file))
        n = 0
        while n < min(len(old), len(x["text"])) and old[n] == x["text"][n]: n += 1
        m = 0
        while m < min(len(old), len(x["text"])) - n and old[len(old) - 1 - m] == x["text"][len(x["text"]) - 1 - m]: m += 1
        spots.append({"kind": x["kind"], "file": file, "at": n, "to": len(old) - m, "new": x["text"][n:len(x["text"]) - m], "block": block_of(a, x["line"] - 1), "line": x["line"], "text": x["text"].split("\n")[x["line"] - 1].strip()[:90]})

    def tried(group, look_there=False):
        """Both answers with these mistakes in the code. look_there: the official check alone, made to look at the line of the only mistake."""
        kept = {}
        try:
            for s in sorted(group, key=lambda s: -s["at"]):
                p = os.path.join(root, s["file"]); kept.setdefault(p, open(p, "rb").read())
                t = open(p, "rb").read().decode("utf-8", "replace"); open(p, "wb").write((t[:s["at"]] + s["new"] + t[s["to"]:]).encode())
            if look_there:
                for f in os.listdir(root if os.path.dirname(group[0]["file"]) == "" else os.path.join(root, os.path.dirname(group[0]["file"]))):
                    p = os.path.join(root, os.path.dirname(group[0]["file"]), f)
                    if os.path.isfile(p): kept.setdefault(p, open(p, "rb").read())
                return T.validate(root) if awake(root, group[0]["file"], group[0]["line"] - 1) else []
            return both(root)
        finally:
            for p, t in kept.items(): open(p, "wb").write(t)

    def inside(l, s): return [x for x in l if x["file"] == s["file"] and s["block"][0] <= x["line"] - 1 <= s["block"][1]]

    def note(s, i):
        k = kinds.setdefault(s["kind"], [0] * 7); k[0] += 1; k[i] += 1

    left, alone = list(spots), []
    while left:
        group = []
        for s in list(left):
            if len(group) < 6 and s["kind"][:2] not in ("10", "12", "7 ") and not any(g["file"] == s["file"] and g["block"][0] <= s["block"][1] and s["block"][0] <= g["block"][1] for g in group): group.append(s); left.remove(s)
        if not group: alone += left; break
        if time.monotonic() > end: late += len(group); continue
        try: errors, breaks, _ = tried(group)
        except NoAnswer: alone += group; continue
        for s in group:
            if inside(errors, s) and inside(breaks, s): note(s, 1)
            else: alone.append(s)
    for s in alone:
        if time.monotonic() > end: late += 1; continue
        try: errors, breaks, look = tried([s])
        except NoAnswer as e: note(s, 6); print("  NOT COMPARED mistake in %s:%d (%s): %s" % (s["file"], s["line"], s["kind"], e)); continue
        said = "%s %s:%d (%s) now: %s" % (name, s["file"], s["line"], s["kind"], s["text"])
        if errors and breaks: note(s, 1)
        elif errors: note(s, 2 if look else 3); print("  %s %s; official: %s" % ("ONLY A HINT" if look else "MISSED", said, show(errors[0])))
        elif breaks:
            try: seen = [e for e in tried([s], True) if e["file"] == s["file"] and e["line"] == s["line"] and NAMES.search(e["summary"])]
            except NoAnswer: seen = []
            if seen: note(s, 4); asleep.append("planted: %s; the official check when it looks: %s" % (said, show(seen[0]))); continue
            note(s, 5); alarms.append("planted, and the official check calls it valid: %s; we: %s" % (said, breaks[0]["text"]))
        else: print("  harmless for both, not counted: " + said)


projects = [l.split("#")[0].split() for l in open(modules, encoding="utf-8")]; projects = [p for p in projects if p]
asked = compared = 0
for p in projects:
    name, commit, sub = p[0], p[1], p[2] if len(p) > 2 else "."; asked += 1
    top = os.path.join(work, name.replace("/", "__") + ("__" + sub.replace("/", "_") if sub != "." else "")); root = os.path.normpath(os.path.join(top, sub)); title = name + ("" if sub == "." else "/" + sub)
    try:
        if not os.path.isdir(top): fetch(name, commit, top)
        prepare(root); errors, breaks, _ = both(root, title); compared += 1
        if count and not errors and not breaks: planted(root, title)
    except (NoAnswer, subprocess.TimeoutExpired) as e: unread.append("%s: %s" % (title, e)); print("NOT COMPARED %s: %s" % (title, e), flush=True)
pieces = right = 0
for e in sorted(os.scandir(odd), key=lambda e: e.name) if odd else []:
    if not e.is_dir(): continue
    if e.name in OTHER_LANGUAGE: print("NOT ASKED odd/%s: %s" % (e.name, OTHER_LANGUAGE[e.name])); continue
    asked += 1; pieces += 1; folder = os.path.join(work, "odd", e.name)  # a copy, because init writes into the folder
    shutil.rmtree(folder, ignore_errors=True); shutil.copytree(e.path, folder)
    try: prepare(folder); errors, _, _ = both(folder, "odd/" + e.name); compared += 1; right += not errors
    except (NoAnswer, subprocess.TimeoutExpired) as x: unread.append("odd/%s: %s" % (e.name, x)); print("NOT COMPARED odd/%s: %s" % (e.name, x), flush=True)

print("\n%-32s%9s%7s%7s%8s%9s%9s%14s" % ("planted", "all", "both", "hint", "missed", "asleep", "alarm", "not compared"))
for k, x in sorted(kinds.items(), key=lambda k: int(k[0].split()[0])): print("%-32s%9d%7d%7d%8d%9d%9d%14d" % ((k,) + tuple(x)))
all_ = [sum(x[i] for x in kinds.values()) for i in range(7)]
print("%-32s%9d%7d%7d%8d%9d%9d%14d" % (("together",) + tuple(all_)))
for title, l in (("FALSE ALARMS", alarms), ("ONLY WE, but the official check had other errors there and may have stopped before", hidden), ("ASLEEP: the official check looks away and names the same line when it is made to look", asleep), ("NOT COMPARED", unread)):
    print("\n%s: %d" % (title, len(l))); print("".join("  %s\n" % x for x in l), end="")
if odd: print("\nodd pieces: %d, right for the official check: %d" % (pieces, right))
print("planted mistakes that the time did not allow: %d; answers of the official check: %d in %.0f s" % (late, T.answers, T.seconds))
bad = []
if alarms: bad.append("%d false alarms" % len(alarms))
if hidden: bad.append("%d places that only we call broken, unproved" % len(hidden))
if len(unread) * 20 > asked or not compared: bad.append("%d of %d projects and pieces could not be compared" % (len(unread), asked))
if count and compared > pieces and not all_[0]: bad.append("no planted mistake was compared")
print("\nRESULT %s; compared %d of %d projects and pieces, planted %d: both see %d, the official check only when it is made to look %d, we only hint %d, we miss %d" % ("bad: " + ", ".join(bad) if bad else "ok", compared, asked, all_[0], all_[1], all_[4], all_[2], all_[3]))
sys.exit(1 if bad else 0)
