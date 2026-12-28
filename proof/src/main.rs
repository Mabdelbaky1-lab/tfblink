//! Attacks the engine.
//!   tfblink-proof plant LISTS VERSION COUNT FOLDER...    one mistake at a time in real code: how many are found?
//!   tfblink-proof variants LISTS VERSION COUNT FOLDER    the same mistakes as JSON lines {kind, file, text}, for the official check
//!   tfblink-proof damage LISTS SECONDS FOLDER...         random damage in code, lists, .zip and questions: does it ever stop? (cargo run --profile strict)
//!   tfblink-proof patches LISTS SECONDS FACTS FOLDER... mixed and damaged code: is it still code after the patch, with every comment in it?
//!   tfblink-proof columns LISTS FOLDER...            do we see the columns of `fmt` where code is formatted? The patch keeps them.
//!   tfblink-proof speed LISTS VERSION FOLDER...          times of the parts
//! Every folder is one project of its own.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    panic::{catch_unwind, AssertUnwindSafe},
    path::Path,
    time::{Duration, Instant},
};
use tfblink_core::{api::Session, check::*, facts::Facts, lists::Lists, project::*, syntax::*, upgrade::Room, version::Version};

type Texts = Vec<(String, Vec<u8>)>;
fn walk(d: &Path, out: &mut Texts) {
    let mut l: Vec<_> = fs::read_dir(d).unwrap().flatten().map(|e| e.path()).collect();
    l.sort();
    for p in l {
        if p.is_dir() {
            walk(&p, out);
        } else if role(&p.to_string_lossy()).is_some() {
            out.push((p.to_string_lossy().into_owned(), fs::read(&p).unwrap()));
        }
    }
}
/// Public projects are formatted almost everywhere, so nearly every group of lines has to look right to us.
fn columns(folders: &[String]) {
    let (mut all, mut good) = (0, 0);
    for d in folders {
        let mut l = Texts::new();
        walk(Path::new(d), &mut l);
        for (p, t) in l.iter().filter(|x| matches!(role(&x.0), Some(Role::Code { json: false, .. }))) {
            let (n, g) = tfblink_core::patch::columns_of(t);
            (all, good) = (all + n, good + g);
            if n - g > 3 {
                println!("  {} of {n} groups are not in columns: {p}", n - g);
            }
        }
    }
    println!("{good} of {all} groups of lines stand in the columns of fmt");
}
struct Random(u64);
impl Random {
    fn n(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % most.max(1) as u64) as usize
    }
}
fn project(t: &Texts) -> Project {
    Project::new(t.iter().map(|(p, t)| File::new(p, t.clone())).collect())
}

/// A place for a mistake: kind, file, bytes, and what to write there. None: a slip of the finger in the name.
struct Spot {
    kind: &'static str,
    project: usize,
    span: Span,
    new: Option<String>,
}
struct Finder<'a> {
    out: Vec<Spot>,
    project: usize,
    text: &'a dyn Fn(Span) -> String,
    /// Modules whose files are in the project.
    here: BTreeSet<String>,
}
impl Finder<'_> {
    fn add(&mut self, kind: &'static str, span: Span) {
        self.out.push(Spot { kind, project: self.project, span, new: None });
    }
    fn put(&mut self, kind: &'static str, span: Span, new: &str) {
        self.out.push(Spot { kind, project: self.project, span, new: Some(new.into()) });
    }
    fn body(&mut self, b: &Body, aws: bool, top: bool, dynamic: bool) {
        for a in &b.attrs {
            let own = matches!(&*a.name.text, "count" | "for_each" | "provider" | "depends_on");
            if aws && !(top && own) {
                self.add(if dynamic { "2 argument in a dynamic block" } else { "1 argument" }, a.name.span);
                match &a.value.kind {
                    Kind::Bool(_) => self.put("9 yes/no as another text", a.value.span, "\"yes\""),
                    Kind::Number(_) => self.put("8 text for a number", a.value.span, "\"many\""),
                    _ => {}
                }
                if let Kind::Object(l) = &a.value.kind {
                    for (k, _) in l {
                        if let Key::Name(n) = k {
                            if !matches!(&*a.name.text, "tags" | "tags_all") {
                                self.add("(name inside of a value { })", n.span);
                            }
                        }
                    }
                }
            }
            self.expr(&a.value);
        }
        for x in &b.blocks {
            let kind = &*x.kind.text;
            if kind == "dynamic" {
                if aws {
                    self.add("3 block", x.labels[0].span);
                }
                for c in &x.body.blocks {
                    self.body(&c.body, aws, false, true);
                }
                x.body.attr("for_each").iter().for_each(|a| self.expr(&a.value));
            } else if matches!(kind, "lifecycle" | "provisioner" | "connection") {
            } else {
                if aws {
                    self.add("3 block", x.kind.span);
                }
                self.body(&x.body, aws, false, dynamic);
            }
        }
    }
    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            Kind::Template(l) => self.parts(l),
            Kind::List(l) | Kind::Math(l) | Kind::Logic(l) => l.iter().for_each(|x| self.expr(x)),
            Kind::Object(l) => l.iter().for_each(|x| self.expr(&x.1)),
            Kind::For(f) => {
                self.expr(&f.over);
                f.result.iter().chain(&f.filter).for_each(|x| self.expr(x));
            }
            Kind::If(l) => l.iter().for_each(|x| self.expr(x)),
            Kind::Call(c) => {
                self.add("(function)", c.name.span);
                c.args.iter().for_each(|x| self.expr(x));
            }
            Kind::Steps(x) => self.expr(&x.0),
            Kind::Path(p) => {
                let name = |i: usize| p.steps.get(i).filter(|s| matches!(s.kind, StepKind::Name(_))).map(|s| s.span);
                match &*p.root.text {
                    "var" => {
                        name(0).into_iter().for_each(|s| self.add("5 variable", s));
                        name(1).into_iter().for_each(|s| self.add("(part of a variable)", s));
                    }
                    "local" => {
                        name(0).into_iter().for_each(|s| self.add("6 local value", s));
                        name(1).into_iter().for_each(|s| self.add("(part of a local value)", s));
                    }
                    "module" => {
                        name(0).into_iter().for_each(|s| self.add("(module)", s));
                        let here = name(0).is_some_and(|s| self.here.contains(&(self.text)(s)));
                        name(1)
                            .or(name(2))
                            .into_iter()
                            .for_each(|s| self.add(if here { "7 output of a module" } else { "(output of a module from elsewhere)" }, s));
                    }
                    "data" => {
                        if (self.text)(p.steps[0].span).starts_with("aws_") {
                            name(1).into_iter().for_each(|s| self.add("(name of a resource)", s));
                            name(2).or(name(3)).into_iter().for_each(|s| self.add("4 attribute that is read", s));
                        }
                    }
                    r if r.starts_with("aws_") && !p.steps.is_empty() => {
                        name(0).into_iter().for_each(|s| self.add("(name of a resource)", s));
                        name(1).or(name(2)).into_iter().for_each(|s| self.add("4 attribute that is read", s));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    fn parts(&mut self, l: &[Part]) {
        for p in l {
            match p {
                Part::Value(e) => self.expr(e),
                Part::If(e, a, b) => {
                    self.expr(e);
                    self.parts(a);
                    self.parts(b);
                }
                Part::For(f) => {
                    self.expr(&f.over);
                    self.parts(&f.body);
                }
                Part::Text => {}
            }
        }
    }
}
/// One letter twice, one left out, or two changed round.
fn slip(w: &str, g: &mut Random) -> Option<String> {
    let mut c: Vec<char> = w.chars().collect();
    if c.len() < 3 {
        return None;
    }
    let p = 1 + g.n(c.len() - 2);
    match g.n(3) {
        0 => c.insert(p, c[p]),
        1 => {
            c.remove(p);
        }
        _ => c.swap(p, p + 1),
    }
    Some(c.into_iter().collect::<String>()).filter(|n| n != w)
}

type Keys = BTreeMap<(Level, String), usize>;
fn find(lists: &Lists, version: Version, folders: &[String]) -> (Vec<Texts>, Vec<Spot>, Vec<Keys>) {
    let facts = Facts::default();
    let texts: Vec<Texts> = folders
        .iter()
        .map(|f| {
            let mut t = vec![];
            walk(Path::new(f), &mut t);
            t
        })
        .collect();
    let mut spots = vec![];
    let mut base = vec![];
    for (i, t) in texts.iter().enumerate() {
        let p = project(t);
        let text = |s: Span| String::from_utf8_lossy(&p.files[s.file as usize].text[s.start as usize..s.end as usize]).into_owned();
        let mut f = Finder { out: vec![], project: i, text: &text, here: BTreeSet::new() };
        for m in &p.modules {
            f.here = m.calls.iter().filter(|c| matches!(c.1 .1, Target::Here(_))).map(|c| c.0.to_string()).collect();
            for b in m.blocks.iter().filter(|b| !matches!(&*b.kind.text, "moved" | "removed" | "import")) {
                let aws = matches!(&*b.kind.text, "resource" | "data") && b.label(0).starts_with("aws_");
                if aws {
                    f.add("10 type of a resource", b.labels[0].span);
                    // A needed argument is taken out: its name becomes a comment.
                    let known = match (tfblink_core::lists::Thing::from_word(&b.kind.text), lists.number(version)) {
                        (Some(t), Some(v)) => lists.known(t, b.label(0), v),
                        _ => continue,
                    };
                    if let tfblink_core::lists::Known::Shape(s) = known {
                        for (n, _) in lists.shape(s).args.iter().filter(|a| a.1.required) {
                            if let Some(a) = b.body.attr(n).filter(|a| !matches!(a.value.kind, Kind::Template(_)) && text(a.value.span).lines().count() == 1) {
                                f.put("11 needed argument left out", Span { end: a.name.span.start, ..a.name.span }, "#");
                            }
                        }
                    }
                }
                if &*b.kind.text == "module" {
                    if let Some((_, Target::Here(_))) = m.calls.get(b.label(0)) {
                        b.body
                            .attrs
                            .iter()
                            .filter(|a| !matches!(&*a.name.text, "source" | "version" | "providers" | "count" | "for_each" | "depends_on"))
                            .for_each(|a| f.add("12 variable of a module", a.name.span));
                    }
                }
                f.body(&b.body, aws, true, false);
            }
        }
        spots.extend(f.out);
        let r = Room { project: &p, lists, facts: &facts };
        base.push(keys(&r.check(Some(version)).findings));
    }
    (texts, spots, base)
}
fn variants(lists: &Lists, version: Version, count: usize, folders: &[String]) {
    let (texts, spots, _) = find(lists, version, folders);
    let mut g = Random(7);
    for _ in 0..count {
        let s = &spots[g.n(spots.len())];
        let p = project(&texts[s.project]);
        let f = &p.files[s.span.file as usize];
        let (a, b) = (s.span.start as usize, s.span.end as usize);
        let Some(new) = s.new.clone().or_else(|| slip(&String::from_utf8_lossy(&f.text[a..b]), &mut g)) else { continue };
        let mut w = tfblink_core::json::Writer::default();
        w.open('{').key("kind").text(s.kind).key("file").text(&f.path).key("line").number(f.place(s.span.start).0);
        w.key("text").text(&String::from_utf8_lossy(&[&f.text[..a], new.as_bytes(), &f.text[b..]].concat())).close('}');
        println!("{}", w.out);
    }
}
fn plant(lists: &Lists, version: Version, count: usize, folders: &[String]) {
    let facts = Facts::default();
    let (texts, spots, base) = find(lists, version, folders);
    let kinds: BTreeSet<&str> = spots.iter().map(|s| s.kind).collect();
    let mut kinds: Vec<&str> = kinds.into_iter().collect();
    kinds.sort_by_key(|k| k.split(' ').next().and_then(|n| n.parse::<u32>().ok()).unwrap_or(99));
    let mut g = Random(0x9E37_79B9_7F4A_7C15);
    let mut all = (0, 0, 0);
    println!("{:<38}{:>8}{:>9}{:>9}{:>9}", "kind of mistake", "planted", "breaks", "look", "missed");
    for k in kinds {
        let l: Vec<&Spot> = spots.iter().filter(|s| s.kind == k).collect();
        let (mut n, mut found, mut look, mut missed) = (0, 0, 0, vec![]);
        for _ in 0..count {
            let s = l[g.n(l.len())];
            let p = project(&texts[s.project]);
            let path = p.files[s.span.file as usize].path.clone();
            let old = p.files[s.span.file as usize].text.clone();
            let (a, b) = (s.span.start as usize, s.span.end as usize);
            let was = String::from_utf8_lossy(&old[a..b]).into_owned();
            let Some(new) = s.new.clone().or_else(|| slip(&was, &mut g)) else { continue };
            let text = [&old[..a], new.as_bytes(), &old[b..]].concat();
            let p = Project::new(p.files.into_iter().map(|f| if f.path == path { File::new(&path, text.clone()) } else { f }).collect());
            let r = Room { project: &p, lists, facts: &facts }.check(Some(version));
            n += 1;
            let before = &base[s.project];
            let fresh: Vec<Level> = keys(&r.findings).into_iter().filter(|(k, n)| before.get(k).is_none_or(|b| n > b)).map(|(k, _)| k.0).collect();
            if fresh.contains(&Level::Breaks) {
                found += 1;
            } else if fresh.contains(&Level::Look) {
                look += 1;
            } else {
                missed.push(format!("{}: {was} -> {new}", path.rsplit('/').take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/")));
            }
        }
        println!("{k:<34}{n:>8}{found:>9}{look:>9}{:>9}  {}", missed.len(), missed.iter().take(3).cloned().collect::<Vec<_>>().join(" | "));
        if !k.starts_with('(') {
            all = (all.0 + n, all.1 + found, all.2 + look);
        }
    }
    println!("{:<38}{:>8}{:>9}{:>9}{:>9}", "all numbered kinds", all.0, all.1, all.2, all.0 - all.1 - all.2);
}
fn keys(l: &[Finding]) -> Keys {
    let mut m = BTreeMap::new();
    l.iter().for_each(|f| *m.entry((f.level, format!("{} {:?}", f.what.code, f.what.args))).or_insert(0) += 1);
    m
}

fn damage(lists: &[u8], seconds: u64, folders: &[String]) {
    if cfg!(panic = "abort") {
        eprintln!("In this build a stop cannot be caught: cargo run --offline --profile strict -p tfblink-proof -- damage ...");
        std::process::exit(2);
    }
    std::panic::set_hook(Box::new(|_| {}));
    let mut t = vec![];
    folders.iter().for_each(|f| walk(Path::new(f), &mut t));
    let mut g = Random(20261228);
    let signs: &[&[u8]] = &[
        b"{",
        b"}",
        b"[",
        b"]",
        b"(",
        b")",
        b"\"",
        b"${",
        b"%{",
        b"<<EOT\n",
        b"\n",
        b"\\",
        b"=",
        b"\0",
        b"\xff",
        b"*",
        b".",
        b"for ",
        b"dynamic \"x\" {",
        b"...",
        b"/*",
        b"\xef\xbb\xbf",
    ];
    let (mut n, mut stops, mut slowest) = (BTreeMap::new(), vec![], (Duration::ZERO, String::new()));
    let end = Instant::now() + Duration::from_secs(seconds);
    let facts = [&b"{\"form\":1,\"replacements\":[]}"[..]];
    while Instant::now() < end {
        let what = ["code", "code", "code", "code", "code", "code", "json", "lists", "zip", "question"][g.n(10)];
        let (path, text) = &t[g.n(t.len())];
        let mut d: Vec<u8> = match what {
            "lists" => lists.to_vec(),
            "zip" => zip(path, text),
            "question" => br#"{"do":"upgrade","from":"5.100.0","to":"6.75.0","lang":"ar","form":"json","all":true}"#.to_vec(),
            "json" => br#"{"resource":{"aws_eip":{"a":{"vpc":true,"tags":{"a":"${var.x[0].b}"},"timeouts":{"read":"1"}}}},"variable":{"x":{"type":"list(object({b=string}))"}},"output":{"o":[{"value":"${aws_eip.a.id}"}]}}"#.to_vec(),
            _ => text.clone(),
        };
        for _ in 0..1 + g.n(4) {
            if d.is_empty() {
                break;
            }
            let i = g.n(d.len());
            match g.n(5) {
                0 => d.truncate(i),
                1 => d[i] = g.n(256) as u8,
                2 => {
                    d.remove(i);
                }
                3 => {
                    let k = (i + g.n(200)).min(d.len());
                    d.drain(i..k);
                }
                _ => {
                    let s = signs[g.n(signs.len())];
                    d.splice(i..i, s.iter().copied());
                }
            }
        }
        let begin = Instant::now();
        let run = catch_unwind(AssertUnwindSafe(|| {
            let mut s = Session::default();
            if s.set_lists(if what == "lists" { &d } else { lists }).is_err() {
                return;
            }
            facts.iter().for_each(|f| s.add_facts(f).unwrap());
            match what {
                "zip" => {
                    s.add_zip(&d);
                }
                "json" => {
                    s.add_file("main.tf.json", d.clone());
                }
                "code" => {
                    s.add_file("main.tf", d.clone());
                }
                _ => {
                    s.add_file("main.tf", text.clone());
                }
            }
            if what == "question" {
                s.ask(&String::from_utf8_lossy(&d));
                return;
            }
            s.ask(r#"{"do":"upgrade","from":"5.100.0","to":"6.75.0"}"#);
            s.ask(r#"{"do":"range"}"#);
            s.ask(r#"{"do":"patch","from":"5.100.0","to":"6.75.0"}"#);
        }));
        let time = begin.elapsed();
        *n.entry(what).or_insert(0) += 1;
        if time > slowest.0 {
            slowest = (time, format!("{what} {path}"));
        }
        if run.is_err() {
            stops.push((what, d));
        }
    }
    println!("damaged and asked: {n:?}; stops: {}; slowest: {:?} ({})", stops.len(), slowest.0, slowest.1);
    for (i, (what, d)) in stops.iter().enumerate().take(5) {
        let f = std::env::temp_dir().join(format!("tfblink-stop-{i}-{what}"));
        fs::write(&f, d).unwrap();
        println!("  kept: {}", f.display());
    }
    if !stops.is_empty() {
        std::process::exit(1);
    }
}
/// Lines of a resource in any order, with comments, holes and odd ends, and real files with old names, both damaged a little. After the
/// patch the text must be as readable as before, no comment and no other line may be lost, and a second patch must find nothing more.
fn patches(lists: &[u8], seconds: u64, facts: &str, folders: &[String]) {
    let facts = fs::read(facts).unwrap();
    let mut t = vec![];
    folders.iter().for_each(|f| walk(Path::new(f), &mut t));
    t.retain(|x| x.0.ends_with(".tf") && [&b"cpu_"[..], b"aws_region", b"version"].iter().any(|w| x.1.windows(w.len()).any(|y| y == *w)));
    let parts = [
        "  cpu_core_count       = 4",
        "  cpu_threads_per_core = 1",
        "  cpu_core_count=var.n # n",
        "  cpu_threads_per_core = 2 // t",
        "  ami = \"x\"",
        "",
        "",
        "",
        "  # note",
        "  // other",
        "  /* long\n  one */",
        "  cpu_options {\n    amd_sev_snp = \"on\" # sev\n  }",
        "  cpu_options { core_count = 2 }",
        "  cpu_options {}",
        "  user_data            = <<EOT\ncpu_core_count = 4 # text\nEOT",
        "  tags = {\n    a   = 1 # a\n    bcd = 2 # b\n  }",
        "  lifecycle {\n    ignore_changes = [ami]\n  }",
        "  key_name = data.aws_region.r.name # r",
        "  cpu_core_count = length(data.aws_region.r.name)",
        "  tenancy              = \"default\" # t",
        "\tcpu_core_count = 1",
    ];
    let mut g = Random(77);
    let end = Instant::now() + Duration::from_secs(seconds);
    let (mut n, mut changed, mut bad) = (0, 0, 0);
    while Instant::now() < end && bad < 5 {
        n += 1;
        let mut d = if g.n(4) > 0 {
            let l: Vec<&str> = (0..1 + g.n(9)).map(|_| parts[g.n(parts.len())]).collect();
            format!("data \"aws_region\" \"r\" {{}}\nresource \"aws_instance\" \"a\" {{\n{}\n}}\n", l.join("\n")).into_bytes()
        } else {
            t[g.n(t.len())].1.clone()
        };
        if g.n(4) == 0 {
            d = String::from_utf8_lossy(&d).replace('\n', "\r\n").into_bytes();
        }
        if g.n(4) == 0 {
            let i = g.n(d.len());
            d.splice(i..i, [&b"#"[..], b" ", b"\n", b"{", b"}", b"\"", b"\t", b"/*"].get(g.n(8)).unwrap().iter().copied());
        }
        let patch = |text: &[u8]| {
            let mut s = Session::default();
            s.set_lists(lists).unwrap();
            s.add_facts(&facts).unwrap();
            s.add_file("main.tf", text.to_vec());
            let a = s.ask(r#"{"do":"patch","from":"5.100.0","to":"6.75.0","with_update":true}"#);
            let j = tfblink_core::json::read(a.as_bytes()).unwrap();
            let new = j.get("files").and_then(|f| f.items().first().map(|f| f.text_at("text").to_string()));
            new.map_or(text.to_vec(), String::into_bytes)
        };
        let new = match catch_unwind(AssertUnwindSafe(|| patch(&d))) {
            Ok(new) => new,
            Err(_) => {
                bad += 1;
                println!("STOP\n{}", String::from_utf8_lossy(&d));
                continue;
            }
        };
        if new == d || std::str::from_utf8(&d).is_err() {
            continue;
        }
        changed += 1;
        let broken = |t: &[u8]| read_native(t, 0).1.map(|b| b.fault);
        // Every line without its spaces, but for the lines that may change.
        let lines = |t: &[u8]| {
            let mut m: BTreeMap<String, i32> = BTreeMap::new();
            for l in String::from_utf8_lossy(t).lines() {
                let l: String = l.split_whitespace().collect();
                if !l.is_empty() {
                    *m.entry(l).or_default() += 1;
                }
            }
            m
        };
        let (a, b) = (lines(&d), lines(&new));
        let may = ["cpu_", "name", "version", "aws=", "core_count", "tags_all", "}", "role", "vpc", "bucket", "acl", "key"];
        let lost: Vec<_> = a.iter().filter(|(l, n)| b.get(*l).copied().unwrap_or(0) < **n && !may.iter().any(|w| l.contains(w))).collect();
        let notes = |m: &BTreeMap<String, i32>| m.iter().map(|(l, n)| (l.matches('#').count() + l.matches("//").count()) as i32 * n).sum::<i32>();
        let ends = |t: &[u8]| t.windows(2).filter(|w| w[1] == b'\n' && w[0] != b'\r').count() == 0;
        if broken(&d) != broken(&new) || !lost.is_empty() || notes(&a) != notes(&b) || ends(&d) != ends(&new) || patch(&new) != new {
            bad += 1;
            println!(
                "BAD {:?} -> {:?}, lost {lost:?}\n--- before\n{}\n--- after\n{}",
                broken(&d),
                broken(&new),
                String::from_utf8_lossy(&d),
                String::from_utf8_lossy(&new)
            );
        }
    }
    println!("{n} texts, {changed} of them changed by the patch, {bad} bad");
}
/// A .zip with one file, not packed.
fn zip(path: &str, text: &[u8]) -> Vec<u8> {
    let name = path.trim_start_matches('/').as_bytes();
    let size = (text.len() as u32).to_le_bytes();
    let mut o = b"PK\x03\x04\x14\0\0\0\0\0\0\0\0\0\0\0\0\0".to_vec();
    for x in [&size[..], &size, &(name.len() as u16).to_le_bytes(), &[0, 0], name, text] {
        o.extend_from_slice(x);
    }
    let at = o.len() as u32;
    o.extend_from_slice(b"PK\x01\x02\x14\0\x14\0\0\0\0\0\0\0\0\0\0\0\0\0");
    for x in [&size[..], &size, &(name.len() as u16).to_le_bytes(), &[0; 12], &[0; 4], name] {
        o.extend_from_slice(x);
    }
    let long = o.len() as u32 - at;
    o.extend_from_slice(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
    for x in [&long.to_le_bytes()[..], &at.to_le_bytes(), &[0, 0]] {
        o.extend_from_slice(x);
    }
    o
}

fn speed(lists: &[u8], version: Version, folders: &[String]) {
    let mut t = vec![];
    folders.iter().for_each(|f| walk(Path::new(f), &mut t));
    let ms = |d: Duration| d.as_secs_f64() * 1e3;
    let best = |f: &mut dyn FnMut()| {
        (0..7)
            .map(|_| {
                let b = Instant::now();
                f();
                b.elapsed()
            })
            .min()
            .unwrap()
    };
    let l = Lists::open(lists).unwrap();
    let facts = Facts::default();
    println!(
        "open the lists       {:>8.2} ms",
        ms(best(&mut || {
            Lists::open(lists).unwrap();
        }))
    );
    let newest = l.versions().len() - 1;
    println!(
        "unpack one version   {:>8.2} ms",
        ms(best(&mut || {
            let l = Lists::open(lists).unwrap();
            for t in tfblink_core::lists::THINGS {
                for n in l.names(t, newest).map(String::from).collect::<Vec<_>>() {
                    if let tfblink_core::lists::Known::Shape(s) = l.known(t, &n, newest) {
                        l.shape(s);
                    }
                }
            }
        }))
    );
    println!(
        "read {:>4} files      {:>8.2} ms",
        t.len(),
        ms(best(&mut || {
            project(&t);
        }))
    );
    let p = project(&t);
    let r = Room { project: &p, lists: &l, facts: &facts };
    println!(
        "check                {:>8.2} ms",
        ms(best(&mut || {
            r.check(Some(version));
        }))
    );
    println!(
        "upgrade from oldest  {:>8.2} ms",
        ms(best(&mut || {
            r.upgrade(Some(l.versions()[0]), version);
        }))
    );
    println!(
        "range                {:>8.2} ms",
        ms(best(&mut || {
            r.range(Some(version));
        }))
    );
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let bytes = fs::read(&a[1]).unwrap();
    match a[0].as_str() {
        "plant" => plant(&Lists::open(&bytes).unwrap(), Version::read(&a[2]).unwrap(), a[3].parse().unwrap(), &a[4..]),
        "variants" => variants(&Lists::open(&bytes).unwrap(), Version::read(&a[2]).unwrap(), a[3].parse().unwrap(), &a[4..]),
        "patches" => patches(&bytes, a[2].parse().unwrap(), &a[3], &a[4..]),
        "damage" => damage(&bytes, a[2].parse().unwrap(), &a[3..]),
        "columns" => columns(&a[2..]),
        "speed" => speed(&bytes, Version::read(&a[2]).unwrap(), &a[3..]),
        x => panic!("{x} is not known"),
    }
}
