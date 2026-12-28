//! The step from one version to another: breaks, hints, range, history, patch, and the forms of the answer.
mod common;
use common::*;
use tfblink_core::{api::Session, words};

const CODE: &str = "terraform {\n  required_providers { aws = \"~> 1.0\" }\n}\ndata \"aws_area\" \"here\" {}\nresource \"aws_gate\" \"g\" {\n  old_name  = data.aws_area.here.name\n  gate { open = true }\n  rule { port = 1 }\n  sleepy    = 1\n}\nresource \"aws_net\" \"n\" {\n  name = data.aws_area.here.id\n  open = var.open\n}\nvariable \"open\" {}\n";
fn step(q: &str) -> tfblink_core::json::Json {
    ask(&mut session(&[("main.tf", CODE)]), q)
}

#[test]
fn a_step_says_what_breaks_and_what_was_wrong_before() {
    let j = step(r#"{"do":"upgrade","to":"3"}"#);
    let mut l = places(&j, "breaks");
    l.sort();
    assert_eq!(
        l,
        [
            "main.tf:5:11 missing_argument | `must` is missing in `aws_gate.g`. In 2.0.0 it was not required, in 3.0.0 it is.",
            "main.tf:6:3 no_argument | `old_name` is not an argument of `aws_gate.g`. It is there in 2.0.0. In 3.0.0, the next version in these lists, it is gone. Write `new_name`.",
            "main.tf:7:3 needs_equals | `gate` in `aws_gate.g` is an argument, not a block: write `gate = ...`.",
        ]
    );
    assert_eq!(places(&j, "rule"), ["main.tf:2:30 rule_excludes | This rule does not allow 3.0.0: `~> 1.0`."]);
    assert_eq!(places(&j, "old"), ["main.tf:6:34 old_attribute | The attribute `name` of `data.aws_area.here` is deprecated. Write `region`."]);
    assert_eq!(j.get("wrong_before").unwrap().items().len(), 1);
    let looks = places(&j, "look");
    assert_eq!(looks.len(), 3, "{looks:#?}");
    assert!(
        looks.iter().any(|l| l.starts_with("main.tf:11:11 hint |"))
            && looks.iter().any(|l| l.contains("If the value is `true`: Open means more now."))
            && looks.iter().any(|l| l.contains("The id looks different."))
    );
    assert_eq!(j.get("general").unwrap().items().len(), 1);
    assert_eq!(j.number_at("exit"), 1.0);
}
/// A smaller step brings only its own hints, and a new name that works today is said to work today.
#[test]
fn smaller_steps() {
    let j = step(r#"{"do":"upgrade","to":"2.0.0"}"#);
    assert_eq!(places(&j, "breaks"), [""; 0]);
    assert_eq!(places(&j, "look").len(), 1);
    // `sleepy` was wrong before and still is: that is no success.
    assert_eq!((j.get("verdict").unwrap().text_at("code"), j.number_at("exit")), ("only_before", 1.0));
    let j = step(r#"{"do":"upgrade","from":"2.0.0","to":"3"}"#);
    assert!(places(&j, "breaks").iter().any(|l| l.contains("already works in 2.0.0")), "{:?}", places(&j, "breaks"));
}
#[test]
fn arabic_answers_keep_the_names() {
    let j = step(r#"{"do":"upgrade","to":"3","lang":"ar"}"#);
    let l = places(&j, "breaks");
    assert!(l.iter().any(|l| l.contains("اكتب `new_name`.") && l.contains("`old_name`")), "{l:#?}");
    // Every sentence exists in both languages with the same parts and the same names between backticks.
    for (code, en, ar) in words::all() {
        let parts = |t: &str| {
            let mut l: Vec<String> = (0..6).filter(|i| t.contains(&format!("{{{i}}}"))).map(|i| i.to_string()).collect();
            l.extend(t.split('`').skip(1).step_by(2).filter(|p| !p.contains('{')).map(|p| p.to_string()));
            l.sort();
            l
        };
        if !matches!(code, "hint" | "instead" | "hint_if") {
            assert_eq!(parts(en), parts(ar), "{code}");
        }
        assert!(ar.chars().any(|c| ('\u{600}'..'\u{6ff}').contains(&c)) || en == ar || matches!(code, "hint" | "instead"), "{code}");
    }
}
#[test]
fn the_range_of_versions() {
    let code = "resource \"aws_gate\" \"g\" {\n  new_name = \"x\"\n  rule { port = 1 }\n}";
    let j = ask(&mut session(&[("main.tf", code)]), r#"{"do":"range","version":"2.0.0"}"#);
    assert_eq!((j.text_at("lowest"), j.text_at("highest")), ("2.0.0", "2.0.0"));
    assert_eq!((j.get("next").unwrap().text_at("version"), j.get("before").unwrap().text_at("version")), ("3.0.0", "1.0.0"));
    let j = ask(&mut session(&[("main.tf", "resource \"aws_net\" \"n\" { name = \"x\" }")]), r#"{"do":"range"}"#);
    assert_eq!((j.text_at("lowest"), j.text_at("highest"), j.yes("highest_is_newest")), ("1.0.0", "3.0.0", true));
}
#[test]
fn the_history_of_a_type() {
    let j = ask(&mut session(&[]), r#"{"do":"history","name":"aws_gate"}"#);
    let l: Vec<String> =
        j.get("events").unwrap().items().iter().map(|e| format!("{} {} {}", e.text_at("version"), e.text_at("path"), e.text_at("what"))).collect();
    assert_eq!(l, ["1.0.0  first", "2.0.0 new_name came", "2.0.0 old_name old", "3.0.0 gate argument", "3.0.0 must came_required", "3.0.0 old_name gone"]);
    for (code, ..) in words::all().filter(|w| w.0.starts_with("event_")) {
        assert!(words::has(code));
    }
    let j = ask(&mut session(&[]), r#"{"do":"history","name":"aws_gat"}"#);
    assert!(j.get("error").unwrap().text_at("text").contains("Did you mean aws_gate?"));
}
#[test]
fn the_patch_writes_only_what_is_safe() {
    let j = step(r#"{"do":"patch","to":"3","with_update":true}"#);
    let new = j.get("files").unwrap().items()[0].text_at("text").to_string();
    assert_eq!(new, CODE.replace("  old_name  = data.aws_area.here.name", "  new_name  = data.aws_area.here.region").replace("~> 1.0", "~> 3.0"));
    assert_eq!((j.number_at("changed"), j.get("left").unwrap().items().len()), (2.0, 3));
    let diff = j.text_at("diff");
    // The warning stands above the patch, where Git and `patch` skip it.
    assert!(diff.starts_with("# 2 of the 2 changes in this patch and the version rule work only together with version 3.0.0 of the AWS provider, not with 1.0.0.\n--- a/main.tf\n+++ b/main.tf\n@@ -1,9 +1,9 @@\n"), "{diff}");
    // The changed code has the two places less.
    let k = ask(&mut session(&[("main.tf", &new)]), r#"{"do":"upgrade","from":"1","to":"3"}"#);
    assert_eq!((count(&k, "breaks"), count(&k, "old"), count(&k, "rule")), (2, 0, 0));
    // Nothing is written where the new name already stands, in JSON, into a label, or for an older version.
    let rule = "  rule { port = 1 }\n";
    for (file, code, to) in [
        ("main.tf", format!("resource \"aws_gate\" \"g\" {{\n  old_name = 1\n  new_name = 2\n{rule}}}"), "2"),
        ("main.tf.json", "{\"resource\":{\"aws_gate\":{\"g\":{\"old_name\":\"x\",\"rule\":{\"port\":1}}}}}".into(), "2"),
        ("main.tf", format!("resource \"aws_gate\" \"g\" {{\n  old_name = 1\n{rule}}}"), "1"),
    ] {
        let j = ask(&mut session(&[(file, &code)]), &format!("{{\"do\":\"patch\",\"from\":\"1\",\"to\":\"{to}\",\"with_update\":true}}"));
        assert_eq!(j.number_at("changed"), 0.0, "{code}");
    }
}
/// A place that was wrong before makes the run red as well, so it stands beside its line too, after the broken ones.
#[test]
fn github_marks_what_was_wrong_before() {
    let t = step(r#"{"do":"upgrade","to":"3","form":"github"}"#).text_at("text").to_string();
    let l: Vec<&str> = t.lines().filter(|l| l.starts_with("::error")).collect();
    assert!(l.len() == 4 && l[2].contains("title=Breaks") && l[3].contains("line=9,") && l[3].contains("title=Wrong already::`sleepy`"), "{t}");
}
#[test]
fn the_other_forms() {
    let text = |q: &str| step(q).text_at("text").to_string();
    let t = text(r#"{"do":"upgrade","to":"3","form":"text"}"#);
    assert!(
        t.contains("BREAKS  main.tf:6:3\n")
            && t.contains("\n3 places break in 3.0.0. Also: 1 version rule to change, 1 old name, 3 places to look at.\nNext:\n"),
        "{t}"
    );
    let fine = ask(&mut session(&[("main.tf", "resource \"aws_net\" \"n\" { name = \"x\" }")]), r#"{"do":"upgrade","from":"2","to":"3","form":"text"}"#);
    assert!(fine.text_at("text").ends_with("\nNext: update to 3.0.0, then `tofu plan`. It shows what no list can.\n"), "{}", fine.text_at("text"));
    let mut s = session(&[("a,b:c%.tf", "output \"o\" { value = var.x }")]);
    let g = ask(&mut s, r#"{"do":"check","form":"github"}"#).text_at("text").to_string();
    assert!(g.starts_with("::error file=a%2Cb%3Ac%25.tf,line=1,endLine=1,col=26,endColumn=27,title=Breaks::There is no variable `x` in this module.\n"), "{g}");
    let sarif = text(r#"{"do":"upgrade","to":"3","form":"sarif"}"#);
    let j = tfblink_core::json::read(sarif.as_bytes()).unwrap();
    assert_eq!(j.get("runs").unwrap().items()[0].get("results").unwrap().items().len(), 8);
}
/// "All good" may only be said about what was checked.
#[test]
fn the_verdict_is_honest() {
    let v = |code: &str, q: &str| {
        let j = ask(&mut session(&[("main.tf", code)]), q);
        (j.get("verdict").unwrap().text_at("code").to_string(), j.number_at("exit"))
    };
    let (good, part) = ("resource \"aws_net\" \"n\" { name = \"x\" }", "resource \"other_thing\" \"n\" { a = 1 }");
    assert_eq!(v(good, r#"{"do":"check"}"#), ("fine_all".into(), 0.0));
    assert_eq!(v(&format!("{good}\n{part}"), r#"{"do":"check"}"#), ("fine".into(), 0.0));
    assert_eq!(v(&format!("{good}\n{part}"), r#"{"do":"check","strict":true}"#), ("fine".into(), 3.0));
    assert_eq!(v(part, r#"{"do":"check"}"#), ("nothing".into(), 2.0));
    // Code without a single name to compare: "0 of 0 names" is no reason to call it fine.
    assert_eq!(v("locals { a = 1 }", r#"{"do":"check"}"#), ("nothing".into(), 2.0));
    let mut empty = Session::default();
    assert!(empty.ask(r#"{"do":"check"}"#).contains("no_lists"));
    empty.set_lists(&lists()).unwrap();
    assert!(empty.ask(r#"{"do":"check"}"#).contains("no_files"));
}

/// Without a lock file a rule such as `>= 1.0` must not mean "already there": the step begins before the big step.
#[test]
fn a_step_without_a_lock_file() {
    let code = "terraform {\n  required_providers { aws = \">= 1.0\" }\n}\nresource \"aws_gate\" \"g\" {\n  old_name = 1\n  rule { port = 1 }\n}";
    let j = ask(&mut session(&[("main.tf", code)]), r#"{"do":"upgrade","to":"3"}"#);
    let r = &j.get("roots").unwrap().items()[0];
    assert_eq!((r.text_at("version"), r.text_at("to"), count(&j, "breaks")), ("2.0.0", "3.0.0", 2));
}
/// Names that are accepted and do nothing, names that will go, versions that were taken back, `import` blocks.
#[test]
fn what_no_list_shows() {
    let facts = r#"{"form":1,"replacements":[
      {"id":"n","in":"resource","type":"aws_net","path":"open","where":"set","gone_since":"2.0.0","do":"say","no_effect":true,"safe":false,"text":"Remove it.","source":""},
      {"id":"p","in":"data","type":"aws_area","path":"name","do":"rename","to":"region","safe":true,"text":"Write `region`.","planned":{"version":"4.0.0","what":"gone"}},
      {"id":"s","in":"resource","type":"aws_net","path":"parts.ip","where":"read","old_since":"2.0.0","do":"rename","to":"port","safe":false,"text":"Write `port`.","list_shows":false}],
      "hints":[],"later":[{"id":"i","in":"resource","type":"aws_net","path":"id","when":"import","since":"3.0.0","text":"Needs the long name.","source":""}]}"#;
    let mut s = Session::default();
    s.set_lists(&lists()).unwrap();
    s.add_facts(facts.as_bytes()).unwrap();
    assert!(s.facts().refused.is_empty(), "{:?}", s.facts().refused);
    let code = "data \"aws_area\" \"a\" {}\nresource \"aws_net\" \"n\" {\n  name = data.aws_area.a.name\n  open = true\n}\noutput \"o\" { value = aws_net.n.parts[0].ip }\nimport {\n  to = aws_net.n\n  id = \"x\"\n}";
    s.add_file("main.tf", code.as_bytes().to_vec());
    let j = ask(&mut s, r#"{"do":"upgrade","from":"1","to":"3"}"#);
    assert_eq!(
        places(&j, "look"),
        ["main.tf:4:3 no_effect | The provider accepts `open` in `aws_net.n` and does nothing with it. Remove it.", "main.tf:9:3 hint | Needs the long name."]
    );
    assert_eq!(places(&j, "old"), ["main.tf:3:26 old_attribute | The attribute `name` of `data.aws_area.a` is deprecated. Write `region`. It is planned to go in version 4.0.0.", "main.tf:6:41 old_attribute | The attribute `ip` of `aws_net.n.parts[0]` is deprecated. Write `port`. The new name already works in 1.0.0, so you can change this before the update."]);
}
#[test]
fn the_report_for_a_pull_request() {
    let j = step(r#"{"do":"upgrade","to":"3","form":"markdown"}"#);
    let t = j.text_at("text");
    assert!(t.starts_with("### 3 places break in 3.0.0\n\nAWS provider 1.0.0 to 3.0.0. Checked: 15 of 15 names (100 %)."), "{t}");
    assert!(t.contains("| `main.tf:6` | `old_name` is not an argument"), "{t}");
}
/// A step to a version without a list must not call anything fine.
#[test]
fn unknown_versions_are_refused() {
    assert!(step(r#"{"do":"upgrade","to":"9"}"#).get("error").unwrap().text_at("text").contains("not in the lists"));
    assert!(step(r#"{"do":"upgrade","to":"x"}"#).get("error").is_some());
}

/// The real files of the product: every record is understood, and every safe replacement leads to a name that the lists know.
#[test]
fn the_facts_can_be_used() {
    use tfblink_core::{check::has_path, facts::Do, lists::Known};
    let data = |n: &str| std::fs::read(format!("{}/../data/{n}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let mut s = Session::default();
    s.set_lists(&data("lists.bin.gz")).unwrap();
    for f in ["replacements.json", "hints.json"] {
        s.add_facts(&data(f)).unwrap();
    }
    let f = s.facts();
    assert!(f.refused.is_empty(), "{:#?}", f.refused);
    assert!(f.replacements.len() > 300 && f.hints.len() > 100);
    let l = s.lists().unwrap();
    let newest = l.versions().len() - 1;
    let mut asked = 0;
    for r in f.replacements.iter().filter(|r| r.safe) {
        let to = match &r.todo {
            Do::Rename(t) | Do::Value(t, _) => r.path.rsplit_once('.').map_or(t.clone(), |p| format!("{}.{t}", p.0)),
            _ => continue,
        };
        if let Known::Shape(n) = l.known(r.thing, &r.name, newest) {
            asked += 1;
            assert!(has_path(l, n, &to), "{}: {to} is not in {}", r.id, r.name);
        }
    }
    assert!(asked > 20, "{asked}");
}

/// Code from strangers (a pull request) must not steer a terminal, the log of a build machine or a comment.
#[test]
fn hostile_texts_stay_texts() {
    let code = "resource \"aws_net\" \"n`@all`\" {\n  name = \"x\"\n  size = \"a\\n::error::b\\u001b[31m` <img src=x> | @all\"\n}\n";
    for form in ["text", "github", "markdown"] {
        let j = ask(&mut session(&[("a`\n::error::x|.tf", code)]), &format!("{{\"do\":\"check\",\"form\":\"{form}\"}}"));
        let t = j.text_at("text");
        assert!(t.contains("needs a number"), "{t}");
        assert!(!t.contains('\u{1b}') && !t.lines().any(|l| l.starts_with("::error::")), "{form}: {t}");
        if form == "markdown" {
            // What stands outside of the backticks can neither be a tag nor call somebody.
            let outside: String = t.lines().filter(|l| l.contains("needs a number")).flat_map(|l| l.split('`').step_by(2)).collect();
            assert!(!outside.contains("<img") && !outside.contains('@'), "{outside}");
        }
    }
}

/// Lists may know only the name of a type in one version. Then nobody may read "new", and a change across the gap must still be shown.
#[test]
fn a_gap_in_the_lists_is_no_news() {
    use tfblink_core::{
        json,
        lists::{Maker, Thing},
        version::Version,
    };
    let mut m = Maker::default();
    let body = |names: &str| json::read(format!("{{\"block\":{{\"attributes\":{{{names}}}}}}}").as_bytes()).unwrap();
    m.version(Version(1, 0, 0), false);
    m.version(Version(2, 0, 0), true);
    m.add(Thing::Resource, "aws_net", &body(r#""old":{"type":"string","optional":true}"#)).unwrap();
    m.version(Version(3, 0, 0), true);
    m.name_only(Thing::Resource, "aws_net");
    m.version(Version(4, 0, 0), true);
    m.add(Thing::Resource, "aws_net", &body(r#""new":{"type":"string","optional":true}"#)).unwrap();
    let mut s = Session::default();
    s.set_lists(&m.finish("hashicorp/aws", "invented", "2026-01-01")).unwrap();
    let j = ask(&mut s, r#"{"do":"history","name":"aws_net"}"#);
    let l: Vec<String> =
        j.get("events").unwrap().items().iter().map(|e| format!("{} {} {}", e.text_at("version"), e.text_at("what"), e.text_at("path"))).collect();
    assert_eq!(l, ["2.0.0 first ", "4.0.0 came new", "4.0.0 gone old"]);
    let l: Vec<&str> = j.get("versions").unwrap().items().iter().map(|e| e.text_at("known")).collect();
    assert_eq!(l, ["unsure", "whole", "name", "whole"]);
    let j = ask(&mut s, r#"{"do":"types","version":"3"}"#);
    assert!(j.get("whole").unwrap().items().is_empty() && j.get("named").unwrap().items().len() == 1);
}
/// Without the list of today, "broken by the step" is not certain, and the answer says so. The same for a file that ends in the middle.
#[test]
fn what_is_not_known_is_said() {
    let lock = "provider \"registry.opentofu.org/hashicorp/aws\" {\n  version = \"1.5.0\"\n}\n";
    let j =
        ask(&mut session(&[("main.tf", "resource \"aws_net\" \"a\" {\n  name = \"x\"\n}\n"), (".terraform.lock.hcl", lock)]), r#"{"do":"upgrade","to":"3"}"#);
    let codes: Vec<&str> = j.get("not_checked").unwrap().items().iter().map(|e| e.text_at("code")).collect();
    assert_eq!(codes, ["skip_from"]);
    let j = ask(&mut session(&[("main.tf", "resource \"aws_net\" \"a\" {\n  name = \"x\"\n")]), r#"{"do":"check","version":"3"}"#);
    assert!(j.get("verdict").unwrap().text_at("checked").contains("that could be read"));
}

/// After the patch without `with_update` the project must not have more faults with the version of today than before.
#[test]
fn the_patch_for_today_keeps_today_working() {
    let code = "data \"aws_area\" \"a\" {}\nresource \"aws_gate\" \"g\" {\n  old_name = data.aws_area.a.name\n  rule { port = 1 }\n}\n";
    for (from, today, later) in [("1", 0.0, 2), ("2", 2.0, 0)] {
        let j = ask(&mut session(&[("main.tf", code)]), &format!("{{\"do\":\"patch\",\"from\":\"{from}\",\"to\":\"3\"}}"));
        assert_eq!((j.number_at("changed"), j.get("later").unwrap().items().len()), (today, later), "from {from}");
        for f in j.get("files").unwrap().items() {
            let k = ask(&mut session(&[("main.tf", f.text_at("text"))]), &format!("{{\"do\":\"check\",\"version\":\"{from}\"}}"));
            assert_eq!(count(&k, "breaks"), 0);
        }
    }
    // Nobody knows the version of today: nothing is called safe for today.
    let rule = "terraform {\n  required_providers { aws = \"0.5.0\" }\n}\n";
    let j = ask(&mut session(&[("main.tf", &format!("{rule}{code}"))]), r#"{"do":"patch","to":"3"}"#);
    assert_eq!((j.number_at("changed"), j.get("later").unwrap().items().len()), (0.0, 2));
}
#[test]
fn a_path_with_a_space_ends_with_a_tab() {
    let code = "resource \"aws_gate\" \"g\" {\n  old_name = 1\n  rule { port = 1 }\n}";
    let j = ask(&mut session(&[("my net/main.tf", code)]), r#"{"do":"patch","from":"2","to":"3"}"#);
    assert!(j.text_at("diff").starts_with("--- a/my net/main.tf\t\n+++ b/my net/main.tf\t\n"), "{}", j.text_at("diff"));
}
/// A robot (Renovate, Dependabot) has changed the lock file and the rule already. Then the step cannot be split into before and
/// after: everything that breaks is shown as broken, with the hints of the last big step.
#[test]
fn the_pull_request_of_a_robot() {
    let code = CODE.replace("~> 1.0", "~> 3.0");
    let lock = "provider \"registry.opentofu.org/hashicorp/aws\" {\n  version = \"3.0.0\"\n}\n";
    for files in [vec![("main.tf", code.as_str())], vec![("main.tf", &code), (".terraform.lock.hcl", lock)]] {
        let j = ask(&mut session(&files), r#"{"do":"upgrade","to":"3"}"#);
        assert_eq!((count(&j, "breaks"), count(&j, "wrong_before")), (4, 0));
        assert_eq!(places(&j, "look").len(), 2, "{:#?}", places(&j, "look"));
        assert_eq!(j.get("general").unwrap().items().len(), 1);
        let r = &j.get("roots").unwrap().items()[0];
        assert!(r.text_at("how_code") == "arrived" && r.text_at("how").contains("from 2 to 3"), "{}", r.text_at("how"));
    }
}
/// An invented name that looks like no known one: no list can call it wrong, but the answer may not sound fine either.
#[test]
fn invented_names_are_never_fine() {
    let j = ask(&mut session(&[("main.tf", "resource \"aws_net\" \"n\" {\n  name = \"x\"\n  automatic_patches = true\n}")]), r#"{"do":"check","strict":true}"#);
    assert_eq!((j.get("verdict").unwrap().text_at("code"), j.number_at("exit")), ("unknown_names", 3.0));
}
/// No form of the answer says "safe", "good" or "yes" about somebody's code.
#[test]
fn no_answer_says_safe() {
    let fine = "resource \"aws_net\" \"n\" { name = \"x\" }";
    for code in [CODE, fine] {
        for form in ["text", "github", "markdown", "sarif", "json"] {
            let j = ask(&mut session(&[("main.tf", code)]), &format!("{{\"do\":\"upgrade\",\"from\":\"2\",\"to\":\"3\",\"form\":\"{form}\"}}"));
            let t = if form == "json" {
                j.get("verdict").unwrap().text_at("text").to_string()
            } else {
                j.text_at("text").to_string()
            }
            .to_lowercase();
            for word in ["safe", "yes", "all good", "everything is"] {
                assert!(!t.split(|c: char| !c.is_alphabetic() && c != ' ').any(|p| format!(" {p} ").contains(&format!(" {word} "))), "{form}: {word}\n{t}");
            }
        }
    }
}
/// One line for each folder, so that somebody with many of them sees which can go.
#[test]
fn the_numbers_of_each_folder() {
    let (old, new) = ("resource \"aws_ancient\" \"a\" {}", "resource \"aws_net\" \"n\" { name = \"x\" }");
    let call = "module \"m\" { source = \"../../lib\" }";
    let mut s = session(&[("env/a/m.tf", call), ("env/b/m.tf", call), ("env/c/m.tf", new), ("lib/m.tf", old)]);
    let j = ask(&mut s, r#"{"do":"upgrade","from":"2","to":"3"}"#);
    let l: Vec<String> =
        j.get("roots").unwrap().items().iter().map(|r| format!("{} {}", r.text_at("folder"), r.get("counts").unwrap().number_at("breaks"))).collect();
    assert_eq!(l, ["env/a 1", "env/b 1", "env/c 0"]);
    assert_eq!(count(&j, "breaks"), 1);
    let t = ask(&mut s, r#"{"do":"upgrade","from":"2","to":"3","form":"text"}"#).text_at("text").to_string();
    assert!(t.contains("In 1 of 3 folders nothing was found that breaks."), "{t}");
}
/// The version of a rule that names exactly one, and rules that nothing fits, are said to be unknown.
#[test]
fn versions_that_no_list_has() {
    let of = |rule: &str| {
        let code = format!("terraform {{\n  required_providers {{ aws = \"{rule}\" }}\n}}\nresource \"aws_net\" \"n\" {{ name = \"x\" }}");
        let j = ask(&mut session(&[("main.tf", &code)]), r#"{"do":"upgrade","to":"3"}"#);
        let version = j.get("roots").unwrap().items()[0].text_at("version").to_string();
        (version, j.get("not_checked").unwrap().items().iter().map(|n| n.text_at("code").to_string()).collect::<Vec<_>>())
    };
    assert_eq!(of("1.5.0"), ("1.5.0".into(), vec!["skip_from".into()]));
    assert_eq!(of("> 7"), (String::new(), vec!["skip_from_rule".into()]));
    assert_eq!(of(">= 1.0.0-beta1"), (String::new(), vec!["skip_from_unclear".into()]));
}
/// Hints: `null` is not written, and a hint can be answered by a certain value. Advice fits the place.
#[test]
fn hints_and_advice_that_fit() {
    let facts = r#"{"form":1,"replacements":[
      {"id":"v","in":"resource","type":"aws_gate","path":"old_name","do":"value","to":"new_name","values":{"true":"\"vpc\""},"to_since":"2.0.0","gone_since":"2.5.0","safe":true,"text":"Write `new_name = \"vpc\"`.","source":""}],
      "hints":[{"id":"h","in":"resource","type":"aws_net","path":"open","when":"present","since":"2.0.0","unless":["size=1"],"text":"Look.","source":""}]}"#;
    let ask = |code: &str| {
        let mut s = Session::default();
        s.set_lists(&lists()).unwrap();
        s.add_facts(facts.as_bytes()).unwrap();
        s.add_file("main.tf", code.as_bytes().to_vec());
        ask(&mut s, r#"{"do":"upgrade","from":"1","to":"3"}"#)
    };
    for (code, n) in [("open = null", 0), ("open = true", 1), ("open = true\n size = 1", 0), ("open = true\n size = 2", 1)] {
        assert_eq!(places(&ask(&format!("resource \"aws_net\" \"n\" {{\n name = \"x\"\n {code}\n}}")), "look").len(), n, "{code}");
    }
    let gate = |x: &str| {
        let j = ask(&format!("resource \"aws_gate\" \"g\" {{\n must = \"x\"\n rule {{ port = 1 }}\n {x}\n}}\n"));
        places(&j, "breaks").join("\n")
    };
    // The version comes from the record, not from the next list.
    assert!(gate("old_name = true").ends_with("It is there in 2.0.0 and gone in 2.5.0. Write `new_name = \"vpc\"`."), "{}", gate("old_name = true"));
    assert!(gate("old_name = false").ends_with("gone in 2.5.0."), "{}", gate("old_name = false"));
    assert!(gate("old_name = true\n new_name = \"vpc\"").ends_with("`new_name`, the new name, stands there already: take this one out."));
    assert!(gate("lifecycle { ignore_changes = [old_name] }").ends_with("Read `new_name` instead. Its values are different: `true` -> `\"vpc\"`."));
}
/// A name that breaks and a name that nobody knows in the same report: it must not say "nothing breaks" as well.
#[test]
fn the_report_does_not_contradict_itself() {
    let mut s = session(&[("main.tf", "resource \"aws_net\" \"n\" {\n  name = \"n\"\n  sise = 1\n  brand_new = 1\n}")]);
    let t = ask(&mut s, r#"{"do":"check","form":"markdown"}"#).text_at("text").to_string();
    assert!(t.starts_with("### 1 place breaks") && t.contains("Some names stand in none of the lists: 1.") && !t.contains("Nothing breaks"), "{t}");
}
