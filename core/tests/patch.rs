//! The patch that moves values into blocks, writes the version rule and keeps the columns: with a small invented list of its own.
mod common;
use common::*;
use tfblink_core::{
    api::Session,
    json::{self, Json},
    lists::{Maker, Thing},
    version::{opened, Version},
};

fn list() -> Vec<u8> {
    let mut m = Maker::default();
    let arg = |n: &str| format!("\"{n}\":{{\"type\":\"string\",\"optional\":true}}");
    let block = |inner: &str| format!("\"cpu_options\":{{\"nesting_mode\":\"list\",\"max_items\":1,\"block\":{{\"attributes\":{{{inner}}}}}}}");
    let options = |l: &[&str]| block(&l.iter().map(|n| arg(n)).collect::<Vec<_>>().join(","));
    for (v, args, options, area) in [
        (Version(5, 0, 0), vec!["ami", "user_data", "cpu_core_count", "cpu_threads_per_core"], options(&["amd_sev_snp"]), "name"),
        (
            Version(5, 9, 0),
            vec!["ami", "user_data", "cpu_core_count", "cpu_threads_per_core"],
            options(&["amd_sev_snp", "core_count", "threads_per_core"]),
            "name",
        ),
        (Version(6, 4, 0), vec!["ami", "user_data"], options(&["amd_sev_snp", "core_count", "threads_per_core"]), "region"),
    ] {
        m.version(v, true);
        let args: Vec<String> = args.into_iter().map(arg).collect();
        let j = format!("{{\"block\":{{\"attributes\":{{{}}},\"block_types\":{{{options}}}}}}}", args.join(","));
        m.add(Thing::Resource, "aws_instance", &json::read(j.as_bytes()).unwrap()).unwrap();
        let j = format!("{{\"block\":{{\"attributes\":{{\"{area}\":{{\"type\":\"string\",\"computed\":true}}}}}}}}");
        m.add(Thing::Data, "aws_region", &json::read(j.as_bytes()).unwrap()).unwrap();
    }
    m.finish("hashicorp/aws", "invented", "2026-12-28")
}
const FACTS: &str = r#"{"form":1,"withdrawn":[{"version":"5.9.0","take":"5.0.0"}],"replacements":[
 {"id":"c","in":"resource","type":"aws_instance","path":"cpu_core_count","where":"set","gone_since":"6.0.0","do":"into","to":"cpu_options.core_count","safe":true,"text":"Write `cpu_options { core_count = ... }`."},
 {"id":"t","in":"resource","type":"aws_instance","path":"cpu_threads_per_core","where":"set","gone_since":"6.0.0","do":"into","to":"cpu_options.threads_per_core","with":"cpu_core_count","safe":true,"text":"Write `cpu_options { threads_per_core = ... }`."},
 {"id":"r","in":"data","type":"aws_region","path":"name","do":"rename","to":"region","to_since":"6.0.0","safe":true,"text":"Write `region`."}]}"#;

fn ask_files(files: &[(&str, &str)], q: &str) -> Json {
    let mut s = Session::default();
    s.set_lists(&list()).unwrap();
    s.add_facts(FACTS.replace("\"withdrawn\":[{\"version\":\"5.9.0\",\"take\":\"5.0.0\"}],", "").as_bytes()).unwrap();
    assert!(s.facts().refused.is_empty(), "{:?}", s.facts().refused);
    files.iter().for_each(|(p, t)| {
        s.add_file(p, t.as_bytes().to_vec());
    });
    ask(&mut s, q)
}
const ALL: &str = r#"{"do":"patch","from":"5.9.0","to":"6","with_update":true}"#;
/// The text after the patch with the update; the same text when nothing was changed.
fn patched(code: &str) -> String {
    let j = ask_files(&[("main.tf", code)], ALL);
    j.get("files").unwrap().items().first().map_or(code.to_string(), |f| f.text_at("text").to_string())
}
fn vm(inside: &str) -> String {
    format!("resource \"aws_instance\" \"a\" {{\n{inside}}}\n")
}
#[track_caller]
fn becomes(old: &str, new: &str) {
    assert_eq!(patched(&vm(old)), vm(new));
}
#[track_caller]
fn stays(old: &str) {
    becomes(old, old);
}

#[test]
fn lines_for_the_same_block_become_one_block() {
    // At the place of the first line, with its indent and with the comments behind and above the lines.
    becomes(
        "  ami = \"x\"\n\n  # licence for four\n  cpu_core_count       = 4 # four\n  # one is faster\n  cpu_threads_per_core = var.n // and one\n\n  user_data = \"y\"\n",
        "  ami = \"x\"\n\n  # licence for four\n  cpu_options {\n    core_count = 4 # four\n    # one is faster\n    threads_per_core = var.n // and one\n  }\n\n  user_data = \"y\"\n",
    );
    // Lines that stand apart meet at the first one, and leave no hole.
    becomes(
        "  cpu_threads_per_core = 1\n\n  ami = \"x\"\n\n  cpu_core_count = 4\n\n  user_data = \"y\"\n",
        "  cpu_options {\n    threads_per_core = 1\n    core_count       = 4\n  }\n\n  ami = \"x\"\n\n  user_data = \"y\"\n",
    );
    becomes("  ami = \"x\"\n\n  cpu_core_count = 4\n", "  ami = \"x\"\n\n  cpu_options {\n    core_count = 4\n  }\n");
    // Windows line ends stay.
    let w = |t: &str| t.replace('\n', "\r\n");
    becomes(&w("  cpu_core_count = 4\n"), &w("  cpu_options {\n    core_count = 4\n  }\n"));
}
#[test]
fn the_neighbours_get_their_columns_back() {
    // `tofu fmt` would do the same, but only where the text was in its form before.
    becomes(
        "  ami            = \"x\" # a\n  cpu_core_count = 4\n  user_data      = \"y\" # b\n",
        "  ami = \"x\" # a\n  cpu_options {\n    core_count = 4\n  }\n  user_data = \"y\" # b\n",
    );
    becomes("  ami = \"x\"\n  cpu_core_count = 4\n  user_data   = \"y\"\n", "  ami = \"x\"\n  cpu_options {\n    core_count = 4\n  }\n  user_data   = \"y\"\n");
}
#[test]
fn a_block_that_stands_there_already_takes_the_lines() {
    becomes(
        "  cpu_core_count       = 4\n  cpu_threads_per_core = 1\n\n  cpu_options {\n    amd_sev_snp = \"enabled\"\n  }\n",
        "  cpu_options {\n    amd_sev_snp      = \"enabled\"\n    core_count       = 4\n    threads_per_core = 1\n  }\n",
    );
    becomes("  cpu_core_count = 4\n  cpu_options { amd_sev_snp = \"on\" }\n", "  cpu_options {\n    amd_sev_snp = \"on\"\n    core_count  = 4\n  }\n");
    becomes("  cpu_options {}\n  cpu_core_count = 4\n", "  cpu_options {\n    core_count = 4\n  }\n");
    // Two holes with an empty line between them.
    becomes(
        "  cpu_options {\n    amd_sev_snp = \"on\"\n  }\n\n  cpu_core_count = 4\n\n  cpu_threads_per_core = 2\n",
        "  cpu_options {\n    amd_sev_snp      = \"on\"\n    core_count       = 4\n    threads_per_core = 2\n  }\n",
    );
    // The name is in it: a person has to say which value counts. The other line still goes.
    stays("  cpu_core_count = 4\n  cpu_options {\n    core_count = 2\n  }\n");
    becomes(
        "  cpu_threads_per_core = 1\n  cpu_options {\n    core_count = 2\n  }\n",
        "  cpu_options {\n    core_count       = 2\n    threads_per_core = 1\n  }\n",
    );
}
#[test]
fn what_a_person_has_to_do() {
    for code in [
        "  cpu_core_count = 4\n  dynamic \"cpu_options\" {\n    for_each = []\n    content {}\n  }\n",
        "  cpu_core_count = 4\n  cpu_options {}\n  cpu_options {}\n",
        // Moved alone, the value would count again.
        "  cpu_core_count = 4\n  lifecycle {\n    ignore_changes = [ami, cpu_core_count]\n  }\n",
        // Alone it did nothing; in the block it would.
        "  cpu_threads_per_core = 1\n",
        "  cpu_core_count = max(1,\n  2)\n",
        "  cpu_core_count = 4 /* four */\n",
    ] {
        stays(code);
    }
    let one = "resource \"aws_instance\" \"a\" { cpu_core_count = 4 }\n";
    assert_eq!(patched(one), one);
    let j = ask_files(&[("main.tf.json", r#"{"resource":{"aws_instance":{"a":{"cpu_core_count":4}}}}"#)], ALL);
    assert_eq!((j.number_at("changed"), j.get("left").unwrap().items().len()), (0.0, 1));
    // An override file would push the block of the other file out.
    let two = [("main.tf", vm("  cpu_core_count = 4\n")), ("main_override.tf", vm("  cpu_threads_per_core = 1\n"))];
    let j = ask_files(&[(two[0].0, &two[0].1), (two[1].0, &two[1].1)], ALL);
    assert_eq!(j.number_at("changed"), 0.0, "{}", j.text_at("diff"));
}
#[test]
fn a_changed_name_inside_the_moved_value() {
    let code = "data \"aws_region\" \"r\" {}\n".to_string() + &vm("  cpu_core_count = length(data.aws_region.r.name) # x\n");
    let new = "data \"aws_region\" \"r\" {}\n".to_string() + &vm("  cpu_options {\n    core_count = length(data.aws_region.r.region) # x\n  }\n");
    assert_eq!(patched(&code), new);
}
/// With `count = 0` this never breaks, so it is a hint; the patch changes it like the others.
#[test]
fn a_name_that_perhaps_nobody_reads_is_changed_too() {
    let code = "variable \"n\" {}\ndata \"aws_region\" \"r\" { count = var.n }\noutput \"o\" { value = data.aws_region.r[*].name }\n";
    let j = ask_files(&[("main.tf", code)], r#"{"do":"upgrade","from":"5.9.0","to":"6"}"#);
    assert_eq!((places(&j, "breaks").len(), places(&j, "look").len(), count(&j, "patch")), (0, 1, 1));
    assert_eq!(patched(code), code.replace("].name", "].region"));
}
#[test]
fn a_block_that_works_today_needs_no_update() {
    let code = vm("  cpu_core_count = 4\n");
    for (from, now) in [("5.0.0", 0.0), ("5.9.0", 1.0)] {
        let j = ask_files(&[("main.tf", &code)], &format!("{{\"do\":\"patch\",\"from\":\"{from}\",\"to\":\"6\"}}"));
        assert_eq!(j.number_at("changed"), now, "from {from}");
    }
    let j = ask_files(&[("main.tf", &vm("  cpu_core_count = 4\n  cpu_options {\n    core_count = 2\n  }\n"))], r#"{"do":"upgrade","from":"5.9.0","to":"6"}"#);
    assert!(places(&j, "breaks")[0].contains("`cpu_options.core_count`, the new name, stands there already: take this one out."), "{:?}", places(&j, "breaks"));
}

#[test]
fn rules_that_can_be_opened() {
    let six = Version(6, 75, 0);
    for (old, new) in [
        ("~> 5.80", "~> 6.0"),
        ("~> 5.0", "~> 6.0"),
        ("~>5.0", "~>6.0"),
        ("~> 4", "~> 6"),
        (">= 5.0, < 6.0", ">= 5.0, < 7.0"),
        (">= 4.9.0, <6.0.0", ">= 4.9.0, <7.0.0"),
        (">=5,<6", ">=5,<7"),
        ("< 6.0, >= 5.31", "< 7.0, >= 5.31"),
    ] {
        assert_eq!(opened(old, six, None).as_deref(), Some(new), "{old}");
    }
    // Everything else is left: there a person has to say what is meant.
    for old in
        ["5.80.0", "= 5.80.0", "~> 5.80.0", "< 6.0", ">= 5.0, < 5.90", ">= 5.0, <= 6.0", "~> 5.0, >= 5.3", ">= 5.0, != 5.3.0, < 6.0", "> 5.0, < 6.0", "", "5.x"]
    {
        assert_eq!(opened(old, six, None), None, "{old}");
    }
    let from = |old, a, b, c| opened(old, six, Some(Version(a, b, c)));
    assert_eq!(from(">= 5.0, < 6.0", 6, 0, 0).as_deref(), Some(">= 6.0, < 7.0"));
    assert_eq!(from(">= 5.0, < 6.0", 5, 40, 0).as_deref(), Some(">= 5.40, < 7.0"));
    assert_eq!(from(">= 5.0, < 6.0", 6, 57, 1).as_deref(), Some(">= 6.57.1, < 7.0"));
    assert_eq!(from("~> 5.0", 6, 21, 0).as_deref(), Some("~> 6.21"));
    assert_eq!(from("~> 5.0", 6, 57, 1), None);
}
#[test]
fn the_rule_goes_with_the_update() {
    let rule = |r: &str| {
        format!(
            "terraform {{\n  required_providers {{\n    aws = {{\n      source  = \"hashicorp/aws\" # a\n      version = \"{r}\"       # b\n    }}\n  }}\n}}\n"
        )
    };
    let code = rule("~> 5.80") + &vm("  cpu_core_count = 4\n");
    let j = ask_files(&[("main.tf", &code)], ALL);
    // The rule is counted on its own: the pages say "6 of 8 places".
    assert_eq!((j.number_at("changed"), j.number_at("changed_now"), j.number_at("changed_rules")), (1.0, 1.0, 1.0));
    let new = j.get("files").unwrap().items()[0].text_at("text").to_string();
    assert!(new.contains("version = \"~> 6.0\"        # b\n"), "{new}");
    assert!(
        j.text_at("diff").starts_with("# The version rule in this patch belongs to the update to version 6.4.0 of the AWS provider.\n---"),
        "{}",
        j.text_at("diff")
    );
    // Today only the names go.
    let j = ask_files(&[("main.tf", &code)], &ALL.replace("true", "false"));
    assert_eq!((j.number_at("changed"), j.number_at("changed_rules"), j.get("later").unwrap().items().len()), (1.0, 0.0, 1));
    assert!(!j.text_at("diff").contains("6.0"));
    // A form that nobody may guess stays and is named.
    let j = ask_files(&[("main.tf", &rule("5.9.0"))], ALL);
    let left = j.get("left").unwrap().items();
    assert_eq!((j.number_at("changed_rules"), left.len(), left[0].text_at("level")), (0.0, 1, "rule"));
    // JSON and folders of others stay.
    let j = ask_files(&[("v.tf.json", r#"{"terraform":{"required_providers":{"aws":{"source":"hashicorp/aws","version":"~> 5.0"}}}}"#)], ALL);
    assert_eq!((j.number_at("changed_rules"), j.get("files").unwrap().items().len()), (0.0, 0));
}
/// A name that only the new version has must not stand beside a rule that lets the old one in.
#[test]
fn the_lower_end_goes_up_where_the_code_needs_it() {
    let rule = "terraform {\n  required_providers { aws = \">= 5.0, <6.0.0\" }\n}\n";
    let read = "data \"aws_region\" \"r\" {}\noutput \"o\" { value = data.aws_region.r.name }\n";
    let call = "module \"m\" { source = \"./m\" }\n";
    let a = |files: &[(&str, &str)]| {
        let j = ask_files(files, ALL);
        j.get("files").unwrap().items().iter().map(|f| f.text_at("text").to_string()).collect::<Vec<_>>().join("")
    };
    assert!(a(&[("a/v.tf", rule), ("a/m.tf", read)]).contains("\">= 6.0, <7.0.0\""));
    assert!(a(&[("v.tf", &format!("{rule}{call}")), ("m/m.tf", read)]).contains("\">= 6.0, <7.0.0\""));
    // The other folder has no such name.
    assert!(a(&[("a/v.tf", rule), ("b/m.tf", read)]).contains("\">= 5.0, <7.0.0\""));
}
#[test]
fn versions_that_were_taken_back_stand_in_the_facts() {
    let mut s = Session::default();
    s.set_lists(&list()).unwrap();
    s.add_facts(FACTS.as_bytes()).unwrap();
    s.add_file("main.tf", vm("  ami = \"x\"\n").into_bytes());
    let j = ask(&mut s, r#"{"do":"upgrade","to":"5"}"#);
    assert_eq!(j.get("roots").unwrap().items()[0].text_at("to"), "5.0.0");
    let j = ask(&mut s, r#"{"do":"upgrade","from":"5.0.0","to":"5.9.0"}"#);
    assert!(j.get("general").unwrap().items()[0].text_at("text").contains("Take 5.0.0."));
}
