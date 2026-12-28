//! The invented project harbour-map and the numbers that everybody has to give for it: program, page and action.
//! When one of them changes on purpose, change it here, in tools/try.mjs and in the texts that name it.
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn top() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}
fn run(folder: &Path, args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_tfblink")).args(args).args([".", "--format", "json"]).current_dir(folder).output().unwrap();
    (o.status.code().unwrap(), String::from_utf8(o.stdout).unwrap())
}
/// A number of the whole answer (each folder has counts of its own before it).
fn count(answer: &str, name: &str) -> u32 {
    let all = answer.rsplit("\"counts\":{").next().unwrap();
    let rest = all.split(&format!("\"{name}\":")).nth(1).unwrap_or_else(|| panic!("no {name} in {answer}"));
    rest[..rest.find(|c: char| !c.is_ascii_digit()).unwrap()].parse().unwrap()
}
fn counts<const N: usize>(answer: &str, names: [&str; N]) -> [u32; N] {
    names.map(|n| count(answer, n))
}
fn copy_folder(from: &Path, to: &Path, change: &dyn Fn(&str, String) -> String) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap().flatten() {
        let name = e.file_name().into_string().unwrap();
        if e.path().is_dir() {
            copy_folder(&e.path(), &to.join(&name), change);
        } else {
            fs::write(to.join(&name), change(&name, fs::read_to_string(e.path()).unwrap())).unwrap();
        }
    }
}
fn copy(name: &str, change: &dyn Fn(&str, String) -> String) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join("harbour-map").join(name);
    let _ = fs::remove_dir_all(&d);
    copy_folder(&top().join("harbour-map"), &d, change);
    d
}
fn unchanged(_: &str, text: String) -> String {
    text
}

#[test]
fn the_step_to_the_newest_version() {
    let (exit, a) = run(&top().join("harbour-map"), &["upgrade", "6.75.0"]);
    assert_eq!(counts(&a, ["breaks", "rule", "old", "look", "wrong_before"]), [4, 1, 4, 2, 0]);
    assert_eq!(counts(&a, ["names_checked", "names", "files", "lines"]), [451, 463, 18, 526]);
    assert_eq!(counts(&a, ["patch", "patch_now"]), [4, 1]);
    assert_eq!(a.split("\"general\":[").nth(1).unwrap().split(']').next().unwrap().matches("\"text\":").count(), 1, "one note for the whole project");
    assert_eq!(exit, 1);
}
#[test]
fn the_step_to_the_version_of_today() {
    let (exit, a) = run(&top().join("harbour-map"), &["upgrade", "5.100.0"]);
    assert_eq!((exit, count(&a, "breaks")), (0, 0));
}
#[test]
fn the_same_with_line_ends_of_windows() {
    let d = copy("windows", &|_, t| t.replace("\r\n", "\n").replace('\n', "\r\n"));
    let (exit, a) = run(&d, &["upgrade", "6.75.0"]);
    assert_eq!(counts(&a, ["breaks", "rule", "old", "look", "names_checked", "names", "patch"]), [4, 1, 4, 2, 451, 463, 4]);
    assert_eq!(exit, 1);
}
#[test]
fn after_the_patch_for_today_nothing_breaks_today() {
    let d = copy("today", &unchanged);
    run(&d, &["patch", "6", "--write"]);
    let (exit, a) = run(&d, &["check"]);
    assert_eq!((exit, count(&a, "breaks")), (0, 0));
}
#[test]
fn after_the_patch_with_the_update_only_what_needs_a_person_is_left() {
    let d = copy("update", &unchanged);
    run(&d, &["patch", "6", "--with-update", "--write"]);
    let (exit, a) = run(&d, &["upgrade", "6"]);
    assert_eq!(counts(&a, ["breaks", "old"]), [3, 1]);
    assert_eq!(exit, 1);
}
/// Renovate and Dependabot change the lock file and the rule first. Then nothing was "wrong already": it breaks because of this update.
#[test]
fn the_pull_request_of_a_robot() {
    let d = copy("robot", &|name, t| match name {
        ".terraform.lock.hcl" => t.replacen("\"5.100.0\"", "\"6.75.0\"", 1),
        "versions.tf" => t.replacen("~> 5.80", "~> 6.0", 1),
        _ => t,
    });
    let (exit, a) = run(&d, &["upgrade", "6.75.0"]);
    assert_eq!(counts(&a, ["breaks", "wrong_before", "look"]), [4, 0, 2]);
    assert!(a.contains("\"how_code\":\"arrived\""));
    assert_eq!(exit, 1);
}
