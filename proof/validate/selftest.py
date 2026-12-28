#!/usr/bin/env python3
"""Tries compare.py and upgrade.py without network and without tofu: stand_in.py answers, invented projects are the public ones.
   selftest.py TFBLINK PROOF LISTS       Looks above all for a failure that hides: a lazy official check must never look like agreement."""
import json, os, re, subprocess, sys, tempfile
here = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, here)
from official import awake, end_of, pin, siblings
tool, proof, lists = map(os.path.abspath, sys.argv[1:4])
RULE = 'terraform {\n  required_providers {\n    aws = {\n      source  = "hashicorp/aws"\n      version = "~> %s"\n    }\n  }\n}\n'
PROJECTS = {
    "invented/calm": {"main.tf": RULE % "6.0" + 'resource "aws_eip" "a" {\n  domain = "vpc"\n}\nresource "aws_instance" "b" {\n  ami           = "x"\n  instance_type = "t3.micro"\n}\nmodule "net" {\n  source = "./net"\n}\n',
                      "net/net.tf": 'resource "aws_eip" "n" {\n  domain = "vpc"\n}\n', "examples/old/main.tf": 'resource "aws_eip" "old" {\n  vpc = true\n}\n'},
    "invented/five": {"main.tf": RULE % "5.0" + 'module "net" {\n  source = "./net"\n}\nresource "aws_api_gateway_deployment" "d" {\n  rest_api_id = "x"\n  stage_name  = "a"\n}\noutput "url" {\n  value = aws_api_gateway_deployment.d.invoke_url\n}\n',
                      "net/net.tf": 'resource "aws_eip" "n" {\n  vpc = true\n}\n', "unused/x.tf": 'resource "aws_eip" "old" {\n  vpc = true\n}\n'},
    "invented/wrong": {"main.tf": RULE % "5.0" + 'resource "aws_instance" "w" {\n  ami           = "x"\n  instance_type = "t3.micro"\n  stops_all     = 1\n}\nresource "aws_eip" "a" {\n  vpc = true\n}\nresource "aws_eip" "b" {\n  tags = {}\n}\n'},
    "invented/hidden": {"main.tf": RULE % "5.0" + 'resource "aws_api_gateway_deployment" "d" {\n  rest_api_id = "x"\n  stops_all   = 1\n}\noutput "url" {\n  value = aws_api_gateway_deployment.d.invoke_url\n}\n'},
    "invented/unready": {"main.tf": RULE % "5.0" + 'resource "aws_eip" "a" {\n  vpc = true\n}\n', "broken-init": ""},
}
fails = 0


def expect(name, text, *want):
    global fails
    for w in want:
        if not re.search(w, text): fails += 1; print("BAD  %s: %r is missing in\n%s" % (name, w, text))
    print("ok  " if all(re.search(w, text) for w in want) else "BAD ", name)


with tempfile.TemporaryDirectory() as d:
    env = dict(os.environ, TOFU=os.path.join(here, "stand_in.py"), GIT_CONFIG_COUNT="1", GIT_CONFIG_KEY_0="url.%s/hub/.insteadOf" % d, GIT_CONFIG_VALUE_0="https://github.com/")
    commit = {}
    for name, files in PROJECTS.items():
        r = os.path.join(d, "hub", name + ".git"); git = lambda *a: subprocess.run(["git", "-C", r, "-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"] + list(a), check=True, stdout=subprocess.PIPE).stdout.decode().strip()
        for f, t in files.items(): os.makedirs(os.path.dirname(os.path.join(r, f)), exist_ok=True); open(os.path.join(r, f), "w").write(t)
        git("init", "-q"); git("add", "-A"); git("commit", "-qm", "x"); commit[name] = git("rev-parse", "HEAD")
    def write(f, *names): open(os.path.join(d, f), "w").write("# a comment\n" + "".join("%s %s\n" % (n, commit[n]) for n in names)); return os.path.join(d, f)
    os.makedirs(d + "/odd/01"); open(d + "/odd/01/main.tf", "w").write(RULE % "6.0" + 'resource "aws_eip" "a" {\n  domain = "vpc"\n}\n')
    runs = 0
    def compare(mood, file, odd=d + "/odd"):
        global runs; runs += 1
        r = subprocess.run([sys.executable, here + "/compare.py", tool, proof, lists, "%s/w%d" % (d, runs), "6.75.0", "4", "3", file, odd], env=dict(env, STAND_IN=mood), stdout=subprocess.PIPE, stderr=subprocess.STDOUT); return "code %d\n" % r.returncode + r.stdout.decode()
    def upgrade(mood, *names):
        global runs; runs += 1
        r = subprocess.run([sys.executable, here + "/upgrade.py", tool, "%s/w%d" % (d, runs), "6.75.0", "3", "1", write("u.txt", *names), d + "/out.json"], env=dict(env, STAND_IN=mood), stdout=subprocess.PIPE, stderr=subprocess.STDOUT); return "code %d\n" % r.returncode + r.stdout.decode()
    calm = write("m.txt", "invented/calm")
    # the broken example folder is not called: neither a false alarm nor an agreement
    expect("both agree", compare("", calm), "code 0", r"RESULT ok; compared 2 of 2", r"FALSE ALARMS: 0", r"together +[1-4] ")
    expect("an official check that dies is no agreement", compare("lazy", calm), "code 1", r"RESULT bad: .*could not be compared", r"compared 0 of 2")
    expect("a project that cannot be prepared is named", compare("", write("n.txt", "invented/calm", "invented/unready")), "code 1", r"NOT COMPARED: 1\n  invented/unready: tofu init failed: Error: this one", r"1 of 3 projects")
    expect("a break that the official check does not know is a false alarm", compare("blind", write("f.txt", "invented/five")), "code 1", r"FALSE ALARMS: 3\n  invented/five main.tf:14", "RESULT bad: 3 false alarms")
    expect("before and after an update", upgrade("", "invented/five"), "code 0", r"places that both name: 3 in 1 projects \(2 of them in the first", r"only we: 0; only the official check: 0 names", "RESULT ok; 1 projects compared", r"measured 1 times")
    expect("an error from before that hides a place is taken out", upgrade("", "invented/wrong"), "code 0", r"both name: 1 in 1 projects \(0 of them in the first .* 0 after its .* 1 after errors from before", "names 1 places in 1 projects, we name 1", "RESULT ok")
    expect("a name that only the official check knows, hidden behind an error from before", upgrade("keen", "invented/wrong"), "code 1", r"MISSED NAMES: main.tf:18", "RESULT bad: 1 names that we miss")
    expect("a block that an open place reads from stays, only its wrong line goes", upgrade("", "invented/hidden"), "code 0", r"both name: 1 in 1 projects .* 1 after errors from before", "RESULT ok")
    expect("the official check says less than we", upgrade("strict", "invented/five"), "code 1", r"RESULT bad: \d places that only we name")
    expect("an official check that dies", upgrade("lazy", "invented/five"), "code 1", "RESULT bad: nothing was compared", "gave no answer")
    # the override file keeps the names of a module's providers
    os.makedirs(d + "/p"); open(d + "/p/v.tf", "w").write('terraform {\n  required_providers {\n    aws = {\n      source = "hashicorp/aws"\n      version = "~> 5.0"\n      configuration_aliases = [ aws.a,\n aws.b ]\n    }\n  }\n}\n')
    pin(d + "/p", "6.75.0"); expect("aliases stay", open(d + "/p/zz_pin_override.tf").read(), r'version = "6.75.0"', r"configuration_aliases = \[ aws.a,\n aws.b \]")
    from official import clear
    os.makedirs(d + "/c/m"); open(d + "/c/a.tf", "w").write('module "m" {\n  source = "./m"\n  e      = "x"\n}\nresource "aws_a" "d" {\n  depends_on = [\n    aws_b.gone,\n  ]\n}\noutput "u" {\n  value = aws_a.d.wrong\n}\n')
    open(d + "/c/m/v.tf", "w").write('variable "e" {\n  validation {\n    condition = false\n  }\n}\n')
    assert clear(d + "/c", [{"file": "a.tf", "line": 7, "summary": "Reference to undeclared resource", "detail": ""}, {"file": "a.tf", "line": 1, "summary": "Invalid value for variable", "detail": "This was checked by the validation rule at m/v.tf:2,3-13."}], {("a.tf", 11)}) == 2
    assert open(d + "/c/a.tf").read().split("\n")[4:9] == ['resource "aws_a" "d" {', "  depends_on = [", "", "  ]", "}"] and "validation" not in open(d + "/c/m/v.tf").read() and "module" in open(d + "/c/a.tf").read()
    l = 'a = {\n  b = "}"\n}\nc = <<-EOT\n  }}\n  EOT\nd = 1'.split("\n"); assert [end_of(l, i) for i in (0, 3, 6)] == [2, 5, 6]
    os.makedirs(d + "/s"); text = 'resource "a" "b" {\n  x {\n    y = 1\n  }\n  dynamic "x" {\n    for_each = q\n    content {\n      k {\n      }\n      k {\n        wrong = 1\n      }\n    }\n  }\n  z = aws_a.b[*].wrong\n}\nmodule "m" {\n  source = "./m"\n  count  = 2\n}\noutput "o" {\n  value = var.a ? module.m[0].wrong : null\n}\n'
    open(d + "/s/a.tf", "w").write(text); l = text.split("\n"); assert siblings(l, 10) == [(1, 3), (7, 8)], siblings(l, 10)
    assert awake(d + "/s", "a.tf", 10) and open(d + "/s/a.tf").read().split("\n")[1:4] == [""] * 3 and "wrong = 1" in open(d + "/s/a.tf").read()
    assert not awake(d + "/s", "a.tf", 14) and not awake(d + "/s", "a.tf", 21)  # a name behind [*] or a module with "count" may never be read: no proof
print("%d faults" % fails); sys.exit(1 if fails else 0)
