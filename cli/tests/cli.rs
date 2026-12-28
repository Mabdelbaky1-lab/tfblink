//! The program from outside: exit codes, files, and the promise that nothing leaves this computer.
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&d);
    for (p, t) in files {
        let p = d.join(p);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, t).unwrap();
    }
    d
}
fn run(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let Output { status, stdout, stderr } = Command::new(env!("CARGO_BIN_EXE_tfblink")).args(args).current_dir(dir).output().unwrap();
    (status.code().unwrap(), String::from_utf8(stdout).unwrap(), String::from_utf8(stderr).unwrap())
}
const RULE: &str = "terraform {\n  required_providers {\n    aws = { source = \"hashicorp/aws\", version = \">= 5.0\" }\n  }\n}\n";

#[test]
fn exit_codes() {
    let d = folder(
        "codes",
        &[
            ("good/main.tf", "resource \"aws_eip\" \"a\" { domain = \"vpc\" }"),
            ("bad/main.tf", "resource \"aws_eip\" \"a\" { vpc = true }"),
            ("part/main.tf", "resource \"aws_eip\" \"a\" {}\nresource \"time_sleep\" \"b\" { x = 1 }"),
            ("none/x.txt", ""),
        ],
    );
    for (args, want) in [
        (&["check", "good"][..], 0),
        (&["check", "good", "--strict"], 0),
        (&["check", "bad"], 1),
        (&["upgrade", "6", "bad", "--from=5.100.0"], 1),
        (&["check", "bad", "--version", "5.100.0"], 0),
        (&["check", "part"], 0),
        (&["check", "part", "--strict"], 3),
        (&["check", "none"], 2),
        (&["check", "not-there"], 2),
        (&["upgrade", "99", "good"], 2),
        (&["dance"], 2),
        (&["check", "--loud"], 2),
        (&["--help"], 0),
        (&["--version"], 0),
        (&["versions"], 0),
        (&["history", "aws_eip"], 0),
        (&["history", "aws_epi"], 2),
    ] {
        let (code, out, err) = run(&d, args);
        assert_eq!(code, want, "{args:?}\n{out}{err}");
    }
}
/// One new name that stands in hundreds of blocks is one line, and nothing is left out in silence.
#[test]
fn the_life_of_a_resource_with_very_many_blocks_stays_short() {
    let d = folder("life", &[("x.txt", "")]);
    let (_, out, _) = run(&d, &["history", "aws_wafv2_web_acl"]);
    assert!(out.lines().count() < 60, "{} lines", out.lines().count());
    assert!(out.contains("5.22.0    rule.statement.xss_match_statement.field_to_match.ja3_fingerprint is new  ({ })  and in 395 more blocks\n"), "{out}");
    let (_, json, _) = run(&d, &["history", "aws_wafv2_web_acl", "--format", "json"]);
    assert_eq!(json.matches("field_to_match.ja3_fingerprint\"").count(), 396);
}
#[test]
fn the_patch_changes_files_only_when_asked() {
    let code = format!("{RULE}resource \"aws_eip\" \"a\" {{\r\n  vpc = true # keep me\r\n}}");
    let d = folder("patch", &[("main.tf", &code), ("big.bin", "x")]);
    let (exit, diff, _) = run(&d, &["patch", "6", "--from", "5.100.0"]);
    assert_eq!(exit, 0);
    assert!(diff.contains("-  vpc = true # keep me\r\n+  domain = \"vpc\" # keep me\r\n"), "{diff}");
    assert_eq!(fs::read_to_string(d.join("main.tf")).unwrap(), code);
    run(&d, &["patch", "6", "--from", "5.100.0", "--write"]);
    assert_eq!(fs::read_to_string(d.join("main.tf")).unwrap(), code.replace("vpc = true", "domain = \"vpc\""));
    assert_eq!(fs::read_dir(&d).unwrap().count(), 2, "no other file is left behind");
    // The diff is one that `patch` understands.
    fs::write(d.join("main.tf"), &code).unwrap();
    // On Windows it would change the line ends of the diff without `--binary`.
    let args: &[&str] = if cfg!(windows) { &["-p1", "-s", "--binary"] } else { &["-p1", "-s"] };
    let mut p = Command::new("patch").args(args).current_dir(&d).stdin(Stdio::piped()).spawn().unwrap();
    p.stdin.take().unwrap().write_all(diff.as_bytes()).unwrap();
    assert!(p.wait().unwrap().success());
    assert_eq!(fs::read_to_string(d.join("main.tf")).unwrap(), code.replace("vpc = true", "domain = \"vpc\""));
}
#[test]
fn code_from_standard_input() {
    let mut p =
        Command::new(env!("CARGO_BIN_EXE_tfblink")).args(["check", "-", "--format", "github"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    p.stdin.take().unwrap().write_all(b"resource \"aws_eip\" \"a\" { instnce = var.not_shown }").unwrap();
    let o = p.wait_with_output().unwrap();
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8(o.stdout).unwrap().starts_with("::error file=piece.tf,line=1"));
}
/// A folder that contains itself, a file that is no text, an unreadable one: said or skipped, never a stop.
#[test]
#[cfg(unix)]
fn strange_files() {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let d = folder("strange", &[("a/main.tf", "locals {}"), ("a/closed.tf", "locals {}"), (".terraform/providers/x/huge.tf", "((("), (".git/x.tf", "(((")]);
    symlink(&d, d.join("a/loop")).unwrap();
    fs::write(d.join("a/raw.tf"), [0xff, 0xfe, 0, 1]).unwrap();
    fs::set_permissions(d.join("a/closed.tf"), fs::Permissions::from_mode(0o0)).unwrap();
    let (code, out, err) = run(&d, &["check"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(
        out.contains("a/raw.tf:1:1")
            && out.contains("could not be opened: `a/closed.tf`")
            && out.contains("`a/loop`")
            && !out.contains("(((")
            && !out.contains("huge"),
        "{out}{err}"
    );
}
/// "Nothing leaves this computer": no part of the program can open a connection or start another program.
/// The core cannot, because it has no standard library; for the rest, the words for it may not stand in the source.
#[test]
fn nothing_can_be_sent() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let core = fs::read_to_string(root.join("core/src/lib.rs")).unwrap();
    assert!(core.contains("#![no_std]") && core.contains("#![forbid(unsafe_code)]"));
    fn all(d: &Path, o: &mut String) {
        for e in fs::read_dir(d).unwrap().flatten() {
            if e.path().is_dir() {
                all(&e.path(), o)
            } else {
                o.push_str(&fs::read_to_string(e.path()).unwrap())
            }
        }
    }
    let mut code = String::new();
    all(&root.join("core/src"), &mut code);
    assert!(!code.contains("extern crate std"));
    all(&root.join("cli/src"), &mut code);
    for word in ["std::net", "net::", "TcpStream", "UdpSocket", "process::Command", "Command::new", "extern \"C\"", "libc"] {
        assert!(!code.contains(word), "{word}");
    }
    for c in ["core", "cli", "web"] {
        let toml = fs::read_to_string(root.join(c).join("Cargo.toml")).unwrap();
        let used: Vec<&str> =
            toml.split("[dependencies]").nth(1).unwrap().lines().skip(1).take_while(|l| !l.starts_with('[')).filter(|l| !l.trim().is_empty()).collect();
        assert!(used.iter().all(|l| l.starts_with("tfblink-core")), "{c}: {used:?}");
    }
}
/// The same on a Mac with the network switched off for this one program.
#[test]
#[cfg(target_os = "macos")]
fn works_without_a_network() {
    let d = folder("offline", &[("main.tf", "resource \"aws_eip\" \"a\" { domain = \"vpc\" }")]);
    let o = Command::new("/usr/bin/sandbox-exec")
        .args(["-p", "(version 1)(allow default)(deny network*)(deny process-fork)", env!("CARGO_BIN_EXE_tfblink"), "upgrade", "6"])
        .current_dir(&d)
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
}

/// Pieces of code that look odd and are right, collected by somebody who wanted to provoke a false alarm. `compare` shows them to the official check too.
#[test]
fn odd_but_right() {
    let odd = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("proof/odd");
    let mut n = 0;
    for d in fs::read_dir(&odd).unwrap().flatten() {
        let (_, out, err) = run(&d.path(), &["check", "--all"]);
        assert!(!out.contains("BREAKS") && out.contains("Checked:"), "{:?}\n{out}{err}", d.file_name());
        n += 1;
    }
    assert!(n > 60, "{n}");
}
/// Links to folders are followed as Terraform does it, and modules above the given folder are read; a patch never touches those.
#[test]
#[cfg(unix)]
fn folders_that_lie_elsewhere() {
    let eip = "resource \"aws_eip\" \"a\" { vpc = true }";
    let d = folder("elsewhere", &[("shared/main.tf", eip), ("live/main.tf", "locals {}"), ("envs/prod/main.tf", "module \"n\" { source = \"../../shared\" }")]);
    std::os::unix::fs::symlink("../shared", d.join("live/net")).unwrap();
    std::os::unix::fs::symlink("nowhere.tf", d.join("live/gone.tf")).unwrap();
    let (code, out, _) = run(&d, &["check", "live"]);
    assert!(code == 1 && out.contains("live/net/main.tf:1") && out.contains("`live/gone.tf`"), "{out}");
    let (code, out, _) = run(&d.join("envs/prod"), &["upgrade", "6", "--from", "5.100.0"]);
    assert!(code == 1 && out.contains("Read too, because this code calls them: ../../shared"), "{out}");
    let (code, out, _) = run(&d.join("envs/prod"), &["patch", "6", "--from", "5.100.0", "--with-update", "--write", "--format", "json"]);
    assert!(code == 1 && out.contains("\"changed\":0") && out.contains("\"written\":false"), "{out}");
    assert_eq!(fs::read_to_string(d.join("shared/main.tf")).unwrap(), eip);
}
/// JSON was asked for, so JSON comes: about a patch that was written, and about every fault.
#[test]
fn json_for_programs() {
    let d = folder("json", &[("main.tf", "resource \"aws_eip\" \"a\" { vpc = true }")]);
    let (code, out, _) = run(&d, &["patch", "6", "--from", "5.100.0", "--write", "--format", "json"]);
    assert!(code == 0 && out.contains("\"written\":true") && fs::read_to_string(d.join("main.tf")).unwrap().contains("domain = \"vpc\""), "{out}");
    for (args, word) in [
        (&["upgrade", "9", "--format", "json"][..], "\"code\":\"version\""),
        (&["check", "none", "--format=json"], "\"code\":\"input\""),
        (&["patch", "6", "--format", "json", "--strict"], "\"code\":\"option\""),
    ] {
        let (code, out, err) = run(&d, args);
        assert!(code == 2 && out.starts_with("{\"error\"") && out.contains(word) && err.is_empty(), "{args:?} {out}{err}");
    }
    // Refused, not ignored.
    for args in
        [&["upgrade", "6", "--version", "5.3.0"][..], &["check", "--from", "5.3.0"], &["patch", "6", "--format", "markdown"], &["range", "--format", "sarif"]]
    {
        let (code, out, err) = run(&d, args);
        assert!(code == 2 && out.is_empty() && err.starts_with("tfblink: "), "{args:?} {out}{err}");
    }
}
/// Sixty folders with the same block: the sentence stands there once, and still no broken place is left out.
#[test]
fn the_same_break_in_many_folders() {
    let files: Vec<(String, &str)> = (0..12).map(|i| (format!("s{i:02}/main.tf"), "resource \"aws_eip\" \"a\" {\n  vpc = true\n}\n")).collect();
    let d = folder("many", &files.iter().map(|f| (&*f.0, f.1)).collect::<Vec<_>>());
    let (code, out, _) = run(&d, &["upgrade", "6", "--from", "5.100.0"]);
    assert_eq!((code, out.matches("is not an argument of").count()), (1, 1), "{out}");
    assert!(out.contains("BREAKS  12 places: ") && files.iter().all(|f| out.contains(&format!("        {}:2:3\n", f.0))), "{out}");
    assert_eq!(run(&d, &["upgrade", "6", "--from", "5.100.0", "--all"]).1.matches("is not an argument of").count(), 12);
}
/// A folder given with its whole address, as scripts do it: the patch still begins inside of the project and fits.
#[test]
fn a_whole_address_gives_a_patch_that_fits() {
    let d = folder("address", &[("live/main.tf", "resource \"aws_eip\" \"a\" {\n  vpc = true\n}\noutput \"o\" {\n  value = aws_eip.a.nothing\n}\n")]);
    let d = fs::canonicalize(d).unwrap();
    let (code, out, err) = run(&d, &["patch", "6", "--from", "5.100.0", d.join("live").to_str().unwrap()]);
    assert!(out.starts_with("--- a/live/main.tf\n+++ b/live/main.tf\n"), "{out}");
    // What was wrong before the step stays wrong, so it is named as well.
    assert!(code == 1 && err.contains("1 place is left for you:\nbreaks  live/main.tf:5"), "{code} {err}");
    assert!(run(&d, &["upgrade", "6", "--from", "5.100.0", d.to_str().unwrap()]).1.contains("live/main.tf:2:3"));
}
