#!/usr/bin/env python3
"""facts.py STORE DATA     asks the complete lists about every record in DATA/replacements.json and DATA/hints.json. Python 3.9 or newer.

A contradiction is a fault: a name that is said to be gone and is still there, a new name that does not exist, a "since" that is wrong.
Names that broke in a step or are old in the newest list and have no record are only shown: the tool finds them from the lists anyway,
a record adds what to write instead. The words of a plan must never sound like a promise."""
import json, os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from lists import Store, find, number

store, data, faults, asked, left = Store(sys.argv[1]), sys.argv[2], [], 0, 0
versions = [s[0] for s in store.steps]; seen = {}


def at(v, path):
    if v not in seen: seen[v] = store.one(v)
    x = find(seen[v], path)
    if x or path.count(".") < 3: return x
    # a key inside a value: "route" of aws_route_table is an argument with objects in it, no block
    kind, name, *rest = path.split("."); b = seen[v].bodies[seen[v].things[kind][name]] if name in seen[v].things.get(kind, {}) else {}
    a = b.get("a", {}).get(rest[0])
    return "key " + a[0] if a and json.dumps(rest[-1]) + ":" in json.dumps(a[1]) else None


def before(v): return next((x for x in reversed(versions) if number(x) < number(v) and x not in back), None)  # a version that was taken back is no "before"
def after(v): return next((x for x in versions if number(x) >= number(v)), None)
def old(x): return bool(x) and (x.endswith("old") or x == "old type" or not x.startswith(("block", "type")) and "d" in x)
def only_read(x): return bool(x) and not x.startswith(("block", "type", "old")) and "c" in x and "o" not in x and "r" not in x
def say(x, t): faults.append("%s: %s" % (x["id"], t))


records = json.load(open(os.path.join(data, "replacements.json"), encoding="utf-8")); back = {x["version"] for x in records["withdrawn"]}
records = records["replacements"]; h = json.load(open(os.path.join(data, "hints.json"), encoding="utf-8")); hints = h["hints"] + h.get("later", [])
for x in records:
    base = x["in"] + "." + x["type"]; path = base + ("." + x["path"] if x["path"] else ""); note = x.get("note", "")
    if x["in"] == "provider" or x["type"] == "*" or "key" in note or "only the nested" in note: left += 1; continue
    asked += 1; gone, since = x.get("gone_since"), x.get("old_since"); a, b = (at(before(gone), path), at(after(gone), path)) if gone and before(gone) else (None, None)
    if gone and before(gone):
        if not a: say(x, "was not there in " + before(gone))
        if x.get("only_read_since"):
            if not only_read(b): say(x, "can still be set in %s: %s" % (after(gone), b))
        elif b and not (x["where"] == "set" and only_read(b)): say(x, "is still there in %s: %s" % (after(gone), b))
        if not x.get("back_since") and not x.get("only_read_since") and x["where"] != "set" and at(versions[-1], path): print("a name that came back, perhaps with another meaning: %s in %s" % (x["id"], versions[-1]))
    elif not gone:
        now = at(versions[-1], path)
        if not now: say(x, "is not in " + versions[-1])
        elif x.get("list_shows") is not False and not old(now): say(x, "is not old in %s: %s" % (versions[-1], now))
    if since and before(since) and x.get("list_shows") is not False:
        p, q = at(before(since), path), at(after(since), path)
        if old(p): say(x, "was old already in " + before(since))
        if q and not old(q) and not gone: say(x, "is not old yet in %s: %s" % (after(since), q))
    to = x.get("to")
    if to and to.startswith("aws_"):
        if not any(at(versions[-1], k + "." + to) for k in ("resource", "data")): say(x, "there is no type " + to)
    elif to and x["do"] in ("rename", "value", "into"):
        where = path.rsplit(".", 1)[0] + "." + to; t = x.get("to_since") or gone or versions[-1]
        if not at(after(t), where): say(x, "the new name %s is not in %s" % (to, after(t)))
        if x.get("to_since") and number(t) > (5, 0, 0) and before(t) and at(before(t), where): say(x, "the new name was there already in " + before(t))
for x in hints:
    if x["in"] in ("provider", "all"): left += 1; continue
    v = after(x["since"]); base = x["in"] + "." + x["type"]; asked += 1
    if not at(v, base + ("." + x["path"] if x["path"] else "")): say(x, "%s is not in %s" % (x["path"] or "the type", v))
for x in records + hints:
    if re.search(r"\b(will|shall|going to)\b", x["text"]) or re.search(r"سوف", x["text_ar"]): say(x, "sounds like a promise")
    for t in re.findall(r"`(aws_(?!managed_rules)\w+?)(?:`|\.NAME)", x["text"]):
        if not any(at(v, k + "." + t) for v in (versions[-1], before("6.0.0")) for k in ("resource", "data", "ephemeral")): say(x, "names a type that does not exist: " + t)

have = {(x["in"] + "." + x["type"], x["path"]) for x in records}


def known(key, path): return any((key, path.rsplit(".", i)[0]) in have for i in range(path.count(".") + 1)) or (key, "") in have or ("*", path) in {(k.split(".")[1], p) for k, p in have}


def walk(one, n, path, out):
    b = one.bodies[n]
    for name, (f, t) in b.get("a", {}).items():
        out[path + name] = f
        if isinstance(t, list) and t[0] == "body": walk(one, t[2], path + name + ".", out)
    for name, x in b.get("b", {}).items(): out[path + name] = "block" + (" old" if one.bodies[x[3]].get("d") else ""); walk(one, x[3], path + name + ".", out)
    return out


# what broke in each step: gone (types and names that could be written) and newly needed at the top
print("names without a record (information, no fault):"); n = 0; broke = {}  # version -> types whose code can break with this step, small steps too
last = store.one(versions[0]); last.things = {k: dict(x) for k, x in last.things.items()}
for v, step in store.steps[1:]:
    one = last  # only what the step changes is looked at
    for l in step:
        p = l.split(" ")
        if p[1] not in ("resource", "data", "ephemeral"): continue
        key = p[1] + "." + p[2]; here = last.things.setdefault(p[1], {}); was = here.pop(p[2], None)
        if p[0] == "+": here[p[2]] = int(p[3])
        if p[0] == "-":
            broke.setdefault(v, set()).add(key)
            if not known(key, ""): print("  %-8s gone      %s" % (v, key)); n += 1
        elif was is not None:
            x, y = walk(last, was, "", {}), walk(one, int(p[3]), "", {})
            for q in x:
                if q in y or any(q.startswith(r + ".") for r in x if r not in y) or only_read(x[q]) or q.startswith("timeouts"): continue
                broke.setdefault(v, set()).add(key)
                if not known(key, q): print("  %-8s gone      %s.%s" % (v, key, q)); n += 1
            for q in y:
                if "r" not in y[q][:1] or "block" in y[q] or q not in x or "r" in x[q][:1]: continue
                broke.setdefault(v, set()).add(key)
                if not known(key, q): print("  %-8s needed    %s.%s" % (v, key, q)); n += 1
one = store.one(versions[-1]); total = 0
for kind in ("resource", "data", "ephemeral"):
    for name, b in sorted(one.things.get(kind, {}).items()):
        if one.bodies[b].get("d"): total += 1; known(kind + "." + name, "") or print("  old type  %s.%s" % (kind, name))
        for q, f in walk(one, b, "", {}).items():
            if old(f):
                total += 1
                if not known(kind + "." + name, q): print("  old       %s.%s.%s  %s" % (kind, name, q, f)); n += 1
small = {v: k for v, k in broke.items() if not v.endswith(".0.0") and v != "5.3.0"}  # 5.3.0 is the first one after 4.67.0 in the public lists
print("steps inside 5.x and 6.x in which a name went away or became needed: %d of %d, %d types: %s" % (len(small), len([v for v in versions if not v.endswith(".0.0")]) - 2, len(set().union(*small.values())) if small else 0, " ".join("%s(%d)" % (v, len(k)) for v, k in small.items())))
print("%d names are old in %s; %d names or steps have no record" % (total, versions[-1], n))
print("".join("FAULT %s\n" % f for f in faults) + "%d records asked, %d cannot be asked in these lists, %d faults" % (asked, left, len(faults)))
print("RESULT " + ("bad: %d records contradict the lists" % len(faults) if faults else "ok %d records" % asked)); sys.exit(1 if faults else 0)
