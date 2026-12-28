//! Several files and folders together: modules, override files, JSON, lock files, versions.
mod common;
use common::*;

const CHECK: &str = r#"{"do":"check"}"#;
fn all(files: &[(&str, &str)]) -> Vec<String> {
    let mut s = session(files);
    let mut l = places(&ask(&mut s, r#"{"do":"check","version":"1.0.0"}"#), "breaks");
    l.sort();
    l
}

#[test]
fn modules_know_each_other() {
    let child = ("sub/v.tf", "variable \"size\" { type = number }\nvariable \"name\" { default = \"x\" }\noutput \"id\" { value = var.size }");
    let call = |x: &str, y: &str| all(&[("main.tf", &format!("module \"m\" {{\n  source = \"./sub\"\n  {x}\n}}\noutput \"o\" {{ value = {y} }}")), child]);
    assert_eq!(call("size = 1", "module.m.id"), [""; 0]);
    assert_eq!(call("size = 1\n  nmae = 2", "1"), ["main.tf:4:3 no_input | The module `m` has no variable `nmae`. Did you mean `name`?"]);
    assert_eq!(call("", "1"), ["main.tf:1:1 missing_input | The module `m` needs a value for `size`."]);
    assert_eq!(call("size = [1]", "1"), ["main.tf:3:10 wrong_kind | `size` of `module.m` needs a number, but this is a list `[ ]`."]);
    assert_eq!(call("size = 1", "module.m.di"), ["main.tf:5:31 no_output | The module `m` has no output `di`."]);
    assert_eq!(call("size = 1\n  count = 2", "module.m[0].id"), [""; 0]);
    assert_eq!(call("size = 1\n  count = 2", "module.m[*].di").len(), 1);
    assert_eq!(call("size = 1\n  count = 2", "module.m.id").len(), 1);
    assert_eq!(call("size = 1", "try(module.m.di, 1)"), [""; 0]);
}
#[test]
fn unknown_modules_are_said_and_not_guessed() {
    let mut s = session(&[("main.tf", "module \"a\" {\n  source = \"somebody/thing/aws\"\n  x = 1\n}\nmodule \"b\" {\n  source = \"../b\"\n  y = 2\n}\noutput \"o\" { value = [module.a.q, module.b.r] }")]);
    let j = ask(&mut s, CHECK);
    assert_eq!(places(&j, "breaks"), [""; 0]);
    let codes: Vec<&str> = j.get("not_checked").unwrap().items().iter().map(|n| n.text_at("code")).collect();
    assert_eq!(codes, ["skip_folder", "skip_outside"]);
}
/// What `init` has put into `.terraform/modules` is used, but only the line of the call is reported.
#[test]
fn modules_from_init() {
    let files = [
        ("app/main.tf", "module \"net\" {\n  source = \"somebody/net/aws\"\n  wrong = 1\n}"),
        (
            "app/.terraform/modules/modules.json",
            r#"{"Modules":[{"Key":"","Source":"","Dir":"."},{"Key":"net","Source":"registry.terraform.io/somebody/net/aws","Version":"1.0.0","Dir":".terraform/modules/net"}]}"#,
        ),
        ("app/.terraform/modules/net/main.tf", "resource \"aws_gate\" \"g\" {\n  old_name = \"x\"\n  rule { port = 1 }\n}"),
        ("app/.terraform/providers/x/y.tf", "this is not read ((("),
    ];
    assert_eq!(all(&files), ["app/main.tf:3:3 no_input | The module `net` has no variable `wrong`."]);
    let mut s = session(&files);
    let j = ask(&mut s, r#"{"do":"check","version":"3"}"#);
    let l = places(&j, "breaks");
    assert_eq!(l.len(), 2, "{l:#?}");
    assert!(l[0].contains("foreign_breaks") && l[0].contains("2 places"), "{l:#?}");
}
#[test]
fn override_files_replace_parts() {
    let base = ("main.tf", "resource \"aws_gate\" \"g\" {\n  wrong = 1\n  rule { bad = 1 }\n}\nlocals { a = 1 }");
    let over = ("x_override.tf", "resource \"aws_gate\" \"g\" {\n  rule { port = 1 }\n}\nlocals { a = 2 }");
    assert_eq!(all(&[base, over]), ["main.tf:2:3 no_argument | `wrong` is not an argument of `aws_gate.g`."]);
}
#[test]
fn a_tofu_file_replaces_the_tf_file() {
    let mut s = session(&[("a.tf", "output \"o\" { value = var.no }"), ("a.tofu", "output \"o\" { value = 1 }")]);
    let j = ask(&mut s, CHECK);
    assert_eq!(places(&j, "breaks"), [""; 0]);
    assert_eq!(j.get("not_checked").unwrap().items()[0].text_at("code"), "skip_replaced");
}
#[test]
fn json_files() {
    let good = r#"{"//": "a comment", "variable": {"v": {"type": "map(string)", "default": {}}},
      "resource": {"aws_gate": {"g": {"name": "${var.v[\"a\"]}", "rule": [{"port": 1}, {"port": "${length(var.v)}"}], "single": {"x": "y"},
        "lifecycle": {"ignore_changes": ["name"]}, "depends_on": ["aws_net.n"]}}, "aws_net": {"n": [{"name": "x", "tags": {"a": "b"}}]}},
      "output": {"o": {"value": "${aws_gate.g.rule[0].port}"}}, "locals": {"l": ["a", 1, null, true]}}"#;
    assert_eq!(all(&[("main.tf.json", good)]), [""; 0]);
    let bad = r#"{"resource": {"aws_gate": {"g": {"nam": 1, "rule": [{"port": "x", "deep": {"y": 1}}]}}}, "output": {"o": {"value": "${aws_gate.g.rool}"}}}"#;
    let codes: Vec<String> = all(&[("main.tf.json", bad)]).iter().map(|l| l.split(' ').nth(1).unwrap().to_string()).collect();
    assert_eq!(codes, ["no_attribute", "no_argument", "not_a_number", "no_argument"]);
    assert!(all(&[("main.tf.json", "{\"a\": ")])[0].contains("bad_json"));
}
#[test]
fn the_version_comes_from_lock_rules_or_person() {
    let lock = |v: &str| format!("provider \"registry.opentofu.org/hashicorp/aws\" {{\n  version     = \"{v}\"\n  constraints = \">= 1.0\"\n}}\n");
    let main = "terraform {\n  required_providers {\n    aws = {\n      source  = \"hashicorp/aws\"\n      version = \"< 3.0\"\n    }\n  }\n}\nresource \"aws_net\" \"n\" { name = \"x\" }";
    let version = |files: &[(&str, &str)], q: &str| {
        let j = ask(&mut session(files), q);
        let r = &j.get("roots").unwrap().items()[0];
        (r.text_at("version").to_string(), r.text_at("how").to_string(), count(&j, "names_checked"))
    };
    let (l1, l9) = (lock("1.0.0"), lock("9.1.0"));
    assert_eq!(version(&[("main.tf", main), (".terraform.lock.hcl", &l1)], CHECK).0, "1.0.0");
    let (v, how, _) = version(&[("main.tf", main)], CHECK);
    assert_eq!((v.as_str(), how.contains("< 3.0")), ("2.0.0", true));
    assert_eq!(version(&[("main.tf", main)], r#"{"do":"check","version":"3"}"#).0, "3.0.0");
    assert_eq!(version(&[("main.tf", "locals {}")], CHECK).0, "3.0.0");
    // No list for this version: said, and nothing of the provider is checked.
    let mut s = session(&[("main.tf", main), (".terraform.lock.hcl", &l9)]);
    let j = ask(&mut s, CHECK);
    let n = &j.get("not_checked").unwrap().items()[0];
    assert_eq!((n.text_at("code"), n.number_at("names")), ("skip_no_list", 2.0));
    assert!(n.text_at("text").contains("9.1.0") && n.text_at("text").contains("3.0.0"));
    assert_eq!(j.get("verdict").unwrap().text_at("code"), "nothing");
    assert_eq!(j.number_at("exit"), 2.0);
    // Rules that exclude each other.
    let j = ask(&mut session(&[("main.tf", &main.replace("< 3.0", "< 3.0, > 5"))]), CHECK);
    assert_eq!(places(&j, "look").len(), 1);
}
/// A module is checked with the version of the folder that calls it.
#[test]
fn a_called_module_takes_the_version_of_its_caller() {
    let sub = ("sub/m.tf", "resource \"aws_ancient\" \"a\" {}");
    let lock = "provider \"registry.terraform.io/hashicorp/aws\" { version = \"1.0.0\" }";
    let root = ("main.tf", "module \"m\" { source = \"./sub\" }");
    let j = ask(&mut session(&[sub, root, (".terraform.lock.hcl", lock)]), CHECK);
    assert_eq!(places(&j, "breaks"), [""; 0]);
    let j = ask(&mut session(&[sub, root]), CHECK);
    assert_eq!(
        places(&j, "breaks"),
        ["sub/m.tf:1:11 no_resource | There is no resource type `aws_ancient`. It is there in 2.0.0. In 3.0.0, the next version in these lists, it is gone. Use `aws_modern`."]
    );
}

/// Folders where another tool adds files, and files that another tool fills in.
#[test]
fn other_tools() {
    let code = ("live/main.tf", "resource \"aws_net\" \"n\" {\n  name     = var.written_later\n  provider = aws.later\n}");
    assert_eq!(all(&[code]).len(), 2);
    assert_eq!(all(&[code, ("live/terragrunt.hcl", "generate \"x\" {}")]), [""; 0]);
    // A template beside the code or one folder below; but a text that the code itself fills in is none.
    for t in ["live/providers.jinja", "live/terraform/providers.jinja", "live/x.tf.tmpl", "live/x.tf.j2"] {
        let j = ask(&mut session(&[code, (t, "{{ x }}")]), CHECK);
        assert!(places(&j, "breaks").is_empty() && j.get("not_checked").unwrap().items().iter().any(|n| n.text_at("code") == "skip_template"), "{t}");
    }
    // The same with paths from the start of the disk, as the command gets them.
    let j = ask(&mut session(&[(&format!("/w/{}", code.0), code.1), ("/w/live/terraform/providers.jinja", "{{ x }}")]), CHECK);
    assert!(places(&j, "breaks").is_empty(), "{:?}", places(&j, "breaks"));
    assert_eq!(all(&[code, ("live/user_data.sh.tmpl", "x"), ("live/hello.tftpl", "x")]).len(), 2);
    let j = ask(&mut session(&[("t/main.tf", "resource \"aws_net\" \"{{ name }}\" {\n  size = {{ size }}\n}")]), CHECK);
    assert_eq!((places(&j, "breaks").len(), places(&j, "look").len()), (0, 1));
}
/// The code names no version, so the newest list is only assumed: a name that no version ever had may be newer than the lists.
#[test]
fn names_that_may_be_newer() {
    let j = ask(
        &mut session(&[("main.tf", "resource \"aws_net\" \"n\" {\n  name = \"x\"\n  brand_new_thing = 1\n  sise = 2\n}\nresource \"aws_quantum\" \"q\" {}")]),
        CHECK,
    );
    assert_eq!(
        places(&j, "look"),
        [
            "main.tf:3:3 no_argument | `brand_new_thing` is not an argument of `aws_net.n`. These lists end with 3.0.0; a newer version may have it.",
            "main.tf:6:11 no_resource | There is no resource type `aws_quantum`. These lists end with 3.0.0; a newer version may have it."
        ]
    );
    assert_eq!(places(&j, "breaks").len(), 1);
}

/// Only the ending of the file name goes before the question "is this an override file?".
#[test]
fn names_of_override_files() {
    let net = |size: u32| format!("resource \"aws_net\" \"n\" {{\n  name = \"x\"\n  size = {size}\n}}");
    let twice = |name: &str| all(&[("main.tf", &net(1)), (name, &net(2))]).iter().any(|l| l.contains("declared_twice"));
    assert!(!twice("eu.west_override.tf") && !twice("override.tf"));
    assert!(twice("x_override.auto.tf") && twice("overrides.tf"));
}
/// A file that nobody could read may hold what seems to be missing, and the answer names it.
#[test]
fn files_that_could_not_be_read() {
    let mut s = session(&[("a/main.tf", "resource \"aws_net\" \"n\" { name = var.x }")]);
    s.not_read("a/variables.tf", "closed");
    s.not_read("a/shared", "link");
    let j = ask(&mut s, CHECK);
    assert_eq!(places(&j, "breaks"), [""; 0]);
    let codes: Vec<&str> = j.get("not_checked").unwrap().items().iter().map(|n| n.text_at("code")).collect();
    assert_eq!(codes, ["skip_elsewhere", "skip_closed", "skip_link"]);
    assert_eq!((count(&j, "names"), count(&j, "names_checked")), (3, 2));
    assert!(j.get("verdict").unwrap().text_at("checked").contains("some files could not be read"));
    // Nothing else is there: that is no empty folder.
    let mut s = session(&[]);
    s.not_read("a/main.tf", "large");
    assert_eq!(ask(&mut s, CHECK).get("error").unwrap().text_at("code"), "not_read");
}
/// Values keep their origin: through outputs, local values, loops and functions.
#[test]
fn values_that_travel() {
    let sub = "resource \"aws_gate\" \"g\" {\n  old_name = \"x\"\n  rule { port = 1 }\n}\ndata \"aws_area\" \"a\" { count = 2 }\noutput \"gate\" { value = aws_gate.g }\noutput \"id\" { value = aws_gate.g.id }";
    let main = "module \"m\" { source = \"./sub\" }\noutput \"a\" { value = module.m.gate.old_name }\noutput \"b\" { value = module.m.gate.nothing }\noutput \"c\" { value = module.m.id.x }\nlocals { g = module.m.gate }\noutput \"d\" { value = local.g.old_name }";
    let j = ask(&mut session(&[("main.tf", main), ("sub/m.tf", sub)]), r#"{"do":"check","version":"3.0.0"}"#);
    let l: Vec<String> = places(&j, "breaks").into_iter().filter(|l| l.starts_with("main")).collect();
    assert_eq!(l.len(), 4, "{l:#?}");
    assert!(l[0].contains("`module.m.gate` has no attribute `old_name`") && l[0].contains("Write `new_name`."), "{l:#?}");
    assert!(l[3].contains("`local.g` has no attribute `old_name`") && l[3].contains("Write `new_name`."), "{l:#?}");
    // Deprecated names, also behind a loop and a function.
    let code = "data \"aws_area\" \"two\" { count = 2 }\ndata \"aws_area\" \"each\" { for_each = {} }\ndata \"aws_area\" \"one\" {}\nlocals {\n  one = data.aws_area.one\n  a = local.one.name\n  b = [for r in data.aws_area.two : r.name]\n  c = values(data.aws_area.each)[*].name\n  d = element(data.aws_area.two, 0).name\n}";
    let j = ask(&mut session(&[("main.tf", code)]), r#"{"do":"check","version":"2.0.0"}"#);
    assert_eq!(places(&j, "old").len(), 4, "{:#?}", places(&j, "old"));
    // The loop may have no members, so a name that is gone is worth a look and no break.
    let code = "resource \"aws_gate\" \"g\" {\n  count = 0\n  must = \"x\"\n  rule { port = 1 }\n}\noutput \"o\" { value = [for g in aws_gate.g : g.old_name] }\noutput \"p\" { value = aws_gate.g[*].old_name }";
    let j = ask(&mut session(&[("main.tf", code)]), r#"{"do":"check","version":"3.0.0"}"#);
    assert_eq!((places(&j, "look").len(), places(&j, "breaks").len()), (2, 0));
    // Modules that call each other in a circle, and outputs that need each other.
    let round = |to: &str| format!("module \"m\" {{ source = \"../{to}\" }}\noutput \"o\" {{ value = module.m.o }}\nlocals {{ x = module.m.o.y.z }}");
    let j = ask(&mut session(&[("a/m.tf", &round("b")), ("b/m.tf", &round("a"))]), CHECK);
    assert_eq!(places(&j, "breaks"), [""; 0]);
}
/// What nobody can know is counted as not checked, so that 100 % means all.
#[test]
fn the_count_is_honest() {
    let codes = |code: &str| {
        let j = ask(&mut session(&[("main.tf", code)]), r#"{"do":"check","version":"1.0.0"}"#);
        let l: Vec<String> = j.get("not_checked").unwrap().items().iter().map(|n| format!("{} {}", n.text_at("code"), n.number_at("names"))).collect();
        (l, count(&j, "percent"), places(&j, "breaks").len())
    };
    assert_eq!(codes("variable \"x\" {}\nlocals { a = var.x.b.c }"), (vec!["skip_behind 2".to_string()], 33, 0));
    assert_eq!(codes("action \"aws_do\" \"x\" {\n  config { a = 1 }\n}\nmoved {\n  from = aws_net.a\n  to   = aws_net.b\n}").0, ["skip_block 4"]);
    // `import` is compared with the lists; that the resource is not written yet is allowed.
    assert_eq!(codes("import {\n  to = module.a[\"x\"].aws_net.b\n  id = \"x\"\n}"), (vec![], 100, 0));
    assert_eq!(codes("import {\n  to = aws_nett.b\n  id = \"x\"\n}").2, 1);
    // The words in `events` are no values.
    let (skips, _, wrong) = codes("resource \"aws_net\" \"n\" {\n  name = \"x\"\n  lifecycle {\n    action_trigger {\n      events  = [after_create]\n      actions = [action.aws_do.x]\n    }\n  }\n}");
    assert_eq!((skips, wrong), (vec!["skip_block 2".to_string()], 0));
}
