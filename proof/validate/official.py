"""The official check (OpenTofu), asked in a way that cannot hide a failure. Used by compare.py and upgrade.py.

Every question has a time limit of its own. An answer that is no answer (no JSON, a crash, no time left) is never read as "wrong" or "right":
it raises NoAnswer with a reason, and the caller has to count it as not compared.
"""
import collections, json, os, re, subprocess, time

TOFU = os.environ.get("TOFU", "tofu")
PIN = "zz_pin_override.tf"
# What the lists can know. Every other error of the official check is about values, files or rules that stand in no list.
NAMES = re.compile(
    r"Unsupported (argument|block type|attribute)|Missing (required argument|\S+ block)|Invalid (resource type|data source|ephemeral resource)|"
    r"(Insufficient|Too many) \S+ blocks|Duplicate \S+ block|Reference to undeclared|Incorrect attribute value type|Call to unknown function|"
    r"(Not enough|Too many) function arguments|Invalid value for (input variable|module argument)|No declaration")


class NoAnswer(Exception):
    pass


def norm(path, root):
    """A path as seen from the project folder, the same for both sides."""
    folder, name = os.path.split(os.path.normpath(os.path.join(root, path)))
    return os.path.relpath(os.path.join(os.path.realpath(folder), name), os.path.realpath(root))


class Official:
    def __init__(self, work):
        self.cache = os.path.abspath(os.path.join(work, "plugins")); os.makedirs(self.cache, exist_ok=True)
        self.cli = os.path.join(os.path.abspath(work), "none.tfrc"); open(self.cli, "w").close()
        self.answers = 0; self.seconds = 0.0

    def run(self, args, root, limit, cache=True):
        env = {k: v for k, v in os.environ.items() if not k.startswith(("TF_", "AWS_", "GITHUB_TOKEN", "ACTIONS_"))}
        env.update(TF_IN_AUTOMATION="1", TF_INPUT="0", CHECKPOINT_DISABLE="1", TF_CLI_CONFIG_FILE=self.cli, GIT_TERMINAL_PROMPT="0")
        if cache: env.update(TF_PLUGIN_CACHE_DIR=self.cache, TF_PLUGIN_CACHE_MAY_BREAK_DEPENDENCY_LOCK_FILE="1")
        began = time.monotonic()
        try: r = subprocess.run([TOFU] + args, cwd=root, env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=limit)
        except subprocess.TimeoutExpired: raise NoAnswer("tofu %s: no answer after %d s" % (args[0], limit))
        self.took = time.monotonic() - began; self.seconds += self.took
        return r

    def must(self, args, root, limit, cache=True):
        r = self.run(args, root, limit, cache)
        if r.returncode:
            text = " ".join(re.sub(r"\x1b\[[0-9;]*m|[│╷╵]", "", (r.stderr or r.stdout).decode("utf-8", "replace")).split())
            raise NoAnswer("tofu %s failed: %s" % (args[0], text[:400]))
        return self.took

    def modules(self, root):
        """Gets the modules that the code calls, without any provider."""
        return self.must(["get", "-no-color"], root, 180)

    def init(self, root, cache=True):
        lock = os.path.join(root, ".terraform.lock.hcl")
        if os.path.exists(lock): os.remove(lock)
        took = self.must(["init", "-backend=false", "-input=false", "-no-color"], root, 420, cache)
        return took, version(root)

    def validate(self, root):
        """All errors, each as a dict with file, line, summary, detail. An empty list means that the official check calls the code valid."""
        r = self.run(["validate", "-json", "-no-color"], root, 240)
        try: o = json.loads(r.stdout)
        except ValueError: raise NoAnswer("tofu validate gave no answer (code %d): %s" % (r.returncode, r.stderr.decode("utf-8", "replace")[:300]))
        errors = []
        for d in o.get("diagnostics") or []:
            if d.get("severity") != "error": continue
            x = d.get("range") or {}
            errors.append({"file": norm(x["filename"], root) if x.get("filename") else "", "line": (x.get("start") or {}).get("line", 0), "column": (x.get("start") or {}).get("column", 1),
                           "summary": d.get("summary", ""), "detail": " ".join(d.get("detail", "").split()), "address": d.get("address", "")})
        if not isinstance(o.get("valid"), bool) or o["valid"] != (not errors): raise NoAnswer("tofu validate contradicts itself: valid %r, %d errors" % (o.get("valid"), len(errors)))
        for e in errors:
            # a provider that does not start or a file that is not there says nothing about the code
            if re.search(r"Failed to (load plugin|obtain provider)|Could not load the schema|Module not installed|Missing required provider|Inconsistent dependency lock|Required plugins are not", e["summary"] + " " + e["detail"][:200]):
                raise NoAnswer("tofu validate could not work: %s: %s" % (e["summary"], e["detail"][:200]))
        self.answers += 1
        return errors


def version(root):
    lock = os.path.join(root, ".terraform.lock.hcl")
    m = re.search(r'provider "[^"]*/hashicorp/aws" \{\s*version\s*=\s*"([^"]+)"', open(lock, encoding="utf-8").read()) if os.path.exists(lock) else None
    if not m: raise NoAnswer("the AWS provider is not used")
    return m[1]


def folders(root):
    """The folders that the official check looks at: the project folder and what it calls. folder -> key ("" is the project folder, "a.b" a module)
    and the keys of modules that come from others."""
    file = os.path.join(root, ".terraform", "modules", "modules.json"); out, foreign = {".": [""]}, {}
    for m in json.load(open(file, encoding="utf-8")).get("Modules", []) if os.path.exists(file) else []:
        if not m["Key"]: continue
        d = norm(m["Dir"], root); out.setdefault(d, []).append(m["Key"])
        if ".terraform" in d.split(os.sep): foreign[d] = m["Key"]
    return out, foreign


def code(folder):
    return sorted(f for f in os.listdir(folder) if f.endswith((".tf", ".tofu")) and os.path.isfile(os.path.join(folder, f)))


def pin(root, want):
    """Changes the version rule by an override file in every folder that has one. The code itself stays as it is. Gives the number of folders."""
    n = 0
    for d in folders(root)[0]:
        folder, found, extra = os.path.join(root, d), None, ""
        if not os.path.isdir(folder): continue
        for f in code(folder):
            text = open(os.path.join(folder, f), encoding="utf-8", errors="replace").read()
            for m in re.finditer(r'(?m)^\s*"?(\w+)"?\s*[=:]\s*\{((?:[^{}]|\{[^{}]*\})*?source\s*=\s*"(?:registry\.\w+\.\w+/)?hashicorp/aws"(?:[^{}]|\{[^{}]*\})*)\}', text):
                found = m[1]; a = re.search(r"configuration_aliases\s*=\s*\[[^\]]*\]", m[2])
                if a: extra = "      " + a[0] + "\n"
            # the old form without a source: aws = "~> 5.0", and a rule without a source
            if not found and re.search(r"required_providers\s*\{[^}]*\baws\s*=", text): found = "aws"
        if found or d == ".":
            with open(os.path.join(folder, PIN if found else PIN.replace("_override", "")), "w") as o:
                o.write('terraform {\n  required_providers {\n    %s = {\n      source  = "hashicorp/aws"\n      version = "%s"\n%s    }\n  }\n}\n' % (found or "aws", want, extra))
            n += 1
    return n


def fetch(name, commit, folder):
    """One commit of a public project, nothing else."""
    if not re.fullmatch(r"[\w.-]+/[\w.-]+", name) or not re.fullmatch(r"[0-9a-f]{40}", commit): raise SystemExit("bad line: %s %s" % (name, commit))
    os.makedirs(folder)
    env = dict(os.environ, GIT_TERMINAL_PROMPT="0", GIT_LFS_SKIP_SMUDGE="1")
    for c in (["git", "init", "-q"], ["git", "fetch", "-q", "--depth", "1", "https://github.com/%s.git" % name, commit], ["git", "checkout", "-q", "FETCH_HEAD"]):
        try: r = subprocess.run(c, cwd=folder, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=240)
        except subprocess.TimeoutExpired: raise NoAnswer("%s: no answer after 240 s" % " ".join(c[:2]))
        if r.returncode: raise NoAnswer("%s failed: %s" % (" ".join(c[:2]), r.stderr.decode("utf-8", "replace")[-200:].strip()))


def ask(tool, args, root):
    """Our own answer as JSON, and the seconds. A crash or a refusal is no answer."""
    began = time.monotonic()
    r = subprocess.run([tool] + args + ["--format", "json", "--all"], cwd=root, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=120)
    took = time.monotonic() - began
    try: o = json.loads(r.stdout)
    except ValueError: raise NoAnswer("tfblink gave no answer (code %d): %s" % (r.returncode, r.stderr.decode("utf-8", "replace")[:300]))
    if "error" in o: raise NoAnswer("tfblink: %s" % o["error"])
    return o, took


def ours(answer, root, where, level="breaks"):
    """Our places of one level in the folders that the official check has looked at."""
    out = []
    for p in answer["places"]:
        if p["level"] != level: continue
        file = norm(p["file"], root)
        if (os.path.dirname(file) or ".") in where: out.append(dict(p, file=file))
    return out


def show(e):
    return "%s:%s %s: %s" % (e["file"] or "?", e["line"], e["summary"], e["detail"][:170])


def lines(path):
    return open(path, encoding="utf-8", errors="replace").read().split("\n")


def end_of(l, i):
    """The last line of the argument or block that begins in line i (counted from 0): brackets, texts, comments and heredocs are followed."""
    depth, doc, k = 0, None, i
    while k < len(l):
        t = l[k]
        if doc:
            if t.strip() == doc: doc = None
            if not doc and depth <= 0: return k
            k += 1; continue
        quoted, j = False, 0
        while j < len(t):
            c = t[j]
            if quoted:
                if c == "\\": j += 1
                elif c == '"': quoted = False
            elif c == '"': quoted = True
            elif c == "#" or t.startswith("//", j): break
            elif c in "{[(": depth += 1
            elif c in "}])": depth -= 1
            elif t.startswith("<<", j):
                m = re.match(r"<<-?(\w+)\s*$", t[j:])
                if m: doc = m[1]; break
            j += 1
        if depth <= 0 and not doc: return k
        k += 1
    return len(l) - 1


def block_of(l, i):
    """First and last line of the outermost block around line i."""
    a = i
    while a > 0 and not re.match(r"[A-Za-z\"]", l[a]): a -= 1
    return a, max(i, end_of(l, a))


def by_file(errors):
    o = collections.defaultdict(list)
    for e in errors: o[e["file"]].append(e)
    return o


def clear(root, errors, open_places):
    """Empties lines with names that do not exist, and whole blocks with other errors, but no block in which one of our places is still open or from which it reads: there only the line itself.
    Gives the number."""
    n = 0; keep = set()  # the blocks that open places read from, as (kind, type, name)
    for file, line in open_places:
        for data, t, name in re.findall(r"\b(data\.)?(aws_\w+)\.(\w+)", lines(os.path.join(root, file))[line - 1]): keep.add(("data" if data else "resource", t, name))
    head = lambda text: (re.match(r'\s*(resource|data)\s+"?([\w-]+)"?\s+"?([\w-]+)"?', text) or re.match("()()()", "")).groups()
    # an error without a place: things that depend on each other in a circle. The first one that is not needed goes
    for e in [e for e in errors if e["summary"].startswith("Cycle")]:
        for data, t, name in re.findall(r"\b(data\.)?([a-z]\w+)\.([\w-]+)", e["summary"] + " " + e["detail"]):
            want_ = ("data" if data else "resource", t, name); at = [(f, i) for f in code(root) for i, x in enumerate(lines(os.path.join(root, f))) if head(x) == want_]
            if want_ not in keep and at: errors = errors + [{"file": at[0][0], "line": at[0][1] + 1}]; break
    # a value that a rule of the module refuses: the rule goes, not the call, else the module would not be looked at any more
    for m in [m for m in (re.search(r"validation rule at ([^\s:]+):(\d+)", e.get("detail", "")) for e in errors) if m and os.path.exists(os.path.join(root, m[1]))]:
        t = lines(os.path.join(root, m[1])); i = int(m[2]) - 1
        if re.match(r"\s*validation\s*\{", t[i]):
            b = end_of(t, i); t[i:b + 1] = [""] * (b + 1 - i); n += 1
            with open(os.path.join(root, m[1]), "w", encoding="utf-8") as f: f.write("\n".join(t))
    errors = [e for e in errors if "validation rule at" not in e.get("detail", "")]
    for file, l in by_file(errors).items():
        path = os.path.join(root, file)
        if not file or not os.path.exists(path): continue
        t = lines(path); had = list(t); ours_here = [line - 1 for f, line in open_places if f == file]
        for e in l:
            i = e["line"] - 1; a, b = block_of(had, i)
            called = re.match(r"module\s", had[a]) and any(os.path.dirname(f) != os.path.dirname(file) for f, _ in open_places)
            if any(a <= x <= b for x in ours_here) or head(had[a]) in keep or called or e.get("summary", "") in ("Unsupported argument", "Unsupported block type"): a, b = (i, end_of(had, i)) if re.match(r'\s*("?[\w-]+"?\s*=|\w+\s*\{|dynamic\s|(data\.)?[\w-]+\.[\w-]+(\.[\w-]+|\[[^\]]*\])*\s*,?\s*(#.*)?$)', had[i]) and i > a else (0, -1)
            if any(a <= x <= b for x in ours_here): continue
            if any(x.strip() for x in t[a:b + 1]): t[a:b + 1] = [""] * (b + 1 - a); n += 1
        with open(path, "w", encoding="utf-8") as f: f.write("\n".join(t))
    return n


def siblings(l, i):
    """The lines of blocks that stand before line i, inside of the same block and with the same name as one of the blocks around line i.
    The official check stops at the first of them whose "for_each" is not known yet and does not look at the later ones
    (hcldec/spec.go of OpenTofu's HCL: "If any block Body is unknown, then the entire block value must be unknown", then it returns)."""
    top = block_of(l, i); name = lambda x: (re.match(r'\s*(?:dynamic\s+)?"?([\w-]+)"?\s*\{', x) or [None, None])[1]; out = []; a, b = top
    while True:
        inner, k = [], a + 1
        while k < b:  # the blocks directly inside a..b
            if name(l[k]): e = end_of(l, k); inner.append((k, e)); k = e + 1
            else: k = end_of(l, k) + 1 if re.match(r"\s*[\w\"-]+\s*=", l[k]) else k + 1
        here = next(((x, y) for x, y in inner if x <= i <= y), None)
        if not here: return out
        out += [(x, y) for x, y in inner if y < here[0] and name(l[x]) == name(l[here[0]])]; a, b = here


def awake(root, file, i):
    """Makes the official check look at line i: takes earlier blocks of the same name out, and asks for the first member where the code asks for all
    of them or for one that is not known yet. The line keeps the name it asks for. Gives True when something changed."""
    p = os.path.join(root, file); t = lines(p); had = list(t)
    for a, b in siblings(had, i): t[a:b + 1] = [""] * (b + 1 - a)
    called = re.findall(r"\bmodule\.([\w-]+)", t[i])
    t[i] = re.sub(r"\b((?:data\.)?aws_\w+\.\w+)\[[^\]]*(?:\[[^\]]*\][^\]]*)*\]", r"\1[0]", t[i])
    if called:  # and an unknown condition keeps the errors of both sides for itself (hclsyntax/expression.go), so the outputs are asked for alone
        t[i] = re.sub(r"\b(module\.[\w-]+)\[[^\]]*\]", r"\1", t[i]); m = re.match(r"(\s*[\w-]+\s*=\s*)", t[i])
        if m and end_of(had, i) == i: t[i] = m[1] + "[" + ", ".join(re.findall(r"\bmodule\.[\w-]+\.\w+", t[i])) + "]"
    if t != had:
        with open(p, "w", encoding="utf-8") as f: f.write("\n".join(t))
    changed = t != had
    for f in code(os.path.dirname(p) or "."):  # a module that is there once is known, one that is there "count" times is not
        q = os.path.join(os.path.dirname(p), f); t = lines(q); had = list(t)
        for n, x in enumerate(had):
            m = re.match(r'module\s+"([\w-]+)"', x)
            if m and m[1] in called:
                for y in range(n + 1, end_of(had, n)):
                    if re.match(r"\s{1,4}(count|for_each)\s*=", had[y]): z = end_of(had, y); t[y:z + 1] = [""] * (z + 1 - y)
        if t != had:
            changed = True
            with open(q, "w", encoding="utf-8") as g: g.write("\n".join(t))
    return changed
