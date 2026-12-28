#!/usr/bin/env python3
"""Lists of all names that the AWS provider knows, for every version. Python 3.9 or newer, nothing else.

  lists.py plan STORE [JOBS]             versions that OpenTofu's registry has and STORE has not, as JSON for a build matrix
  lists.py official SCHEMA.json VERSION OUT    one version from "tofu providers schema -json"
  lists.py public GITFOLDER VERSION OUT        the same version from a clone of lonegunmanb/terraform-aws-schema
  lists.py whole STORE GITFOLDER [VERSION...]  all versions of the clone at once, into an empty store: each file is read only once (minutes, not hours)
  lists.py same A B                      do two files of one version say the same? prints each difference, ends with 1. STORE@VERSION takes one out of a store
  lists.py add STORE ONE...              appends versions (sorted), only what changed; --second FOLDER: the lists of the second way
  lists.py second STORE FOLDER           looks again at versions that only one way knew
  lists.py check STORE [TRUTHS]          replays all versions, compares the checksums, asks the known truths
  lists.py get STORE VERSION             the list of one version in the form of "providers schema -json"
  lists.py history STORE KIND.TYPE       everything that ever changed in one type
  lists.py selftest

STORE is a folder of four text files; new versions are only appended:
  bodies.txt    line n is body n: {"d":1 if old, "a":{name:[flags,type]}, "b":{name:[nesting,min,max,body]}}
                or a difference: {"like":n, "gone_a":[..], "gone_b":[..], ...}
                flags: r required, o optional, c computed, d deprecated, s sensitive, w write only
                type: as in the official form; ["body",nesting,n] for arguments with a content of their own
  versions.txt  "= 6.0.0", then "+ resource aws_eip 1234" (new or changed) and "- resource aws_eip" (gone)
  advice.txt    the provider's own words for deprecated names ("Use domain instead."), same idea
  sources.txt   version, number of types, checksum, agree / one way
Descriptions are left out: the lists hold names, flags and kinds of values, no texts of the documentation except advice.
"""
import gzip, hashlib, io, json, os, re, shutil, subprocess, sys, tarfile, urllib.request

PROVIDER = "hashicorp/aws"
REGISTRY = "https://registry.opentofu.org/v1/providers/%s/versions" % PROVIDER
KINDS = [("provider", None), ("resource", "resource_schemas"), ("data", "data_source_schemas"), ("ephemeral", "ephemeral_resource_schemas"), ("function", "functions")]
FIRST = (5, 0, 0)
BEFORE = "4.67.0"  # the last one of version 4, so that the step from 4 to 5 can be shown


def number(v):
    m = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)", v)
    if not m: raise ValueError("not a version: " + v)
    return tuple(int(x) for x in m.groups())


def line(x):
    return json.dumps(x, separators=(",", ":"), sort_keys=True, ensure_ascii=False)


# ---------- one version ----------
class One:
    """bodies: the smallest parts first; things: kind -> name -> number of the body."""

    def __init__(self, version, way):
        self.version, self.way, self.bodies, self.index, self.things, self.advice = version, way, [], {}, {}, {}

    def keep(self, body):
        k = line(body)
        if k not in self.index:
            self.index[k] = len(self.bodies)
            self.bodies.append(body)
        return self.index[k]

    def note(self, x, path):
        if x.get("deprecation_message"): self.advice[path] = x["deprecation_message"]

    def arguments(self, l, path):
        o = {}
        for name, a in (l or {}).items():
            f = "".join(c for c, k in zip("rocdsw", ("required", "optional", "computed", "deprecated", "sensitive", "write_only")) if a.get(k))
            here = path + "." + name
            self.note(a, here)
            n = a.get("nested_type")
            if n: t = ["body", n["nesting_mode"], self.keep({"a": self.arguments(n.get("attributes"), here)})]
            elif "type" in a: t = a["type"]
            else: raise ValueError("no type: " + here)
            o[name] = [f, t]
        return o

    def block(self, b, path):
        self.note(b, path)
        o = {}
        if b.get("deprecated"): o["d"] = 1
        a = self.arguments(b.get("attributes"), path)
        if a: o["a"] = a
        inner = {n: [x["nesting_mode"], x.get("min_items", 0), x.get("max_items", 0), self.block(x["block"], path + "." + n)] for n, x in (b.get("block_types") or {}).items()}
        if inner: o["b"] = inner
        return self.keep(o)

    def put(self, kind, name, schema):
        n = self.keep({"f": {k: v for k, v in schema.items() if k in ("return_type", "parameters", "variadic_parameter")}}) if kind == "function" else self.block(schema["block"], kind + "." + name)
        self.things.setdefault(kind, {})[name] = n

    def save(self, file):
        o = {"form": 1, "provider": PROVIDER, "version": self.version, "way": self.way, "bodies": self.bodies, "things": self.things, "advice": self.advice}
        with open(file, "wb") as f:
            f.write(gzip.compress(line(o).encode(), 9, mtime=0))

    @staticmethod
    def load(file):
        o = json.loads(gzip.open(file).read())
        if o["form"] != 1 or o["provider"] != PROVIDER: raise ValueError("another form: " + file)
        x = One(o["version"], o["way"])
        x.bodies, x.things, x.advice = o["bodies"], o["things"], o["advice"]
        x.index = {line(b): i for i, b in enumerate(x.bodies)}
        return x


def no_texts(params):
    return [{k: v for k, v in p.items() if k in ("name", "type", "is_nullable")} for p in params or []]


def official(file, version):
    schemas = json.load(open(file, encoding="utf-8"))["provider_schemas"]
    key = [k for k in schemas if k.split("/", 1)[-1] == PROVIDER]
    if len(key) != 1: raise ValueError("this provider is not in the file: " + ", ".join(schemas))
    s, o = schemas[key[0]], One(version, "official")
    o.put("provider", "aws", s["provider"])
    for kind, field in KINDS[1:]:
        for name, x in sorted((s.get(field) or {}).items()):
            if kind == "function": x = {"return_type": x.get("return_type"), "parameters": no_texts(x.get("parameters")), "variadic_parameter": no_texts([x["variadic_parameter"]])[0] if x.get("variadic_parameter") else None}
            o.put(kind, name, x)
    if len(o.things.get("resource", {})) < 1000 or len(o.things.get("data", {})) < 400: raise ValueError("too few types: the file is not complete")
    return o


def go_text(text):
    """The JSON between the back quotes of a Go file; a back quote inside is written as ` + "`" + `."""
    m = re.search(r"const \w+ = `(.*)`\s*\n\s*func ", text, re.S)
    if not m: raise ValueError("no list in this file")
    return json.loads(m[1].replace('` + "`" + `', "`"))


def public(folder, version):
    tag = "v" + version
    names = {}
    register = subprocess.run(["git", "-C", folder, "show", tag + ":generated/register.go"], stdout=subprocess.PIPE, check=True).stdout.decode()
    # the real names stand in the register, the files have other ones (awsEip.go)
    for part, kind in (("resources", "resource"), ("dataSources", "data"), ("ephemeralResources", "ephemeral")):
        for name, fn in re.findall(r'\b%s\["(\w+)"\] = \w+\.(\w+)Schema\(\)' % part, register): names[(kind, fn.lower())] = name
    raw = subprocess.run(["git", "-C", folder, "archive", "--format=tar", tag, "generated"], stdout=subprocess.PIPE, check=True).stdout
    o, got = One(version, "public"), []
    for f in tarfile.open(fileobj=io.BytesIO(raw)):
        m = re.fullmatch(r"generated/(resource|data|ephemeral)/(\w+)\.go", f.name)
        if not m or m[2].endswith("_test"): continue
        key = (m[1], m[2].lower())
        if key not in names: raise ValueError("not in the register: " + f.name)
        got.append((m[1], names[key], go_text(tarfile_text(raw, f))))
    if len(got) != len(names): raise ValueError("%d files, but %d names in the register" % (len(got), len(names)))
    for kind, name, x in sorted(got, key=lambda g: g[:2]): o.put(kind, name, x)
    return o


def tarfile_text(raw, f):
    return raw[f.offset_data:f.offset_data + f.size].decode()


def publics(store, folder, versions=()):
    """The same as public() and add() for every version, but a file that did not change since the version before is not read again."""
    if store.steps: raise ValueError("the store is not empty")
    git = lambda *a, **k: subprocess.run(["git", "-C", folder] + list(a), stdout=subprocess.PIPE, check=True, **k).stdout
    tags = [t[1:] for t in git("tag", "-l", "v*").decode().split() if re.fullmatch(r"v\d+\.\d+\.\d+", t)]
    was = {}
    for v in sorted((t for t in tags if (number(t) >= FIRST or t == BEFORE) and (not versions or t in versions)), key=number):
        tree = {}
        for l in git("ls-tree", "-r", "-z", "v" + v, "generated").decode().split("\0"):
            m = re.fullmatch(r"\d+ blob (\w+)\tgenerated/(resource|data|ephemeral)/(\w+)\.go", l)
            if m and not m[3].endswith("_test"): tree[(m[2], m[3].lower())] = m[1]
        names, register = {}, git("show", "v%s:generated/register.go" % v).decode()
        for part, kind in (("resources", "resource"), ("dataSources", "data"), ("ephemeralResources", "ephemeral")):
            for name, fn in re.findall(r'\b%s\["(\w+)"\] = \w+\.(\w+)Schema\(\)' % part, register): names[(kind, fn.lower())] = name
        if set(names) != set(tree): raise ValueError("%s: files and register do not agree: %s" % (v, sorted(set(names) ^ set(tree))[:5]))
        now = {(k[0], names[k]): blob for k, blob in tree.items()}
        fresh = sorted((k, b) for k, b in now.items() if was.get(k) != b)
        raw, at, one = git("cat-file", "--batch", input="".join(b + "\n" for _, b in fresh).encode()), 0, One(v, "public")
        for (kind, name), blob in fresh:
            end = raw.index(b"\n", at); head = raw[at:end].split()
            if head[0].decode() != blob or head[1] != b"blob": raise ValueError("git gave another file than " + blob)
            one.put(kind, name, go_text(raw[end + 1:end + 1 + int(head[2])].decode())); at = end + 2 + int(head[2])
        steps, bodies = store.add(one, kept=set(now) - {k for k, _ in fresh})
        was = now
        yield v, len(now), len(fresh), steps, bodies


# ---------- comparing ----------
def sums(bodies):
    """A checksum for each body that does not depend on the numbers."""
    s = []
    for b in bodies:
        o = dict(b)
        if "a" in o: o["a"] = {n: [f, ["body", t[1], s[t[2]]] if isinstance(t, list) and t[0] == "body" else t] for n, (f, t) in o["a"].items()}
        if "b" in o: o["b"] = {n: [k, lo, hi, s[x]] for n, (k, lo, hi, x) in o["b"].items()}
        s.append(hashlib.sha256(line(o).encode()).hexdigest()[:24])
    return s


def digest(s, things):
    return hashlib.sha256("\n".join("%s %s %s" % (k, n, s[b]) for k in sorted(things) for n, b in sorted(things[k].items())).encode()).hexdigest()[:24]


def differences(A, a, B, b, path, sa, sb, out):
    if sa[a] == sb[b]: return
    x, y = A[a], B[b]
    if x.get("d") != y.get("d"): out.append((path, "old" if x.get("d") else "not old", "old" if y.get("d") else "not old"))
    if x.get("f") != y.get("f"): out.append((path, line(x.get("f")), line(y.get("f"))))
    xa, ya, xb, yb = x.get("a", {}), y.get("a", {}), x.get("b", {}), y.get("b", {})
    show = lambda v: "-" if v is None else "%s %s" % (v[0], line(v[1]) if not (isinstance(v[1], list) and v[1][0] == "body") else "content " + v[1][1])
    show_block = lambda v: "-" if v is None else "block %s %d..%s" % (v[0], v[1], v[2] or "")
    for n in sorted(set(xa) | set(ya) | set(xb) | set(yb)):
        here = path + "." + n
        p, q, r, s = xa.get(n), ya.get(n), xb.get(n), yb.get(n)
        left, right = show(p) if p else show_block(r), show(q) if q else show_block(s)
        if left != right: out.append((here, left, right))
        if p and q and all(isinstance(t[1], list) and t[1][0] == "body" for t in (p, q)): differences(A, p[1][2], B, q[1][2], here, sa, sb, out)
        if r and s: differences(A, r[3], B, s[3], here, sa, sb, out)


def without_w(a):
    o = One(a.version, a.way)
    o.things, o.bodies = a.things, [dict(b, a={n: [f.replace("w", ""), t] for n, (f, t) in b["a"].items()}) if "a" in b else b for b in a.bodies]
    return o


def same(a, b):
    """Only kinds that both ways know. The public project has no provider settings and no functions, and no ephemeral types at first."""
    if not any("w" in f for x in b.bodies for f, _ in x.get("a", {}).values()): a = without_w(a)  # its older lists do not know this flag
    out, sa, sb = [], sums(a.bodies), sums(b.bodies)
    for kind in ("resource", "data", "ephemeral"):
        x, y = a.things.get(kind, {}), b.things.get(kind)
        if y is None or (kind == "ephemeral" and not y): continue
        for n in sorted(set(x) | set(y)):
            if n not in x or n not in y: out.append((kind + "." + n, "there" if n in x else "-", "there" if n in y else "-"))
            else: differences(a.bodies, x[n], b.bodies, y[n], kind + "." + n, sa, sb, out)
    return out


# ---------- the store ----------
class Store:
    def __init__(self, folder):
        self.folder, self.bodies, self.sums, self.steps, self.advice, self.sources = folder, [], [], [], [], []
        self.by_sum = {}
        for l in self.read("bodies.txt"): self.body(json.loads(l))
        for file, to in (("versions.txt", self.steps), ("advice.txt", self.advice)):
            for l in self.read(file):
                if l.startswith("= "): to.append((l[2:], []))
                else: to[-1][1].append(l)
        for l in self.read("sources.txt"): self.sources.append(l.split("\t"))

    def read(self, name):
        p = os.path.join(self.folder, name)
        return open(p, encoding="utf-8").read().splitlines() if os.path.exists(p) else []

    def body(self, b):
        if "like" in b:
            o = json.loads(line(self.bodies[b["like"]]))
            for k in ("a", "b"):
                for n in b.get("gone_" + k, []): del o[k][n]
                if b.get(k): o.setdefault(k, {}).update(b[k])
                if k in o and not o[k]: del o[k]
            o.pop("d", None)
            if b.get("d"): o["d"] = 1
            b = o
        self.bodies.append(b)
        # one more line of sums(): the parts always stand before the whole
        o = dict(b)
        if "a" in o: o["a"] = {n: [f, ["body", t[1], self.sums[t[2]]] if isinstance(t, list) and t[0] == "body" else t] for n, (f, t) in o["a"].items()}
        if "b" in o: o["b"] = {n: [k, lo, hi, self.sums[x]] for n, (k, lo, hi, x) in o["b"].items()}
        s = hashlib.sha256(line(o).encode()).hexdigest()[:24]
        self.sums.append(s)
        self.by_sum[s] = len(self.bodies) - 1
        return len(self.bodies) - 1

    def at(self, version=None):
        """kind -> name -> body, and the advice, in one version (none: the newest)."""
        things, advice = {}, {}
        for v, l in self.steps:
            for x in l:
                p = x.split(" ")
                if p[0] == "+": things.setdefault(p[1], {})[p[2]] = int(p[3])
                else: del things[p[1]][p[2]]
            if v == version: break
        else:
            if version: raise ValueError("version %s is not in the lists" % version)
        for v, l in self.advice:
            for x in l:
                path, _, words = x[2:].partition("\t")
                if x[0] == "+": advice[path] = json.loads(words)
                else: del advice[path]
            if v == version: break
        return things, advice

    def add(self, one, second=None, kept=()):
        """kept: names (kind, name) that are the same as in the version before and therefore not in "one"."""
        if self.steps and number(one.version) <= number(self.steps[-1][0]): raise ValueError("%s is not newer than %s: build the store again from the oldest version" % (one.version, self.steps[-1][0]))
        if number(one.version) < FIRST and one.version != BEFORE: raise ValueError("too old")
        state = "one way"
        if second is not None:
            d = same(one, second)
            if d: raise ValueError("%s: the two ways do not agree in %d places, first: %s" % (one.version, len(d), d[0]))
            state = "agree"
        things, advice = self.at()
        s, new, lines = sums(one.bodies), {}, []

        def bring(n, base):
            """Puts body n of the new version into the store; base: what stood at this place before."""
            if s[n] in self.by_sum: return self.by_sum[s[n]]
            b, old = json.loads(line(one.bodies[n])), self.bodies[base] if base is not None else {}
            for name, x in b.get("a", {}).items():
                if isinstance(x[1], list) and x[1][0] == "body":
                    o = old.get("a", {}).get(name)
                    x[1][2] = bring(x[1][2], o[1][2] if o and isinstance(o[1], list) and o[1][0] == "body" else None)
            for name, x in b.get("b", {}).items(): x[3] = bring(x[3], old.get("b", {}).get(name, [None] * 4)[3])
            text = b
            if base is not None and "f" not in b:
                text = {"like": base}
                if b.get("d"): text["d"] = 1
                for k in ("a", "b"):
                    gone = sorted(set(old.get(k, {})) - set(b.get(k, {})))
                    if gone: text["gone_" + k] = gone
                    more = {m: x for m, x in b.get(k, {}).items() if old.get(k, {}).get(m) != x}
                    if more: text[k] = more
                if len(line(text)) >= len(line(b)): text = b
            lines.append(line(text))
            return self.body(b)

        step = []
        after = {}
        for kind in sorted(set(things) | set(one.things)):
            was, now = things.get(kind, {}), one.things.get(kind, {})
            for name in sorted(set(was) | set(now)):
                if (kind, name) in kept: n = was[name]
                elif name not in now: step.append("- %s %s" % (kind, name)); continue
                else:
                    n = bring(now[name], was.get(name))
                    if was.get(name) != n: step.append("+ %s %s %d" % (kind, name, n))
                after.setdefault(kind, {})[name] = n
        for path in advice:
            if tuple(path.split(".")[:2]) in kept: one.advice[path] = advice[path]
        words = ["- " + p for p in sorted(set(advice) - set(one.advice))] + ["+ %s\t%s" % (p, json.dumps(w, ensure_ascii=False)) for p, w in sorted(one.advice.items()) if advice.get(p) != w]
        row = [one.version, str(sum(len(x) for x in after.values())), digest(self.sums, after), state]
        os.makedirs(self.folder, exist_ok=True)
        for file, l in (("bodies.txt", lines), ("versions.txt", ["= " + one.version] + step), ("advice.txt", ["= " + one.version] + words), ("sources.txt", ["\t".join(row)])):
            with open(os.path.join(self.folder, file), "a", encoding="utf-8", newline="\n") as f: f.write("".join(x + "\n" for x in l))
        self.steps.append((one.version, step)); self.advice.append((one.version, words)); self.sources.append(row)
        return len(step), len(lines)

    def one(self, version):
        """A version back out of the store."""
        things, advice = self.at(version)
        o = One(version, "store")
        o.bodies, o.things, o.advice = self.bodies, things, advice
        return o


def get(store, version):
    one = store.one(version)

    def arguments(l, path):
        o = {}
        for n, (f, t) in l.items():
            a = {k: True for c, k in zip("rocdsw", ("required", "optional", "computed", "deprecated", "sensitive", "write_only")) if c in f}
            if isinstance(t, list) and t[0] == "body": a["nested_type"] = {"nesting_mode": t[1], "attributes": arguments(one.bodies[t[2]].get("a", {}), path + "." + n)}
            else: a["type"] = t
            if path + "." + n in one.advice: a["deprecation_message"] = one.advice[path + "." + n]
            o[n] = a
        return o

    def block(n, path):
        b = one.bodies[n]
        o = {"attributes": arguments(b.get("a", {}), path)}
        if b.get("d"): o["deprecated"] = True
        if path in one.advice: o["deprecation_message"] = one.advice[path]
        if b.get("b"): o["block_types"] = {m: dict({"nesting_mode": k, "block": block(x, path + "." + m)}, **({"min_items": lo} if lo else {}), **({"max_items": hi} if hi else {})) for m, (k, lo, hi, x) in b["b"].items()}
        return o

    s = {}
    for kind, field in KINDS:
        l = one.things.get(kind, {})
        if kind == "provider":
            if l: s["provider"] = {"block": block(l["aws"], "provider.aws")}
        elif kind == "function": s[field] = {n: one.bodies[b]["f"] for n, b in l.items()}
        else: s[field] = {n: {"block": block(b, kind + "." + n)} for n, b in l.items()}
    return {"format_version": "1.0", "provider_schemas": {"registry.opentofu.org/" + PROVIDER: s}}


def history(store, key):
    kind, name = key.split(".", 1)
    last, first = None, True
    for v, l in store.steps:
        for x in l:
            p = x.split(" ")
            if p[1:3] != [kind, name]: continue
            if p[0] == "-": yield v, key, "there", "-"; last = None
            else:
                n = int(p[3])
                if last is None: yield v, key, "-", "there"
                else:
                    out = []; differences(store.bodies, last, store.bodies, n, "", store.sums, store.sums, out)
                    for path, a, b in out: yield v, path[1:], a, b
                last = n


def find(one, path):
    """'resource.aws_eip.vpc' -> flags of an argument, 'block' for a block, None when it is not there."""
    kind, name, *rest = path.split(".")
    n = one.things.get(kind, {}).get(name)
    if n is None: return None
    if not rest: return "old type" if one.bodies[n].get("d") else "type"
    for i, r in enumerate(rest):
        b = one.bodies[n]
        if r in b.get("a", {}):
            f, t = b["a"][r]
            if i == len(rest) - 1: return f
            if not (isinstance(t, list) and t[0] == "body"): return None
            n = t[2]
        elif r in b.get("b", {}):
            n = b["b"][r][3]
            if i == len(rest) - 1: return "block old" if one.bodies[n].get("d") else "block"
        else: return None


def check(store, truths=None):
    bad = 0
    for v, types, sum_, state in store.sources:
        o = store.one(v)
        if digest(store.sums, o.things) != sum_: print("DAMAGED", v); bad += 1
        if int(types) != sum(len(x) for x in o.things.values()): print("COUNT", v); bad += 1
    asked = skipped = 0
    seen = {}
    for l in open(truths, encoding="utf-8") if truths else []:
        if not l.strip() or l[0] == "#": continue
        version, path, want = l.split(None, 2)
        if version not in [s[0] for s in store.sources]: skipped += 1; continue
        if version not in seen: seen[version] = store.one(version)
        if path.startswith("provider.") and "provider" not in seen[version].things: skipped += 1; continue  # the public project has no settings of the provider
        got = find(seen[version], path) or "-"; asked += 1
        if got != want.strip(): print("WRONG", version, path, "is", got, "should be", want.strip()); bad += 1
    print("%d versions, %d bodies, %d truths asked, %d truths about versions or settings that are not here, %d faults" % (len(store.sources), len(store.bodies), asked, skipped, bad))
    return bad


# ---------- commands ----------
def plan(folder, jobs):
    have = {s[0] for s in Store(folder).sources}
    with urllib.request.urlopen(urllib.request.Request(REGISTRY, headers={"User-Agent": "lists.py"}), timeout=60) as r: all_ = [x["version"] for x in json.load(r)["versions"]]
    new = sorted((v for v in all_ if re.fullmatch(r"\d+\.\d+\.\d+", v) and (number(v) >= FIRST or v == BEFORE) and v not in have), key=number)
    late = [v for v in new if have and number(v) < max(map(number, have))]
    if late: raise SystemExit("older versions appeared: %s. Delete the store and build it again." % " ".join(late))
    jobs = min(jobs, max(1, len(new)))
    return [" ".join(new[i::jobs]) for i in range(jobs) if new[i::jobs]]


def selftest():
    import tempfile
    att = lambda **k: dict({"type": "string"}, **k)
    def make(version, eip, more=None, old=False):
        o = One(version, "official")
        o.put("resource", "aws_eip", {"block": {"attributes": eip, "deprecated": old, "block_types": {"timeouts": {"nesting_mode": "single", "block": {"attributes": {"read": att(optional=True)}}}, "deep": {"nesting_mode": "list", "max_items": 1, "block": {"attributes": {"x": {"nested_type": {"nesting_mode": "list", "attributes": {"y": att(required=True)}}, "optional": True}}}}}}})
        o.put("data", "aws_ip", {"block": {"attributes": {"id": att(computed=True)}}})
        if more: o.put("resource", more, {"block": {"attributes": eip}})
        return o
    a = make("5.0.0", {"vpc": att(optional=True, deprecated=True, deprecation_message="Use domain instead"), "domain": att(optional=True)}, "aws_gone")
    b = make("5.1.0", {"vpc": att(optional=True, deprecated=True, deprecation_message="Use domain instead"), "domain": att(optional=True)})
    c = make("6.0.0", {"domain": att(optional=True), "region": att(optional=True)}, "aws_new", True)
    with tempfile.TemporaryDirectory() as d:
        s = Store(d + "/s"); s.add(a, a); s.add(b); s.add(c)
        s = Store(d + "/s")  # read again from the files
        for o in (a, b, c):
            assert not same(o, s.one(o.version)) and s.one(o.version).advice == o.advice, o.version
            back = get(s, o.version); json.dump(back, open(d + "/x.json", "w"))
            x = One(o.version, "official"); y = back["provider_schemas"]["registry.opentofu.org/" + PROVIDER]
            for k, f in KINDS[1:4]:
                for n, z in y[f].items(): x.put(k, n, z)
            assert not same(o, x) and x.advice == o.advice
            o.save(d + "/o.gz"); assert not same(One.load(d + "/o.gz"), o)
        assert check(s) == 0
        assert [h[1:] for h in history(s, "resource.aws_eip")] == [("resource.aws_eip", "-", "there"), ("", "not old", "old"), ("region", "-", 'o "string"'), ("vpc", 'od "string"', "-")]
        assert find(a, "resource.aws_eip.vpc") == "od" and find(c, "resource.aws_eip.vpc") is None and find(c, "resource.aws_eip.deep.x.y") == "r"
        # planted faults must be found
        for o, places in ((make("5.1.0", {"domain": att(optional=True)}), 1), (make("5.1.0", {"vpc": att(optional=True), "domain": att(required=True)}), 2)): assert len(same(b, o)) == places
        w = make("5.1.0", {"p": att(optional=True, write_only=True)}); assert not same(w, make("5.1.0", {"p": att(optional=True)})) and same(make("5.1.0", {"p": att(optional=True)}), w)
        for wrong in (lambda: s.add(b), lambda: s.add(make("6.1.0", {}), make("6.1.0", {"q": att(optional=True)})), lambda: s.at("9.9.9")):
            try: wrong()
            except ValueError: pass
            else: raise AssertionError("a fault was accepted")
        # all versions at once must give the same store as one after the other
        go = lambda n, x: "package x\nconst %s = `%s`\n\nfunc %sSchema() {}" % (n, json.dumps(x), n)
        base = {"version": 0, "block": {"attributes": {"vpc": att(optional=True, deprecated=True)}, "block_types": {"deep": {"nesting_mode": "list", "block": {"attributes": {"x": att(optional=True)}}}}}}
        more = json.loads(json.dumps(base)); more["block"]["block_types"]["deep"]["block"]["attributes"]["y"] = att(required=True)
        git = lambda *a: subprocess.run(["git", "-C", d + "/g", "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"] + list(a), check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        os.makedirs(d + "/g"); git("init", "-q")
        history_ = [("4.66.0", {"awsEip": base}), ("5.9.0", {"awsEip": base, "awsGone": base}), ("5.10.0", {"awsEip": more, "awsGone": base}), ("6.0.0", {"awsEip": more, "awsNew": base}), ("6.1.0", {"awsEip": base, "awsNew": base, "awsGone": more})]
        for v, files in history_:
            shutil.rmtree(d + "/g/generated", ignore_errors=True); os.makedirs(d + "/g/generated/resource"); os.makedirs(d + "/g/generated/data")
            reg = 'dataSources["aws_ip"] = data.AwsIpSchema()\n'; open(d + "/g/generated/data/awsIp.go", "w").write(go("awsIp", base)); open(d + "/g/generated/data/awsIp_test.go", "w").write("x")
            for n, x in files.items():
                open(d + "/g/generated/resource/%s.go" % n, "w").write(go(n, x)); reg += 'resources["%s"] = resource.%sSchema()\n' % (re.sub("([A-Z])", r"_\1", n).lower(), n[0].upper() + n[1:])
            open(d + "/g/generated/register.go", "w").write(reg); git("add", "-A"); git("commit", "-qm", v); git("tag", "v" + v)
        one_by_one, at_once = Store(d + "/s1"), Store(d + "/s2")
        for v, _ in history_[1:]: one_by_one.add(public(d + "/g", v))
        assert [x[0] for x in publics(at_once, d + "/g")] == ["5.9.0", "5.10.0", "6.0.0", "6.1.0"]
        for f in ("bodies.txt", "versions.txt", "advice.txt", "sources.txt"): assert open(d + "/s1/" + f).read() == open(d + "/s2/" + f).read(), f
        assert check(Store(d + "/s2")) == 0
        t = open(d + "/s/bodies.txt").read(); open(d + "/s/bodies.txt", "w").write(t.replace('"region"', '"regien"')); assert check(Store(d + "/s")) == 1
        assert go_text('package x\nconst awsEip = `{"a":"` + "`" + `b"}`\n\nfunc AwsEipSchema() {}') == {"a": "`b"}
    print("selftest: all right")


def main(a):
    if a[:1] == ["plan"]: print(json.dumps(plan(a[1], int(a[2]) if len(a) > 2 else 20)))
    elif a[:1] == ["official"]: official(a[1], a[2]).save(a[3])
    elif a[:1] == ["public"]: public(a[1], a[2]).save(a[3])
    elif a[:1] == ["whole"]:
        for x in publics(Store(a[1]), a[2], a[3:]): print("%s: %d types, %d files changed, %d types changed, %d new bodies" % x, flush=True)
    elif a[:1] == ["same"]:
        load = lambda f: Store(f.split("@")[0]).one(f.split("@")[1]) if "@" in f else One.load(f)
        x, y = load(a[1]), load(a[2]); d = same(x, y)
        for p in d[:200]: print("%s\t%s: %s\t%s: %s" % (p[0], x.way, p[1], y.way, p[2]))
        print("%s: %d types, %d differences" % (x.version, sum(len(t) for t in x.things.values()), len(d))); return 1 if d else 0
    elif a[:1] == ["add"]:
        folder, files = a[1], a[2:]; second = {}
        if "--second" in files:
            i = files.index("--second"); d = files[i + 1]; files = files[:i]
            second = {f.split(".json")[0]: os.path.join(d, f) for f in os.listdir(d)}
        s = Store(folder)
        for x in sorted((One.load(f) for f in files), key=lambda o: number(o.version)):
            p = second.get(x.version); print(x.version, "changed types: %d, new bodies: %d" % s.add(x, One.load(p) if p else None), s.sources[-1][3])
    elif a[:1] == ["second"]:
        s = Store(a[1]); bad = 0
        for row in s.sources:
            p = os.path.join(a[2], row[0] + ".json.gz")
            if row[3] == "agree" or not os.path.exists(p): continue
            d = same(s.one(row[0]), One.load(p)); row[3] = "one way" if d else "agree"; bad += len(d); print(row[0], row[3], d[:3])
        with open(os.path.join(a[1], "sources.txt"), "w", encoding="utf-8", newline="\n") as f: f.write("".join("\t".join(r) + "\n" for r in s.sources))
        return 1 if bad else 0
    elif a[:1] == ["check"]: return 1 if check(Store(a[1]), a[2] if len(a) > 2 else None) else 0
    elif a[:1] == ["get"]: json.dump(get(Store(a[1]), a[2]), sys.stdout, separators=(",", ":"))
    elif a[:1] == ["history"]:
        for h in history(Store(a[1]), a[2]): print("\t".join(h))
    elif a[:1] == ["selftest"]: selftest()
    else: print(__doc__); return 2
    return 0


if __name__ == "__main__": sys.exit(main(sys.argv[1:]))
