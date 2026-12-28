#!/usr/bin/env python3
"""Plays the part of tofu, so that compare.py and upgrade.py can be tried on a computer without it. It knows a handful of names and nothing else.
Set in the environment: STAND_IN=lazy (answers nothing), STAND_IN=strict (one error too few), STAND_IN=blind (calls everything that version 6 refuses valid),
STAND_IN=keen (version 6 also refuses "tags")."""
import json, os, re, sys
what, mood = sys.argv[1], os.environ.get("STAND_IN", "")
tf = sorted(f for f in os.listdir(".") if f.endswith(".tf"))
if what == "get":
    m = [{"Key": "", "Source": "", "Dir": "."}]
    for f in tf:
        for n, s in re.findall(r'(?m)^module "(\w+)" \{\s*source\s*=\s*"(\.[^"]*)"', open(f).read()): m.append({"Key": n, "Source": s, "Dir": os.path.normpath(s)})
    os.makedirs(".terraform/modules", exist_ok=True); json.dump({"Modules": m}, open(".terraform/modules/modules.json", "w"))
elif what == "init":
    if os.path.exists("broken-init"): print("Error: this one cannot be prepared", file=sys.stderr); sys.exit(1)
    rules = [r for f in sorted(tf, key=lambda f: "override" in f) for r in re.findall(r'version\s*=\s*"([^"]+)"', open(f).read())]
    v = rules[-1] if re.fullmatch(r"\d+\.\d+\.\d+", rules[-1]) else "5.100.0" if "5" in rules[-1] else "6.75.0"
    open(".terraform.lock.hcl", "w").write('provider "registry.opentofu.org/hashicorp/aws" {\n  version = "%s"\n}\n' % v)
elif what == "validate":
    if mood == "lazy": print("Killed"); sys.exit(137)
    six = 'version = "6' in open(".terraform.lock.hcl").read(); out, broken = [], set()
    known = json.load(open(".terraform/modules/modules.json"))["Modules"]
    for d in known:
        for f in sorted(x for x in os.listdir(d["Dir"]) if x.endswith(".tf")):
            p = os.path.normpath(os.path.join(d["Dir"], f)); kind = ""
            for i, l in enumerate(open(p).read().split("\n"), 1):
                m = re.match(r'resource "(\w+)" "(\w+)"', l)
                if m or re.match(r"\w", l): kind = m[1] if m else ""
                def bad(s, t): out.append({"severity": "error", "summary": s, "detail": t, "range": {"filename": p, "start": {"line": i, "column": 1, "byte": 0}, "end": {"line": i, "column": 2, "byte": 1}}})
                if m and kind not in ("aws_eip", "aws_instance", "aws_api_gateway_deployment"): bad("Invalid resource type", "The provider does not support resource type %s." % kind); kind = ""
                if six and mood != "blind" and (kind == "aws_eip" and re.match(r"\s*vpc\s*=", l) or kind == "aws_instance" and re.match(r"\s*cpu_core_count\s*=", l) or re.match(r"\s*stage_name\s*=", l) and kind == "aws_api_gateway_deployment"): bad("Unsupported argument", "An argument is not expected here."); broken.add(kind)
                if six and mood == "keen" and re.match(r"  tags\s*=", l): bad("Unsupported argument", "An argument named tags is not expected here.")
                m = re.match(r"\s*(\w+)\s*=", l)
                if kind and m and not l.startswith(" " * 4) and m[1] not in ("domain", "vpc", "tags", "ami", "instance_type", "cpu_core_count", "rest_api_id", "stage_name", "value", "count"): bad("Unsupported argument", "An argument named %s is not expected here." % m[1])
                if six and mood != "blind" and "invoke_url" in l and "aws_api_gateway_deployment" not in broken: bad("Unsupported attribute", "This object has no attribute invoke_url.")
    if any("stops_all" in d["detail"] for d in out): out = [d for d in out if "stops_all" in d["detail"]]  # an error that hides all others
    if mood == "strict": out = out[1:]
    print(json.dumps({"format_version": "1.0", "valid": not out, "error_count": len(out), "warning_count": 0, "diagnostics": out})); sys.exit(1 if out else 0)
