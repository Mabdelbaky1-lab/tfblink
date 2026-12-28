//! The command line around the engine: finds the files, asks one question, prints the answer.
//! It opens no connection, and it writes only with `patch --write`.
use std::{
    collections::BTreeSet,
    fs,
    io::{IsTerminal, Read, Write},
    path::{Component, Path, PathBuf},
    process::ExitCode,
};
use tfblink_core::{
    api::Session,
    json::{self, Json, Writer},
    project::{role, PIECE},
};

/// All lists, inside the program.
static LISTS: &[u8] = include_bytes!("../../data/lists.bin.gz");
static FACTS: [&[u8]; 2] = [include_bytes!("../../data/replacements.json"), include_bytes!("../../data/hints.json")];

const HELP: &str = "\
tfblink: which lines of your Terraform or OpenTofu code break before you update the AWS provider

  tfblink check [FOLDER...]            wrong names, missing arguments, references to nothing
  tfblink upgrade TO [FOLDER...]       what breaks, what is old and what to look at, from today's version to TO
  tfblink range [FOLDER...]            the oldest and the newest version that this code fits without a change
  tfblink patch TO [FOLDER...]         writes the new names that already work today (shows a diff; --write changes the files)
  tfblink history NAME                 everything that changed in one resource: tfblink history aws_eip
  tfblink versions                     the versions in the lists

  FOLDER is this folder when nothing is given; a .zip works too, and - reads a piece of code from standard input.
  TO: 6, 6.20, 6.20.0 or latest.

  --version V          check, range: this version instead of the one in the lock file or in the version rules
  --from V             upgrade, patch: the version of today
  --format F           text, json, github (notes beside the lines of a pull request),
                       markdown (a report for a comment or a summary), sarif
  --strict             exit code 3 when something could not be checked, or a name stands in none of the lists
  --all                show every place
  --with-update        patch: also the changes that work only together with the update
  --write              patch: change the files
  --lists FILE         other lists than the ones inside of this program

Exit codes: 0 nothing breaks, 1 something breaks, 2 it could not be done, 3 only with --strict: not everything is known.
Nothing leaves this computer: the program has all lists inside and opens no connection.
";

#[derive(Default)]
struct Args {
    words: Vec<String>,
    version: String,
    from: String,
    form: String,
    lists: String,
    strict: bool,
    all: bool,
    write: bool,
    with_update: bool,
}
fn args() -> Result<Args, String> {
    let mut a = Args::default();
    let mut l = std::env::args_os().skip(1).map(|x| x.to_string_lossy().into_owned());
    while let Some(x) = l.next() {
        let (name, mut own) = match x.split_once('=').filter(|_| x.starts_with("--")) {
            Some((n, v)) => (n.to_string(), Some(v.to_string())),
            None => (x.clone(), None),
        };
        let mut value = || own.take().or_else(|| l.next()).ok_or(format!("{name} needs a value"));
        match name.as_str() {
            "--version" if a.words.is_empty() => a.words.push("--version".into()),
            "--version" => a.version = value()?,
            "--from" => a.from = value()?,
            "--format" => a.form = value()?,
            "--lists" => a.lists = value()?,
            "--strict" => a.strict = true,
            "--all" => a.all = true,
            "--write" => a.write = true,
            "--with-update" => a.with_update = true,
            "-h" | "--help" => a.words.insert(0, "help".into()),
            n if n.starts_with('-') && n != "-" => return Err(format!("{n} is not known; tfblink --help shows all options")),
            _ => a.words.push(x),
        }
    }
    Ok(a)
}

/// What went wrong: a word for programs, a sentence for people.
struct Fault(&'static str, String);
impl From<String> for Fault {
    fn from(t: String) -> Self {
        Fault("input", t)
    }
}
impl From<&str> for Fault {
    fn from(t: &str) -> Self {
        Fault("input", t.into())
    }
}
fn main() -> ExitCode {
    let l: Vec<String> = std::env::args_os().skip(1).map(|x| x.to_string_lossy().into_owned()).collect();
    let json = l.iter().any(|x| x == "--format=json") || l.windows(2).any(|x| x[0] == "--format" && x[1] == "json");
    match run() {
        Ok(code) => ExitCode::from(code),
        // Whoever asked for JSON gets JSON, also about a fault: the same form as the engine's own.
        Err(Fault(code, e)) if json => {
            let mut w = Writer::default();
            w.open('{').key("error").open('{').key("code").text(code).key("text").text(&e).close('}').key("exit").number(2).close('}');
            let _ = print(&(w.out + "\n"));
            ExitCode::from(2)
        }
        Err(Fault(_, e)) => {
            eprintln!("tfblink: {e}");
            ExitCode::from(2)
        }
    }
}
/// An option that does not belong to the command is refused: silently ignored, it would be taken for heard.
fn fitting(a: &Args, what: &str) -> Result<(), Fault> {
    let step = matches!(what, "upgrade" | "patch");
    for (given, fits, text) in [
        (a.write, what == "patch", "--write belongs to patch"),
        (a.with_update, what == "patch", "--with-update belongs to patch"),
        (
            !a.version.is_empty(),
            matches!(what, "check" | "range"),
            if step {
                "--version belongs to check and range; the version of today is --from"
            } else {
                "--version belongs to check and range"
            },
        ),
        (
            !a.from.is_empty(),
            step,
            if matches!(what, "check" | "range") {
                "--from belongs to upgrade and patch; here it is --version"
            } else {
                "--from belongs to upgrade and patch"
            },
        ),
        (a.strict, matches!(what, "check" | "upgrade"), "--strict belongs to check and upgrade"),
    ] {
        if given && !fits {
            return Err(Fault("option", text.into()));
        }
    }
    let forms: &[&str] = if matches!(what, "check" | "upgrade") {
        &["text", "json", "github", "markdown", "sarif"]
    } else {
        &["text", "json"]
    };
    if !a.form.is_empty() && !forms.contains(&a.form.as_str()) {
        return Err(Fault("form", format!("{what} has no form {}; it has {}", a.form, forms.join(", "))));
    }
    Ok(())
}
fn run() -> Result<u8, Fault> {
    let a = args()?;
    let mut words = a.words.iter();
    let what = words.next().map_or("help", |w| w.as_str());
    match what {
        "help" => return Ok(print(HELP).map(|_| 0)?),
        "--version" => return Ok(print(&format!("tfblink {}\n", env!("CARGO_PKG_VERSION"))).map(|_| 0)?),
        "check" | "upgrade" | "range" | "patch" | "history" | "versions" => {}
        w => return Err(Fault("option", format!("{w} is not known; tfblink --help shows everything"))),
    }
    fitting(&a, what)?;
    let mut s = Session::default();
    let own;
    let lists = if a.lists.is_empty() {
        LISTS
    } else {
        own = fs::read(&a.lists).map_err(|e| format!("{}: {e}", a.lists))?;
        &own
    };
    s.set_lists(lists)?;
    for f in FACTS {
        s.add_facts(f)?;
    }
    let mut q = Writer::default();
    q.open('{').key("do").text(what).key("version").text(&a.version).key("from").text(&a.from).key("strict").yes(a.strict).key("all").yes(a.all);
    q.key("with_update").yes(a.with_update);
    let form = if a.form.is_empty() { "text" } else { &a.form };
    match what {
        "upgrade" | "patch" => {
            q.key("to").text(words.next().ok_or(format!("{what}: to which version? For example: tfblink {what} 6"))?);
        }
        "history" => {
            q.key("name").text(words.next().ok_or("history: of what? For example: tfblink history aws_eip")?);
        }
        _ => {}
    }
    if !matches!(what, "patch" | "versions") {
        q.key("form").text(form);
    }
    q.close('}');
    if !matches!(what, "history" | "versions") {
        let given: Vec<PathBuf> = words.map(PathBuf::from).collect();
        let folders = if given.is_empty() { vec![PathBuf::from(".")] } else { given };
        for f in &folders {
            take(&mut s, f)?;
        }
        take_called(&mut s);
    }
    let answer = s.ask(&q.out);
    let j = json::read(answer.as_bytes()).map_err(|_| "the answer cannot be read")?;
    if let Some(e) = j.get("error") {
        let code = ["version", "no_files", "not_read", "no_type", "form", "question", "no_lists"].into_iter().find(|c| *c == e.text_at("code"));
        return Err(Fault(code.unwrap_or("input"), e.text_at("text").to_string()));
    }
    let exit = j.number_at("exit") as u8;
    match j.get("text").and_then(Json::text) {
        Some(t) => print(&color(t))?,
        None if what == "patch" => {
            // First the files, then the answer: it says what really happened.
            let written = a.write && write_all(&j)?;
            if form == "json" {
                print(&format!("{},\"written\":{written}}}\n", &answer[..answer.len() - 1]))?;
            } else {
                patch(&j, a.write)?;
            }
        }
        None if what == "versions" && form == "text" => print(&versions(&j))?,
        None => print(&(answer + "\n"))?,
    }
    Ok(exit)
}
/// A closed pipe (`| head`) is no fault.
fn print(t: &str) -> Result<(), String> {
    match std::io::stdout().lock().write_all(t.as_bytes()) {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => Err(e.to_string()),
        _ => Ok(()),
    }
}
/// A little color, only for eyes: never into a file or a pipe, and not when NO_COLOR is set.
fn color(t: &str) -> String {
    if !std::io::stdout().is_terminal() || std::env::var_os("NO_COLOR").is_some() {
        return t.to_string();
    }
    let paint = |l: &str| {
        for (word, c) in [("BREAKS", "31;1"), ("RULE  ", "35;1"), ("old   ", "33"), ("look  ", "36"), ("note  ", "36")] {
            if let Some(rest) = l.strip_prefix(word) {
                return format!("\x1b[{c}m{word}\x1b[0m{rest}");
            }
        }
        l.to_string()
    };
    t.split('\n').map(paint).collect::<Vec<_>>().join("\n")
}

// ---- files ----

fn take(s: &mut Session, p: &Path) -> Result<(), String> {
    let fault = |e: std::io::Error| format!("{}: {e}", p.display());
    if p.as_os_str() == "-" {
        let mut text = Vec::new();
        std::io::stdin().lock().take(tfblink_core::api::LARGEST_FILE as u64 + 1).read_to_end(&mut text).map_err(fault)?;
        s.add_file(PIECE, text);
        return Ok(());
    }
    let meta = fs::metadata(p).map_err(fault)?;
    if meta.is_dir() {
        return walk(s, p, &mut Vec::new());
    }
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        return s.add_zip(&fs::read(p).map_err(fault)?).map(|_| ()).ok_or(format!("{} is not a .zip", p.display()));
    }
    read(s, p)
}
/// `above`: the real places of the folders that lead here, so that a link cannot lead in a circle.
fn walk(s: &mut Session, dir: &Path, above: &mut Vec<PathBuf>) -> Result<(), String> {
    let l = match fs::read_dir(dir) {
        Ok(l) => l,
        Err(e) if above.is_empty() => return Err(format!("{}: {e}", dir.display())),
        // One folder that may not be opened is said, and the rest goes on.
        Err(_) => {
            s.not_read(&plain(dir), "closed");
            return Ok(());
        }
    };
    let real = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    // Terraform follows links to folders and files, so they are followed here too.
    if above.contains(&real) || above.len() > 100 {
        s.not_read(&plain(dir), "link");
        return Ok(());
    }
    above.push(real);
    let mut l: Vec<_> = l.flatten().collect();
    l.sort_by_key(|e| e.file_name());
    for e in l {
        let (p, name) = (e.path(), e.file_name());
        match fs::metadata(&p) {
            Ok(m) if m.is_dir() => {
                // `.terraform/providers` holds the big plug-ins.
                let skip = matches!(name.to_str(), Some(".git" | "node_modules" | ".terragrunt-cache")) || name == "providers" && dir.ends_with(".terraform");
                if !skip {
                    walk(s, &p, above)?;
                }
            }
            Ok(m) if m.is_file() => read(s, &p)?,
            // A link to nothing. Where its name does not say that it is code, it may have been a folder.
            Err(_) if role(&plain(&p)).is_some() || p.extension().is_none() && e.file_type().is_ok_and(|t| t.is_symlink()) => s.not_read(&plain(&p), "link"),
            _ => {}
        }
    }
    above.pop();
    Ok(())
}
/// Local modules that lie outside of the given folder (`../../modules/net`): only their own files, and what they call themselves.
fn take_called(s: &mut Session) {
    let mut seen = BTreeSet::new();
    loop {
        let new: Vec<String> = s.called_folders().into_iter().filter(|d| seen.insert(d.clone())).collect();
        if new.is_empty() {
            return;
        }
        for d in new {
            let Ok(l) = fs::read_dir(if d.is_empty() { "." } else { &d }) else { continue };
            s.add_called(&d);
            let mut l: Vec<_> = l.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
            l.sort();
            for p in l {
                let _ = read(s, &p);
            }
        }
    }
}
/// The path as the engine wants it: with `/`, and without `./` in front.
fn plain(p: &Path) -> String {
    let mut o = String::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::RootDir => o.push('/'),
            c => {
                if !o.is_empty() && !o.ends_with('/') {
                    o.push('/');
                }
                o.push_str(&c.as_os_str().to_string_lossy());
            }
        }
    }
    o
}
fn read(s: &mut Session, p: &Path) -> Result<(), String> {
    let path = plain(p);
    if role(&path).is_none() {
        return Ok(());
    }
    let mut text = Vec::new();
    // One byte more than allowed is enough to see that a file is too large.
    let most = tfblink_core::api::LARGEST_FILE as u64 + 1;
    match fs::File::open(p).and_then(|f| f.take(most).read_to_end(&mut text)) {
        Ok(_) => {
            s.add_file(&path, text);
        }
        // Named in the answer, under "Not checked".
        Err(_) => s.not_read(&path, "closed"),
    }
    Ok(())
}

// ---- answers with a form of their own ----

fn versions(j: &Json) -> String {
    let l = j.get("lists");
    let at = |k: &str| l.map_or("", |l| l.text_at(k)).to_string();
    let count = l.map_or(0.0, |l| l.number_at("count"));
    let mut o = format!("{count} versions of {}, from {} to {}\nmade on {} from {}\n\n", at("provider"), at("oldest"), at("newest"), at("date"), at("source"));
    for v in j.get("versions").map_or(&[][..], Json::items) {
        let part = if v.yes("complete") { "" } else { "  (not all types)" };
        o.push_str(&format!("{:<10}{:>6} types{part}\n", v.text_at("version"), v.number_at("types")));
    }
    o
}
/// Writes the changed files. Nothing is written when one of them holds bytes that are no text: writing it back would damage them.
fn write_all(j: &Json) -> Result<bool, Fault> {
    let files = j.get("files").map_or(&[][..], Json::items);
    for path in files.iter().map(|f| f.text_at("file")) {
        let old = fs::read(path).map_err(|e| format!("{path}: {e}"))?;
        if std::str::from_utf8(&old).is_err() {
            return Err(Fault("not_utf8", format!("{path} is not written in UTF-8, nothing was changed")));
        }
    }
    for f in files {
        let path = f.text_at("file");
        save(Path::new(path), f.text_at("text")).map_err(|e| Fault("write", format!("{path}: {e}")))?;
    }
    Ok(!files.is_empty())
}
fn patch(j: &Json, write: bool) -> Result<(), String> {
    let list = |k: &str| j.get(k).map_or(&[][..], Json::items);
    let places = |n: usize| format!("{n} {}", if n == 1 { "place" } else { "places" });
    let (done, later, left, now) = (list("done").len(), list("later"), list("left"), j.number_at("changed_now") as usize);
    let (to, from) = (j.text_at("to"), j.text_at("from"));
    let today = if from.is_empty() { "the version of today" } else { from };
    // The warning stands above the patch, not below it.
    if done > now {
        eprintln!("{} of these changes work only together with version {to}. With {today} they break: update the provider in the same step.", done - now);
    } else if done > 0 {
        eprintln!("These changes already work with {today}, so they can go in before the update.");
    }
    if !write {
        print(j.text_at("diff"))?;
    }
    let files = list("files").len();
    let what = if write { "changed" } else { "to change; --write does it" };
    eprintln!("{} in {files} {} {what}.", places(done), if files == 1 { "file" } else { "files" });
    if !later.is_empty() {
        eprintln!(
            "{} more {} can be changed only together with the update to {to}: --with-update adds them.",
            later.len(),
            if later.len() == 1 { "place" } else { "places" }
        );
    }
    eprintln!(
        "{} left for you{}",
        if left.len() == 1 { "1 place is".into() } else { format!("{} places are", left.len()) },
        if left.is_empty() { "." } else { ":" }
    );
    for l in left {
        eprintln!("{}  {}:{}  {}", if l.text_at("level") == "breaks" { "breaks" } else { "old   " }, l.text_at("file"), l.number_at("line"), l.text_at("text"));
    }
    Ok(())
}
/// First beside the old file, then in its place, so that a stop in the middle leaves the old one whole.
fn save(p: &Path, text: &str) -> std::io::Result<()> {
    let p = fs::canonicalize(p)?;
    let new = p.with_extension("tfblink-new");
    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(&new)?;
    let done = f
        .write_all(text.as_bytes())
        .and_then(|_| f.sync_all())
        .and_then(|_| fs::set_permissions(&new, fs::metadata(&p)?.permissions()))
        .and_then(|_| fs::rename(&new, &p));
    if done.is_err() {
        let _ = fs::remove_file(&new);
    }
    done
}
