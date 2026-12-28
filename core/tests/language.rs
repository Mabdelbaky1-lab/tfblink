//! The language: what must be read without a word, and what must be reported.
mod common;
use common::*;

/// Everything here is correct, so nothing may be said.
#[test]
fn correct_code_stays_silent() {
    let code = r##"
terraform {
  required_version = ">= 1.5"
  required_providers { aws = { source = "hashicorp/aws", version = ">= 1.0" } }
}
/* a comment
   over lines */ // and another
provider "aws" { region = "x-1" }
provider "aws" {
  alias  = "west"
  region = "x-2"
}
variable "list" {
  type = map(object({ name = string, size = optional(number, 3), inner = optional(object({ a = string })) }))
  default = {}
  validation {
    condition     = length(var.list) < 10
    error_message = "Too many: ${length(var.list)}."
  }
}
variable "anything" {}
variable "short" { type = list }
locals {
  a      = { x = 1, "y" = 2, (var.anything) = 3 }
  b      = [for k, v in var.list : v.name if v.size > 1]
  c      = { for k, v in var.list : v.name => v... }
  d      = var.anything ? "yes" : "no"
  e      = !true || -1 < 2 && 3 % 2 == 1
  f      = local.a.x + 1e3 - 2.5
  g      = "a ${ var.anything } %{ if local.d == "yes" }b%{ else }c%{ endif } $${not} %%{not} \" \\ \u00e9 \n"
  h      = <<-EOT
    text "with" ${upper("quotes")} and { [ ( signs
      %{ for x in ["a"] ~}
      ${x}
      %{ endfor ~}
    EOTnot
    EOT
  i      = <<EOT
EOT
  j      = [
    1, 2,
    3,
  ]
  k      = try(local.a.nothing, var.list["a"].inner.a, null)
  l      = (
    var.anything
    == 1
  )
  m      = provider::other::thing(1)
  é_name = "accents"
}
data "aws_area" "here" {}
data "aws_area" "many" { count = 2 }
resource "aws_net" "one" {
  count    = var.anything ? 1 : 0
  provider = aws.west
  name     = "n"
  size     = "12"
  open     = "true"
  tags     = merge({ a = "b" }, local.a)
  zones    = data.aws_area.many[*].id
  lifecycle {
    ignore_changes        = [tags, tags["a"], size]
    create_before_destroy = true
  }
  depends_on = [data.aws_area.here]
  provisioner "local-exec" {
    when    = destroy
    command = "echo ${self.id}"
  }
}
resource "aws_net" "each" {
  for_each = var.list
  name     = each.value.name
  size     = each.value.size
}
resource "aws_gate" "g" {
  name = one(aws_net.one[*].id)
  dynamic "rule" {
    for_each = var.list
    iterator = it
    content {
      port  = it.value.size
      label = it.key
    }
  }
  listed = [{ ip = "1", port = 2 }]
  nested = [{ key = "k" }]
}
output "o" {
  value = {
    a = aws_net.one[0].parts[0].ip
    b = aws_net.one.*.id
    c = aws_net.each["x"].id
    d = [for n in aws_net.each : n.id]
    e = values(aws_net.each)[*].id
    f = aws_gate.g.rule[0].label
    g = tolist(aws_net.each["x"].unique)[0]
    h = aws_net.one[0].parts.0.port
  }
}
moved {
  from = aws_net.before
  to   = aws_net.one
}
removed {
  from = aws_net.gone
  lifecycle { destroy = false }
}
import {
  for_each = { a = "1" }
  to       = aws_net.each[each.key]
  id       = each.value
}
check "alive" {
  data "aws_area" "inside" {}
  assert {
    condition     = data.aws_area.inside.id != ""
    error_message = "No area."
  }
}
"##;
    let mut s = session(&[("main.tf", code)]);
    let j = ask(&mut s, r#"{"do":"check","version":"1.0.0"}"#);
    assert_eq!(j.get("places").unwrap().items().len(), 0, "{:#?}", (places(&j, "breaks"), places(&j, "look")));
    assert_eq!(j.number_at("exit"), 0.0);
}

/// Windows line ends and a byte order mark change nothing except the bytes.
#[test]
fn windows_files() {
    let code = "resource \"aws_net\" \"a\" {\n  name = <<EOT\nx\nEOT\n  sise = 1\n}\n";
    let unix = breaks(code);
    assert_eq!(unix, ["main.tf:5:3 no_argument | `sise` is not an argument of `aws_net.a`. Did you mean `size`?"]);
    assert_eq!(breaks(&code.replace('\n', "\r\n")), unix);
    assert_eq!(breaks(&format!("\u{feff}{code}")), unix);
}

#[test]
fn broken_files_say_where() {
    let one = |t: &str| breaks(t).first().cloned().unwrap_or_default().split(" |").next().unwrap().to_string();
    for (text, want) in [
        ("locals {\n  a = \"x\n}\n", "main.tf:2:9 line_break_in_text"),
        ("locals {\n  a = 1\n", "main.tf:1:8 brace_without_end"),
        ("locals {\n  a = [1 2]\n}", "main.tf:2:10 comma_expected"),
        ("locals {\n  a = f(1\n", "main.tf:2:8 round_without_end"),
        ("locals {\n  a = <<X\nabc\n}\n", "main.tf:2:7 heredoc_without_end"),
        ("locals {\n  a = 1 b = 2\n}", "main.tf:2:9 new_line_expected"),
        ("locals {\n  a =\n}", "main.tf:2:6 value_expected"),
        ("}", "main.tf:1:1 wrong_bracket"),
        ("a b c", "main.tf:1:6 equals_or_block_expected"),
        ("locals { a = \"%{ if x }\" }", "main.tf:1:16 bad_directive"),
        ("locals { a = \"%{ else }\" }", "main.tf:1:24 bad_directive"),
    ] {
        assert_eq!(one(text), want, "{text}");
    }
    let deep = format!("locals {{ a = {}1{} }}", "[".repeat(5000), "]".repeat(5000));
    assert!(one(&deep).ends_with("too_deep"));
    let deep = format!("locals {{ a = {}1 }}", "-".repeat(50000));
    assert!(one(&deep).ends_with("too_deep"));
}
/// After a fault nothing may be called missing: it could stand in the part that was not read.
#[test]
fn a_broken_file_silences_missing_names() {
    let mut s = session(&[("a.tf", "output \"o\" { value = [var.x, local.y, aws_net.z.id, module.m.o] }"), ("b.tf", "variable \"x\" {}\nlocals {")]);
    let j = ask(&mut s, r#"{"do":"check","version":"1.0.0"}"#);
    assert_eq!(places(&j, "breaks").len(), 1);
    assert!(j.get("not_checked").unwrap().items().iter().any(|n| n.text_at("code") == "skip_broken"));
}

/// One mistake for each sentence about the code. Left the code, right the sentence that must come, and no other one.
#[test]
fn every_mistake_has_its_sentence() {
    let net = |x: &str| format!("resource \"aws_net\" \"n\" {{\n  name = \"n\"\n  {x}\n}}\n");
    let gate = |x: &str| format!("resource \"aws_gate\" \"g\" {{\n  rule {{ port = 1 }}\n  {x}\n}}\n");
    let out = |x: &str| {
        format!("resource \"aws_net\" \"n\" {{ name = \"n\" }}\nresource \"aws_net\" \"c\" {{\n  count = 1\n  name = \"n\"\n}}\nresource \"aws_net\" \"e\" {{\n  for_each = {{}}\n  name = \"n\"\n}}\nresource \"aws_gate\" \"g\" {{\n  rule {{ port = 1 }}\n}}\noutput \"o\" {{ value = {x} }}\n")
    };
    for (code, want) in [
        ("resource \"aws_nett\" \"n\" {}".into(), "1:11 no_resource | There is no resource type `aws_nett`. Did you mean `aws_net`?"),
        (
            "resource \"aws_modern\" \"n\" {}".into(),
            "1:11 no_resource | There is no resource type `aws_modern`. The first version in the lists that has it is 3.0.0.",
        ),
        ("data \"aws_aera\" \"n\" {}".into(), "1:7 no_data |"),
        (net("sise = 1"), "3:3 no_argument | `sise` is not an argument of `aws_net.n`. Did you mean `size`?"),
        (net("size { }"), "3:3 needs_equals |"),
        (gate("rule = []"), "3:3 is_block |"),
        (net("id = \"x\""), "3:3 only_read |"),
        (net("size = \"big\""), "3:10 not_a_number | `size` of `aws_net.n` needs a number, and `\"big\"` is none."),
        (net("size = \"\""), "3:10 not_a_number |"),
        (net("open = \"yes\""), "3:10 not_yes_no |"),
        (net("size = true"), "3:10 wrong_kind | `size` of `aws_net.n` needs a number, but this is `true` or `false`."),
        (net("zones = \"a\""), "3:11 wrong_kind |"),
        (net("tags = [\"a\"]"), "3:10 wrong_kind |"),
        (net("name = \"again\""), "3:3 argument_twice |"),
        ("resource \"aws_net\" \"n\" {}".into(), "1:11 missing_argument | `name` is missing in `aws_net.n`."),
        ("resource \"aws_gate\" \"g\" {}".into(), "1:11 missing_block | The block `rule` is missing in `aws_gate.g`."),
        (gate("rule { port = 1 }\n  rule { port = 1 }"), "4:3 too_many_blocks |"),
        (gate("single {}\n  single {}"), "4:3 too_many_single |"),
        (gate("rule { prt = 1 }"), "3:3 missing_argument | `port` is missing in `aws_gate.g.rule`."),
        (gate("ruel { port = 1 }"), "3:3 no_block | `ruel` is not a block of `aws_gate.g`. Did you mean `rule`?"),
        (gate("listed = [{ ip = \"1\" }]"), "3:13 missing_key | `port` is missing in the object for `aws_gate.g.listed`."),
        (gate("nested = [{ note = \"1\" }]"), "3:13 missing_key |"),
        (gate("listed { prt = 1 }"), "3:12 no_argument |"),
        (out("aws_net.x.id"), "13:22 undeclared | `aws_net.x` is not declared in this module. Did you mean"),
        (out("aws_area.x.id"), "13:22 undeclared |"),
        (out("aws_net.n.nam"), "13:32 no_attribute | `aws_net.n` has no attribute `nam`. Did you mean `name`?"),
        (out("aws_net.c[0].nam"), "13:35 no_attribute |"),
        (out("aws_net.c[*].nam"), "13:35 no_attribute |"),
        (out("aws_net.c.name"), "13:22 needs_index_count |"),
        (out("aws_net.e.name"), "13:22 needs_index_each |"),
        (out("aws_net.n[0].name"), "13:22 index_without |"),
        (out("aws_net.n.parts.ip"), "13:38 list_needs_index |"),
        (out("aws_net.n.parts[0].pi"), "13:41 no_attribute |"),
        (out("aws_net.n.unique[0]"), "13:38 set_without_index |"),
        (out("aws_net.n.name.x"), "13:37 no_parts |"),
        (out("aws_gate.g.single[0].x"), "13:39 no_index_here |"),
        (out("aws_gate.g.rule[0].prt"), "13:41 no_attribute |"),
        (out("var.x"), "13:26 no_variable |"),
        (out("local.x"), "13:28 no_local |"),
        (out("module.x.y"), "13:29 no_module |"),
        (out("name"), "13:22 bare_word |"),
        (out("each.key"), "13:22 each_without |"),
        (out("count.index"), "13:22 count_without |"),
        (out("self.id"), "13:22 self_outside |"),
        ("locals {\n  a = { x = 1 }\n  b = local.a.y\n}".into(), "3:15 no_attribute | `local.a` has no attribute `y`."),
        (
            "variable \"v\" { type = object({ size = number }) }\nlocals { b = var.v.sise }".into(),
            "2:20 no_attribute | `var.v` has no attribute `sise`. Did you mean `size`?",
        ),
        ("variable \"v\" { type = strin }".into(), "1:23 bad_type |"),
        ("variable \"v\" {\n  type = number\n  default = \"x\"\n}".into(), "3:13 not_a_number |"),
        ("variable \"v\" {}\nvariable \"v\" {}".into(), "2:11 declared_twice | The variable `v` is declared twice; the first one stands in `main.tf:1`."),
        ("resource \"aws_net\" { name = \"x\" }".into(), "1:1 labels |"),
        (net("provider = aws.west"), "3:14 no_alias |"),
        (net("lifecycle { ignore_changes = [tgas] }"), "3:33 no_attribute |"),
    ] {
        let got = breaks(&code);
        assert!(got.iter().any(|g| g.contains(want)), "\n{code}\nwanted: {want}\ngot: {got:#?}");
    }
}

/// These look wrong at first sight, but nobody can know it, or it is allowed.
#[test]
fn nothing_is_guessed() {
    for code in [
        // Inside of `try` a missing part may be intended.
        "locals {\n  a = { x = 1 }\n  b = try(local.a.y, 2)\n  c = can(local.a.y)\n  d = contains(keys(local.a), \"y\") ? local.a.y : 0\n}",
        // A provider with the same short name from somebody else.
        "terraform {\n  required_providers { aws = { source = \"somebody/aws\" } }\n}\nresource \"aws_net\" \"n\" { sise = 1 }",
        "resource \"other_thing\" \"n\" { sise = 1 }\noutput \"o\" { value = other_thing.n.what.ever[0] }",
        // Calculated values.
        "variable \"v\" {}\nresource \"aws_net\" \"n\" {\n  name = var.v\n  size = \"${var.v}\"\n  zones = var.v\n  id = var.v\n}",
        "resource \"aws_gate\" \"g\" {\n  dynamic \"rule\" {\n    for_each = []\n    content { port = 1 }\n  }\n}",
        "locals {\n  a = local.b\n  b = local.a\n  c = local.a.x.y\n}",
    ] {
        assert_eq!(breaks(code), [""; 0], "{code}");
    }
}
/// A wrong reference in a `dynamic` block sleeps until the block is made: worth a look, but it breaks nothing today.
#[test]
fn sleeping_mistakes_are_no_breaks() {
    let code = "resource \"aws_gate\" \"g\" {\n  dynamic \"rule\" {\n    for_each = [1]\n    content { port = role.value }\n  }\n}";
    let j = ask(&mut session(&[("main.tf", code)]), r#"{"do":"check","version":"1.0.0"}"#);
    assert_eq!(places(&j, "breaks"), [""; 0]);
    assert_eq!(places(&j, "look"), ["main.tf:4:22 undeclared | `role.value` is not declared in this module. This matters only when this part is really used."]);
}

/// Spaces and comments never count before `(`, `[` and `.`, and line breaks do not count while a bracket is open.
#[test]
fn spaces_before_steps() {
    let code = "variable \"v\" {\n  type = map(object\n  ({ a = list(string) }))\n}\nlocals {\n  a = length (var.v)\n  b = var.v [\"x\"] . a [0]\n  c = [\n    var\n    .v\n    [\"x\"] /* here */ .a\n  ]\n  d = (var.v\n    [\"x\"].a)\n  e = provider :: aws :: f (1)\n  g = [for x in [1] : x...]\n}".replace("  g = [for x in [1] : x...]\n", "  g = { for x in [1] : x => x ... }\n");
    assert_eq!(breaks(&code), [""; 0]);
    // What follows is really read: the wrong name is found.
    assert!(breaks("locals {\n  o = { a = 1 }\n  b = (local.o\n    .c)\n}")[0].contains("4:6 no_attribute"));
    // Outside of brackets a new line ends the value.
    assert!(breaks("locals {\n  a = var\n  [0]\n}")[0].contains("name_expected"));
    assert_eq!(breaks("locals {\n  a = [1]\n  b = 2 # [0]\n}"), [""; 0]);
}
/// `x.*.block.0.name` goes into each member, `x.*.name[0]` takes one of the results.
#[test]
fn the_old_star() {
    let net = |v: &str| format!("resource \"aws_net\" \"c\" {{\n  count = 2\n  name = \"x\"\n}}\noutput \"o\" {{ value = {v} }}");
    for v in [
        "aws_net.c.*.parts.0.ip",
        "aws_net.c.*.parts.0.ip[0]",
        "aws_net.c[*].parts.0.ip",
        "aws_net.c[*].parts[0].ip",
        "aws_net.c.0.parts.0.ip",
        "aws_net.c.*.name[0]",
    ] {
        assert_eq!(breaks(&net(v)), [""; 0], "{v}");
    }
    assert_eq!(breaks(&net("aws_net.c.*.parts.0.pi")).len(), 1);
    assert_eq!(breaks(&net("aws_net.c.*.parts[0].ip")).len(), 1);
}
#[test]
fn types_in_quotes() {
    assert_eq!(breaks("variable \"l\" {\n  type = \"list\"\n}"), ["main.tf:2:10 quoted_type | A type stands without quotes: remove them around `list`."]);
    let json = r#"{"variable":{"l":{"type":"list(string)"}},"output":{"o":{"value":"${var.l[0]}"}}}"#;
    let j = ask(&mut session(&[("main.tf.json", json)]), r#"{"do":"check","version":"1.0.0"}"#);
    assert_eq!(places(&j, "breaks"), [""; 0]);
}
/// `x["name"]` is the same as `x.name` for the objects of people, but not for blocks and modules (OpenTofu, `validate_traversal.go`, `parse_ref.go`).
/// The official check has shown us this one in two of our own odd pieces.
#[test]
fn names_in_brackets() {
    let code = |x: &str| {
        let mut s = session(&[
            ("main.tf", &format!("resource \"aws_gate\" \"g\" {{\n  count = 2\n  rule {{ port = 1 }}\n}}\nmodule \"m\" {{\n  source   = \"./m\"\n  for_each = {{ a = 1 }}\n}}\noutput \"o\" {{\n  value = {x}\n}}")),
            ("m/main.tf", "output \"n\" { value = 1 }"),
        ]);
        places(&ask(&mut s, r#"{"do":"check","version":"1.0.0"}"#), "breaks")
    };
    for (x, column) in
        [(r#"aws_gate.g[0].rule[0]["port"]"#, 32), (r#"aws_gate.g[0]["name"]"#, 24), (r#"try(aws_gate.g[0]["name"], 1)"#, 28), (r#"module.m["a"]["n"]"#, 24)]
    {
        let l = code(x);
        assert!(l.len() == 1 && l[0].starts_with(&format!("main.tf:10:{column} dot_needed |")), "{x}: {l:?}");
    }
    // Calculated keys are read later, and there both forms work. So do the values of attributes.
    for x in [
        r#"aws_gate.g[length("a")]["name"]"#,
        r#"[for r in aws_gate.g[0].rule : r["port"]]"#,
        r#"module.m[lower("A")]["n"]"#,
        r#"{ for k, v in module.m : k => v["n"] }"#,
        r#"aws_gate.g[0].nested[0]["key"]"#,
        r#"aws_gate.g[0].rule[length("a")]["port"]"#,
    ] {
        assert_eq!(code(x), [""; 0], "{x}");
    }
}
/// Behind `[*]`, a calculated key or an output of a repeated module OpenTofu finds a wrong name only while calculating (HCL, `SplatExpr` and
/// `ConditionalExpr`; the official check calls such code valid). With `count = 0` nobody ever calculates it, so it breaks only where that
/// cannot be.
#[test]
fn names_that_are_read_only_while_calculating() {
    let levels = |x: &str| {
        let code = format!(
            "variable \"n\" {{ type = number }}\nresource \"aws_net\" \"two\" {{\n  count = 2\n  name  = \"x\"\n}}\nresource \"aws_net\" \"n\" {{\n  count = var.n\n  name  = \"x\"\n}}\nresource \"aws_net\" \"e\" {{\n  for_each = {{ a = 1 }}\n  name     = \"x\"\n}}\nmodule \"m\" {{\n  source = \"./m\"\n  count  = var.n\n}}\nmodule \"one\" {{ source = \"./m\" }}\nlocals {{ nets = aws_net.n }}\n{x}"
        );
        let j = ask(&mut session(&[("main.tf", &code), ("m/m.tf", "output \"id\" { value = 1 }")]), r#"{"do":"check","version":"1.0.0"}"#);
        (places(&j, "breaks").len(), places(&j, "look"))
    };
    let out = |v: &str| format!("output \"o\" {{ value = {v} }}");
    let each = |v: &str| format!("resource \"aws_net\" \"o\" {{\n  for_each = {{ a = 1 }}\n  name     = {v}\n}}");
    // Surely calculated, or found without calculating.
    for x in [
        out("aws_net.two[*].nam"),
        out("aws_net.n[0].nam"),
        out("aws_net.n[var.n].nam"),
        out("module.m[0].di"),
        out("module.one.di"),
        out("var.n > 0 ? aws_net.n[0].nam : \"\""),
        out("var.n > 0 ? module.one.di : 1"),
        each("aws_net.n[0].nam"),
        out("[for i in [1] : aws_net.n[0].nam]"),
    ] {
        let (n, look) = levels(&x);
        assert_eq!((n, look.len()), (1, 0), "{x} {look:?}");
    }
    // Perhaps never.
    for x in [
        out("aws_net.n[*].nam"),
        out("aws_net.n.*.nam"),
        out("one(aws_net.n[*].nam)"),
        out("local.nets[*].nam"),
        out("module.m[*].di"),
        out("var.n > 0 ? module.m[0].di : 1"),
        out("var.n > 0 ? aws_net.two[var.n].nam : \"\""),
        out("[for i in [1] : aws_net.two[i].nam]"),
        each("aws_net.e[each.key].nam"),
    ] {
        let (n, look) = levels(&x);
        assert!(n == 0 && look.len() == 1 && look[0].contains("This matters only when this part is really used."), "{x} {n} {look:?}");
    }
}
/// Mistakes that people and AI agents often make and that once were passed over without a word. `for_each` takes a map or a set of
/// texts and nothing else (OpenTofu, `eval_for_each.go`); `count` and `for_each` never go together (`resource.go`).
#[test]
fn mistakes_in_loops() {
    let all = |x: &str| {
        let code = format!("variable \"l\" {{ type = list(string) }}\nvariable \"m\" {{ type = map(string) }}\n{x}");
        let j = ask(&mut session(&[("main.tf", &code), ("m/m.tf", "output \"id\" { value = 1 }")]), r#"{"do":"check","version":"1.0.0"}"#);
        (places(&j, "breaks"), places(&j, "look"))
    };
    let net = |head: &str, name: &str| format!("resource \"aws_net\" \"e\" {{\n  {head}\n  name = {name}\n}}");
    // cannot be right
    for (x, want) in [
        (net("count = \"two\"", "\"n\""), "4:11 not_a_number | `count` of `aws_net.e` needs a number, and `\"two\"` is none."),
        (net("count = 1\n  for_each = var.m", "\"n\""), "5:3 count_and_each |"),
        (
            net("for_each = [\"a\", \"b\"]", "each.key"),
            "4:14 each_kind | `for_each` of `aws_net.e` needs a map or a set of texts, but this is a list `[ ]`. Write `toset(...)` around it.",
        ),
        (net("for_each = var.l", "each.key"), "4:14 each_kind |"),
        (net("for_each = [for x in var.l : x]", "each.key"), "4:14 each_kind |"),
        (net("for_each = 3", "each.key"), "4:14 each_kind | `for_each` of `aws_net.e` needs a map or a set of texts, but this is a number."),
        (net("for_each = toset([{ a = 1 }])", "each.key"), "4:14 each_kind |"),
        ("module \"m\" {\n  source = \"./m\"\n  for_each = var.l\n}".into(), "5:14 each_kind | `for_each` of `module.m`"),
        (net("depends_on = aws_net.x", "\"n\""), "4:16 needs_list | `depends_on` needs a list: write `[ ]` around it."),
        (net("lifecycle { ignore_changes = tags }", "\"n\""), "4:32 needs_list |"),
    ] {
        let (b, look) = all(&x);
        assert!(b.len() == 1 && b[0].contains(want) && look.is_empty(), "\n{x}\nwanted: {want}\ngot: {b:#?} {look:#?}");
    }
    // almost surely wrong, but a person has to look
    for (x, want) in [
        (net("for_each = var.m", "each.values"), "5:15 unknown_setting | This tool does not know `values` in `each`. Did you mean `value`?"),
        (net("count = 1", "count.idx"), "5:16 unknown_setting |"),
        (
            net("for_each = var.m", "\"n\"") + "\noutput \"o\" { value = aws_net.e[*].name }",
            "7:22 each_star | `aws_net.e` has `for_each`, so it has keys and is no list. Write `values(aws_net.e)[*].name`.",
        ),
        (net("for_each = var.m", "\"n\"") + "\noutput \"o\" { value = aws_net.e.*.name }", "7:22 each_star |"),
        ("module \"m\" {\n  source = \"./m\"\n  for_each = var.m\n}\noutput \"o\" { value = module.m[*].id }".into(), "7:29 each_star | `module.m` has"),
    ] {
        let (b, look) = all(&x);
        assert!(b.is_empty() && look.len() == 1 && look[0].contains(want), "\n{x}\nwanted: {want}\ngot: {b:#?} {look:#?}");
    }
    // right, or not to be known
    for x in [
        net("for_each = toset(var.l)", "each.key"),
        net("for_each = toset([])", "each.key"),
        net("for_each = { for x in var.l : x => x }", "each.key"),
        net("for_each = length(var.l) > 0 ? var.m : {}", "each.key"),
        net("for_each = null", "each.key"),
        net("count = \"2\"", "count.index"),
        net("lifecycle { ignore_changes = all }", "\"n\""),
        net("for_each = var.m", "\"n\"") + "\noutput \"o\" { value = [try(aws_net.e[*].name, 1), aws_net.e[*], values(aws_net.e)[*].name] }",
        net("for_each = var.m", "\"n\"") + "\nresource \"aws_net\" \"f\" {\n  for_each = aws_net.e\n  name = each.value.name\n}",
        "resource \"aws_gate\" \"g\" {\n  dynamic \"rule\" {\n    for_each = [1]\n    content { port = rule.value }\n  }\n}".into(),
        "import {\n  for_each = [1]\n  to = aws_net.x[each.key]\n  id = each.value\n}".into(),
    ] {
        assert_eq!(all(&x), (vec![], vec![]), "{x}");
    }
}
/// "Did you mean" also knows names that share their words with the invented one, and it never turns a hint into an error.
#[test]
fn did_you_mean_by_words() {
    use tfblink_core::near::nearest;
    let args = [
        "name",
        "name_prefix",
        "security_groups",
        "vpc_security_group_ids",
        "subnet_id",
        "timeout",
        "enable_key_rotation",
        "assume_role_policy",
        "retention_in_days",
        "filter",
        "multi_az",
    ];
    let types = ["aws_instance", "aws_db_instance", "aws_ec2_instance_state", "aws_s3_bucket", "aws_s3_bucket_lifecycle_configuration", "aws_lb"];
    for (name, all, want) in [
        ("security_group_ids", &args[..], Some("vpc_security_group_ids")),
        ("role_name", &args, Some("name")),
        ("timeout_seconds", &args, Some("timeout")),
        ("subnet", &args, Some("subnet_id")),
        ("enable_rotation", &args, Some("enable_key_rotation")),
        ("assume_role_policy_document", &args, Some("assume_role_policy")),
        ("retention_days", &args, Some("retention_in_days")),
        ("filters", &args, Some("filter")),
        ("multiaz", &args, Some("multi_az")),
        ("block_public_access", &args, None),
        ("aws_ec2_instance", &types, Some("aws_instance")),
        ("aws_s3_bucket_lifecycle", &types, Some("aws_s3_bucket_lifecycle_configuration")),
        ("aws_load_balancer", &types, Some("aws_lb")),
    ] {
        assert_eq!(nearest(name, all.iter().copied()), want, "{name}");
    }
    // Without a version in the code a new name can be newer than our lists. Words in common do not make it wrong.
    let j = ask(&mut session(&[("main.tf", "resource \"aws_net\" \"n\" {\n  name = \"n\"\n  must_size = 1\n}")]), r#"{"do":"check"}"#);
    assert_eq!(places(&j, "breaks"), [""; 0]);
    assert!(places(&j, "look")[0].contains("a newer version may have it. Did you mean `size`?"), "{:?}", places(&j, "look"));
    let j = breaks("resource \"aws_net\" \"n\" {\n  name = \"n\"\n  lifecyle { prevent_destroy = true }\n  foreach = 1\n}");
    assert!(j[0].contains("Did you mean `lifecycle`?") && j[1].contains("Did you mean `for_each`?"), "{j:?}");
}
