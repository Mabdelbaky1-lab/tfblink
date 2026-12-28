//! From files to modules: which files belong together, what each module declares, who calls whom, and which version of the
//! provider counts for it.
use crate::{
    json,
    lists::{Field, Thing, Ty},
    syntax::*,
    version::{instead_of, Rule, Version},
};
use alloc::{
    borrow::ToOwned,
    boxed::Box,
    collections::{BTreeMap, BTreeSet},
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};

/// One file as it was given to us. The path uses `/` on every system.
pub struct File {
    pub path: String,
    pub text: Vec<u8>,
    /// Where each line starts.
    lines: Vec<u32>,
}
impl File {
    pub fn new(path: &str, text: Vec<u8>) -> File {
        let mut lines = vec![0];
        lines.extend(text.iter().enumerate().filter(|x| *x.1 == b'\n').map(|x| x.0 as u32 + 1));
        File { path: path.replace('\\', "/"), text, lines }
    }
    /// Line and column (counted in signs), both from 1.
    pub fn place(&self, at: u32) -> (usize, usize) {
        let line = self.lines.partition_point(|l| *l <= at).max(1);
        let start = self.lines[line - 1] as usize;
        let part = &self.text[start.min(self.text.len())..(at as usize).clamp(start, self.text.len())];
        (line, String::from_utf8_lossy(part).chars().filter(|c| *c != '\u{FEFF}').count() + 1)
    }
    /// The text of a line without its end.
    pub fn line(&self, n: usize) -> String {
        let start = self.lines.get(n - 1).copied().unwrap_or(0) as usize;
        let end = self.lines.get(n).map_or(self.text.len(), |e| *e as usize);
        String::from_utf8_lossy(&self.text[start..end]).trim_end_matches(['\n', '\r']).to_owned()
    }
    /// Lines with a line end, plus a last one without it.
    pub fn line_count(&self) -> usize {
        self.lines.len() - (self.lines.last().copied().unwrap_or(0) as usize == self.text.len()) as usize
    }
}

/// The name for a piece of code that somebody pastes: names that it does not declare are not called wrong.
pub const PIECE: &str = "piece.tf";

/// What we do with a file, seen from its name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    Code {
        json: bool,
        tofu: bool,
    },
    Lock,
    /// `.terraform/modules/modules.json`: where `init` has put modules of others.
    ModuleList,
    /// `terragrunt.hcl`: another tool that can write files into this folder.
    Generator,
    /// `aft-providers.jinja`, `main.tf.tmpl`: another tool makes code for this folder out of it.
    Template,
    /// Test files have rules of their own. They are counted and not checked.
    Test,
}
/// None: this file has nothing to do with us and is not read.
pub fn role(path: &str) -> Option<Role> {
    let path = path.replace('\\', "/");
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", &path));
    let hidden = |d: &str| d.split('/').any(|p| matches!(p, ".git" | "node_modules" | ".terragrunt-cache"));
    if hidden(dir) {
        return None;
    }
    if name == ".terraform.lock.hcl" {
        return Some(Role::Lock);
    }
    if name == "terragrunt.hcl" {
        return Some(Role::Generator);
    }
    let own = match dir.find(".terraform/").filter(|i| *i == 0 || dir.as_bytes()[i - 1] == b'/') {
        Some(i) => &dir[i + 11..],
        None if dir == ".terraform" || dir.ends_with("/.terraform") => return None,
        None => "",
    };
    if !own.is_empty() {
        if own == "modules" && name == "modules.json" {
            return Some(Role::ModuleList);
        }
        if !own.starts_with("modules/") {
            return None;
        }
    }
    if name.starts_with('.') || name.ends_with('~') || name.starts_with('#') && name.ends_with('#') {
        return None;
    }
    for end in [".tftest.hcl", ".tftest.json", ".tofutest.hcl", ".tofutest.json"] {
        if name.ends_with(end) {
            return Some(Role::Test);
        }
    }
    if is_template(name) {
        return Some(Role::Template);
    }
    for (end, json, tofu) in [(".tf", false, false), (".tofu", false, true), (".tf.json", true, false), (".tofu.json", true, true)] {
        if name.ends_with(end) {
            return Some(Role::Code { json, tofu });
        }
    }
    None
}

/// Templates out of which other tools write code. A `.tftpl` or `.tpl` alone is none: these hold texts that the code itself fills in.
fn is_template(name: &str) -> bool {
    let code = |e: &&str| name.strip_suffix(*e).is_some_and(|n| n.ends_with(".tf") || n.ends_with(".tofu"));
    [".jinja", ".jinja2", ".tpl.tf"].iter().any(|e| name.ends_with(e))
        || [".j2", ".tmpl", ".tpl", ".tftpl", ".template", ".erb", ".mustache", ".hbs"].iter().any(code)
}
/// The name of a file without the ending of the language.
fn stem(name: &str) -> &str {
    [".tf.json", ".tofu.json", ".tf", ".tofu"].iter().find_map(|e| name.strip_suffix(e)).unwrap_or(name)
}

#[derive(Debug, Clone)]
pub enum Target {
    /// Number of the module in the project.
    Here(usize),
    /// From a registry, Git or another address.
    Outside(String),
    /// A folder that is not among the files.
    Missing(String),
    /// The address is calculated.
    Computed,
}
#[derive(Debug)]
pub struct Variable {
    pub ty: Ty,
    pub needed: bool,
    pub at: Span,
}
/// What `required_providers` says about one name.
#[derive(Debug, Clone, Default)]
pub struct Required {
    pub source: Option<String>,
    pub rule: Option<(String, Span)>,
}
#[derive(Default)]
pub struct Module {
    /// Folder; "" is the top one.
    pub dir: String,
    pub files: Vec<usize>,
    /// Everything that stands in the files, with the override files already worked in.
    pub blocks: Vec<Block>,
    pub broken: Vec<(usize, Broken)>,
    /// `terragrunt.hcl` in the same folder: it can write more files here while it runs.
    pub generated: Vec<usize>,
    /// Templates in the same folder, see `Role::Template`.
    pub templates: Vec<usize>,
    /// Files with code that were given to us and could not be read.
    pub unread: usize,
    /// Read only because another folder calls it: it lies outside of what the person named, so nothing is written there.
    pub added: bool,
    /// Only a piece of code, without the files around it.
    pub is_piece: bool,
    /// Put there by `init`: code of others.
    pub foreign: bool,
    pub vars: BTreeMap<Box<str>, Variable>,
    pub outputs: BTreeSet<Box<str>>,
    /// Number of the block and of the argument.
    pub locals: BTreeMap<Box<str>, (usize, usize)>,
    /// (kind, type, name) and the number of the block; no number for a data source inside a `check` block.
    pub things: BTreeMap<(Thing, Box<str>, Box<str>), Option<usize>>,
    pub calls: BTreeMap<Box<str>, (usize, Target)>,
    pub required: BTreeMap<Box<str>, Required>,
    /// `aws.west`
    pub aliases: BTreeSet<String>,
    /// Rules from `provider "aws" { version = ... }`.
    pub old_rules: Vec<(Box<str>, String, Span)>,
    /// Declared twice: kind, name, place of the second one, place of the first one.
    pub twice: Vec<(&'static str, String, Span, Span)>,
    /// `.tf` files that a `.tofu` file with the same name replaces.
    pub replaced: Vec<usize>,
    /// Name of a provider, version and place in the lock file.
    pub locks: Vec<(String, Version, Span)>,
}
impl Module {
    /// Something could not be read, so nothing may be called missing here.
    pub fn is_whole(&self) -> bool {
        self.broken.is_empty() && self.generated.is_empty() && self.templates.is_empty() && self.unread == 0 && !self.is_piece
    }
    /// The full name of a provider: `hashicorp/aws` for `aws` when nothing else is written.
    pub fn provider(&self, local: &str) -> String {
        match self.required.get(local).and_then(|r| r.source.as_deref()) {
            Some(s) => plain_source(s),
            None => format!("hashicorp/{local}"),
        }
    }
}
/// Without the address of the registry, in small letters.
fn plain_source(s: &str) -> String {
    let s = s.trim().to_ascii_lowercase();
    for host in ["registry.terraform.io/", "registry.opentofu.org/"] {
        if let Some(rest) = s.strip_prefix(host) {
            return rest.to_owned();
        }
    }
    if s.contains('/') {
        s
    } else {
        format!("hashicorp/{s}")
    }
}

#[derive(Default)]
pub struct Project {
    pub files: Vec<File>,
    pub modules: Vec<Module>,
    /// Test files: seen, not checked.
    pub tests: Vec<usize>,
    /// What `with` was told.
    unread: Vec<String>,
    added: BTreeSet<String>,
}

impl Project {
    pub fn new(files: Vec<File>) -> Project {
        Project::with(files, &[], &BTreeSet::new())
    }
    /// `unread`: paths of files that nobody could read. `added`: folders that were read only because others call them.
    pub fn with(mut files: Vec<File>, unread: &[&str], added: &BTreeSet<String>) -> Project {
        files.sort_by(|a, b| a.path.cmp(&b.path));
        files.dedup_by(|a, b| a.path == b.path);
        let mut p = Project { files, unread: unread.iter().map(|u| u.to_string()).collect(), added: added.clone(), ..Project::default() };
        let mut dirs: BTreeMap<String, Vec<(usize, Role)>> = BTreeMap::new();
        let mut placed: BTreeMap<(String, String), String> = BTreeMap::new();
        for (i, f) in p.files.iter().enumerate() {
            let dir = f.path.rsplit_once('/').map_or("", |x| x.0).to_owned();
            match role(&f.path) {
                Some(Role::Test) => p.tests.push(i),
                Some(Role::ModuleList) => module_list(&f.path, &f.text, &mut placed),
                Some(r) => {
                    // The tool that fills in a template can also write into the folder above it.
                    if let (Role::Template, Some((above, _))) = (r, format!("/{dir}").rsplit_once('/').filter(|_| !dir.is_empty())) {
                        dirs.entry(above.trim_start_matches('/').to_owned()).or_default().push((i, r));
                    }
                    dirs.entry(dir).or_default().push((i, r))
                }
                None => {}
            }
        }
        let folder = |p: &str| p.rsplit_once('/').map_or("", |x| x.0).to_owned();
        let missing: Vec<String> = unread.iter().filter(|p| matches!(role(p), Some(Role::Code { .. }))).map(|p| folder(p)).collect();
        for (dir, l) in dirs {
            let unread = missing.iter().filter(|d| **d == dir).count();
            let mut m = Module { foreign: is_foreign(&dir), added: added.contains(&dir), unread, dir, ..Module::default() };
            p.read_module(&mut m, &l);
            // A folder with nothing but a lock file is no module.
            if !m.files.is_empty() {
                p.modules.push(m);
            }
        }
        let numbers: BTreeMap<String, usize> = p.modules.iter().enumerate().map(|(i, m)| (m.dir.clone(), i)).collect();
        for m in &mut p.modules {
            let mut calls = BTreeMap::new();
            for (i, b) in m.blocks.iter().enumerate().filter(|(_, b)| &*b.kind.text == "module" && b.labels.len() == 1) {
                let target = target(m, b, &numbers, &placed);
                calls.insert(b.labels[0].text.clone(), (i, target));
            }
            m.calls = calls;
        }
        p
    }

    /// The same project with other texts in its files.
    pub fn again(&self, files: Vec<File>) -> Project {
        Project::with(files, &self.unread.iter().map(|u| u.as_str()).collect::<Vec<_>>(), &self.added)
    }
    fn read_module(&self, m: &mut Module, files: &[(usize, Role)]) {
        let name = |i: usize| self.files[i].path.rsplit('/').next().unwrap_or("");
        let mut over = Vec::new();
        for (i, r) in files {
            let i = *i;
            let (json, tofu) = match r {
                Role::Code { json, tofu } => (*json, *tofu),
                Role::Generator => {
                    if String::from_utf8_lossy(&self.files[i].text).contains("generate") {
                        m.generated.push(i);
                    }
                    continue;
                }
                Role::Template => {
                    m.templates.push(i);
                    continue;
                }
                _ => {
                    m.locks = lock_file(&self.files[i].text, i as u32);
                    continue;
                }
            };
            m.files.push(i);
            m.is_piece |= self.files[i].path == PIECE;
            if !tofu {
                let (stem, json) = name(i).strip_suffix(".json").map_or((name(i), ""), |s| (s, ".json"));
                let other = format!("{}.tofu{json}", stem.strip_suffix(".tf").unwrap_or(stem));
                if files.iter().any(|(k, _)| name(*k) == other) {
                    m.replaced.push(i);
                    continue;
                }
            }
            let text = &self.files[i].text;
            let (body, broken) = if json { read_json(text, i as u32) } else { read_native(text, i as u32) };
            if let Some(b) = broken {
                m.broken.push((i, b));
            }
            // Only the ending goes: `eu.west_override.tf` is an override file, `x_override.auto.tf` is none (OpenTofu, parser_config_dir.go).
            let stem = stem(name(i));
            let blocks = body.blocks.into_iter().chain(body.attrs.into_iter().map(|a| {
                // An argument outside of every block. The check reports it as an unknown block.
                Block { kind: a.name.clone(), labels: vec![], body: Body::default(), span: a.name.span }
            }));
            if stem == "override" || stem.ends_with("_override") {
                over.extend(blocks);
            } else {
                m.blocks.extend(blocks);
            }
        }
        over.into_iter().for_each(|b| merge(&mut m.blocks, b));
        index(m);
    }
}
fn is_foreign(dir: &str) -> bool {
    dir.starts_with(".terraform/") || dir.contains("/.terraform/")
}

/// Works a block from an override file into the block that it belongs to.
/// The same rules as in OpenTofu (internal/configs/module_merge.go): arguments one by one, inner blocks all of one kind together.
fn merge(all: &mut Vec<Block>, new: Block) {
    let same =
        |b: &Block| b.kind.text == new.kind.text && b.labels.len() == new.labels.len() && b.labels.iter().zip(&new.labels).all(|(a, b)| a.text == b.text);
    let alias = |b: &Block| match b.body.attr("alias").map(|a| &a.value.kind) {
        Some(Kind::Text(t)) => t.clone(),
        _ => "".into(),
    };
    let whole = &*new.kind.text;
    let old = match whole {
        "moved" | "removed" | "import" | "check" => None,
        "locals" => {
            // Each value on its own, wherever it stands.
            for a in new.body.attrs {
                match all.iter_mut().filter(|b| &*b.kind.text == "locals").flat_map(|b| &mut b.body.attrs).find(|x| x.name.text == a.name.text) {
                    Some(x) => *x = a,
                    None => match all.iter_mut().find(|b| &*b.kind.text == "locals") {
                        Some(b) => b.body.attrs.push(a),
                        None => all.push(Block { kind: new.kind.clone(), labels: vec![], body: Body { attrs: vec![a], ..Body::default() }, span: new.span }),
                    },
                }
            }
            return;
        }
        "provider" => all.iter_mut().find(|b| same(b) && alias(b) == alias(&new)),
        _ => all.iter_mut().find(|b| same(b)),
    };
    let Some(old) = old else { return all.push(new) };
    merge_body(&mut old.body, new.body);
}
fn merge_body(old: &mut Body, new: Body) {
    for a in new.attrs {
        match old.attrs.iter_mut().find(|x| x.name.text == a.name.text) {
            Some(x) => *x = a,
            None => old.attrs.push(a),
        }
    }
    let of = |b: &Block| if &*b.kind.text == "dynamic" { b.label(0).to_string() } else { b.kind.text.to_string() };
    let kinds: BTreeSet<String> = new.blocks.iter().map(of).collect();
    let one_by_one = |k: &str| matches!(k, "lifecycle" | "required_providers");
    old.blocks.retain(|b| one_by_one(&of(b)) || !kinds.contains(&of(b)));
    for b in new.blocks {
        match old.blocks.iter_mut().find(|x| one_by_one(&b.kind.text) && x.kind.text == b.kind.text) {
            Some(x) => merge_body(&mut x.body, b.body),
            None => old.blocks.push(b),
        }
    }
}

/// Writes down what a module declares.
fn index(m: &mut Module) {
    let mut first: BTreeMap<(&'static str, String), Span> = BTreeMap::new();
    let mut twice = Vec::new();
    let mut note = |kind: &'static str, name: String, at: Span| match first.get(&(kind, name.clone())) {
        Some(f) => twice.push((kind, name, at, *f)),
        None => {
            first.insert((kind, name), at);
        }
    };
    for (i, b) in m.blocks.iter().enumerate() {
        let kind = &*b.kind.text;
        match (kind, b.labels.as_slice()) {
            ("resource" | "data" | "ephemeral", [t, n]) => {
                let thing = Thing::from_word(kind).unwrap_or(Thing::Resource);
                note(thing.word(), format!("{}.{}", t.text, n.text), n.span);
                m.things.insert((thing, t.text.clone(), n.text.clone()), Some(i));
            }
            ("variable", [n]) => {
                note("variable", n.text.to_string(), n.span);
                let ty = b.body.attr("type").map_or(Ty::Any, |a| type_of(&a.value));
                m.vars.insert(n.text.clone(), Variable { ty, needed: b.body.attr("default").is_none(), at: n.span });
            }
            ("output", [n]) => {
                note("output", n.text.to_string(), n.span);
                m.outputs.insert(n.text.clone());
            }
            ("module", [n]) => note("module", n.text.to_string(), n.span),
            ("locals", _) => {
                for (k, a) in b.body.attrs.iter().enumerate() {
                    // The same name twice in one block is reported as a repeated argument.
                    if !b.body.attrs[..k].iter().any(|x| x.name.text == a.name.text) {
                        note("local", a.name.text.to_string(), a.name.span);
                    }
                    m.locals.insert(a.name.text.clone(), (i, k));
                }
            }
            ("check", _) => {
                for d in b.body.blocks.iter().filter(|d| &*d.kind.text == "data" && d.labels.len() == 2) {
                    m.things.insert((Thing::Data, d.labels[0].text.clone(), d.labels[1].text.clone()), None);
                }
            }
            ("provider", [n]) => {
                if let Some(Attr { value: Expr { kind: Kind::Text(t), .. }, .. }) = b.body.attr("alias") {
                    m.aliases.insert(format!("{}.{t}", n.text));
                }
                if let Some(Attr { value: Expr { kind: Kind::Text(t), span }, .. }) = b.body.attr("version") {
                    m.old_rules.push((n.text.clone(), t.to_string(), *span));
                }
            }
            ("terraform", _) => {
                for a in b.body.blocks.iter().filter(|r| &*r.kind.text == "required_providers").flat_map(|r| &r.body.attrs) {
                    let r = m.required.entry(a.name.text.clone()).or_default();
                    match &a.value.kind {
                        Kind::Text(t) => r.rule = Some((t.to_string(), a.value.span)),
                        Kind::Object(l) => {
                            for (k, v) in l {
                                match (k, &v.kind) {
                                    (Key::Name(k), Kind::Text(t)) if &*k.text == "source" => r.source = Some(t.to_string()),
                                    (Key::Name(k), Kind::Text(t)) if &*k.text == "version" => r.rule = Some((t.to_string(), v.span)),
                                    (Key::Name(k), Kind::List(l)) if &*k.text == "configuration_aliases" => m.aliases.extend(l.iter().filter_map(dotted)),
                                    _ => {}
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    m.twice = twice;
}
/// `aws.west` as text, also when it stands in quotes.
pub fn dotted(e: &Expr) -> Option<String> {
    match &e.kind {
        Kind::Text(t) => Some(t.to_string()),
        Kind::Path(p) => {
            let mut s = p.root.text.to_string();
            for step in &p.steps {
                match &step.kind {
                    StepKind::Name(n) => {
                        s.push('.');
                        s.push_str(n);
                    }
                    // `aws.by_region[each.key]`
                    _ => break,
                }
            }
            Some(s)
        }
        _ => None,
    }
}

/// The type that stands behind `type =` in a variable. Whatever is not understood becomes "not known".
pub fn type_of(e: &Expr) -> Ty {
    match &e.kind {
        Kind::Path(p) if p.steps.is_empty() => simple_type(&p.root.text),
        // The old way, and JSON files: the type in quotes.
        Kind::Text(t) => match read_expr(t.as_bytes(), e.span) {
            Some(e) if !matches!(e.kind, Kind::Text(_)) => type_of(&e),
            _ => Ty::Any,
        },
        Kind::Call(c) => {
            let first = || c.args.first().map_or(Ty::Any, type_of);
            match (&*c.name.text, c.args.first().map(|a| &a.kind)) {
                ("list", _) => Ty::List(first().into()),
                ("set", _) => Ty::Set(first().into()),
                ("map", _) => Ty::Map(first().into()),
                ("optional", _) => first(),
                ("tuple", Some(Kind::List(l))) => Ty::Tuple(l.iter().map(type_of).collect::<Vec<_>>().into()),
                ("object", Some(Kind::Object(l))) => {
                    let mut o = Vec::new();
                    for (k, v) in l {
                        let Key::Name(n) = k else { return Ty::Any };
                        let optional = matches!(&v.kind, Kind::Call(c) if &*c.name.text == "optional");
                        o.push(Field { name: n.text.clone(), ty: type_of(v), optional });
                    }
                    Ty::Object(o.into())
                }
                _ => Ty::Any,
            }
        }
        _ => Ty::Any,
    }
}
fn simple_type(t: &str) -> Ty {
    match t {
        "string" => Ty::Text,
        "number" => Ty::Number,
        "bool" => Ty::Bool,
        "list" => Ty::List(Ty::Any.into()),
        "set" => Ty::Set(Ty::Any.into()),
        "map" => Ty::Map(Ty::Any.into()),
        _ => Ty::Any,
    }
}

/// `a/b` and `../c` make `a/c`. None: it leads out of the top folder.
fn join(dir: &str, way: &str) -> Option<String> {
    let mut l: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    // A path from the start of the disk keeps its first sign.
    let top = if dir.starts_with('/') { "/" } else { "" };
    for p in way.split('/') {
        match p {
            "" | "." => {}
            ".." if l.last().is_none_or(|x| *x == "..") => {
                if !top.is_empty() {
                    return None;
                }
                l.push("..");
            }
            ".." => {
                l.pop();
            }
            p => l.push(p),
        }
    }
    Some(format!("{top}{}", l.join("/")))
}
fn target(m: &Module, b: &Block, numbers: &BTreeMap<String, usize>, placed: &BTreeMap<(String, String), String>) -> Target {
    let Some(a) = b.body.attr("source") else { return Target::Computed };
    let Kind::Text(source) = &a.value.kind else { return Target::Computed };
    if source.starts_with("./") || source.starts_with("../") || matches!(&**source, "." | "..") {
        let dir = join(&m.dir, source);
        return match dir.as_ref().and_then(|d| numbers.get(d)) {
            Some(i) => Target::Here(*i),
            None => Target::Missing(dir.unwrap_or_else(|| source.to_string())),
        };
    }
    match placed.get(&(m.dir.clone(), b.label(0).to_string())).and_then(|d| numbers.get(d)) {
        Some(i) => Target::Here(*i),
        None => Target::Outside(source.to_string()),
    }
}
/// Reads where `init` has put modules: (folder of the caller, name of the call) and the folder of the module.
fn module_list(path: &str, text: &[u8], out: &mut BTreeMap<(String, String), String>) {
    let Ok(j) = json::read(text) else { return };
    let root = path.strip_suffix(".terraform/modules/modules.json").unwrap_or("").trim_end_matches('/');
    let l: BTreeMap<&str, &str> = j.get("Modules").map_or(&[][..], |m| m.items()).iter().map(|m| (m.text_at("Key"), m.text_at("Dir"))).collect();
    for (key, dir) in l.iter().filter(|x| !x.0.is_empty()) {
        let (parent, name) = key.rsplit_once('.').unwrap_or(("", key));
        let parent = if parent.is_empty() { Some(root.to_owned()) } else { l.get(parent).and_then(|d| join(root, d)) };
        if let (Some(p), Some(d)) = (parent, join(root, dir)) {
            out.entry((p, name.to_string())).or_insert(d);
        }
    }
}
fn lock_file(text: &[u8], file: u32) -> Vec<(String, Version, Span)> {
    let (body, _) = read_native(text, file);
    let one = |b: &Block| match b.body.attr("version").map(|a| &a.value) {
        Some(Expr { kind: Kind::Text(v), span }) => Some((plain_source(b.label(0)), Version::read(v)?, *span)),
        _ => None,
    };
    body.blocks.iter().filter(|b| &*b.kind.text == "provider").filter_map(one).collect()
}

/// How we know which version counts for a module.
#[derive(Clone, Debug, PartialEq)]
pub enum How {
    /// Said by the person.
    Given,
    /// From the lock file.
    Lock(Span),
    /// The newest version in the lists that the rules allow.
    Rules(String),
    /// No rule at all: the newest version in the lists, as `init` would take it.
    Newest,
    /// For a step to another version, without a lock file: the newest one before it that the rules allow.
    Before(String),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Known(Version, How),
    /// The version is known, but there is no list for it.
    NoList(Version, How),
    /// No version in the lists fits the rules.
    NothingFits(String),
    /// A rule could not be understood.
    Unclear(String),
}
impl Project {
    /// Modules that no other module of the project calls. Here the work of the plug-in starts.
    pub fn roots(&self) -> Vec<usize> {
        let mut called = BTreeSet::new();
        for (i, m) in self.modules.iter().enumerate() {
            called.extend(m.calls.values().filter_map(|c| if let Target::Here(k) = c.1 { Some(k).filter(|k| *k != i) } else { None }));
        }
        let mut roots: Vec<usize> = (0..self.modules.len()).filter(|i| !called.contains(i) && !self.modules[*i].foreign).collect();
        // Modules that call each other in a circle have no first one; so that nobody is forgotten, each of them counts.
        let mut seen = BTreeSet::new();
        roots.iter().for_each(|r| self.reach(*r, &mut seen));
        for i in 0..self.modules.len() {
            if !seen.contains(&i) && !self.modules[i].foreign {
                roots.push(i);
                self.reach(i, &mut seen);
            }
        }
        roots
    }
    /// A module and everything that it calls inside the project.
    pub fn reach(&self, i: usize, seen: &mut BTreeSet<usize>) {
        let mut todo = vec![i];
        while let Some(i) = todo.pop() {
            if seen.insert(i) {
                todo.extend(self.modules[i].calls.values().filter_map(|c| if let Target::Here(k) = c.1 { Some(k) } else { None }));
            }
        }
    }
    /// All rules about this provider in a module and in everything that it calls.
    pub fn rules(&self, root: usize, provider: &str) -> Vec<(String, Span)> {
        let mut seen = BTreeSet::new();
        self.reach(root, &mut seen);
        let mut l = Vec::new();
        for m in seen.iter().map(|i| &self.modules[*i]) {
            l.extend(m.required.iter().filter(|(n, _)| m.provider(n) == provider).filter_map(|(_, r)| r.rule.clone()));
            l.extend(m.old_rules.iter().filter(|r| m.provider(&r.0) == provider).map(|r| (r.1.clone(), r.2)));
        }
        l
    }
    /// `step`: the version that somebody wants to go to. Without a lock file nobody knows where they stand; then the step starts
    /// at the newest allowed version before the big step, because a rule such as `>= 5.0` would otherwise mean "already there".
    pub fn choose(
        &self,
        root: usize,
        provider: &str,
        given: Option<Version>,
        step: Option<Version>,
        known: &[Version],
        withdrawn: &[(Version, Version)],
    ) -> Choice {
        let stays = |v: Version| instead_of(v, withdrawn).is_none();
        let has = |v: Version, how| if known.contains(&v) { Choice::Known(v, how) } else { Choice::NoList(v, how) };
        if let Some(v) = given {
            return has(v, How::Given);
        }
        if let Some((_, v, at)) = self.modules[root].locks.iter().find(|l| l.0 == provider) {
            return has(*v, How::Lock(*at));
        }
        let rules = self.rules(root, provider);
        let mut texts: Vec<&str> = rules.iter().map(|r| r.0.trim()).collect();
        texts.sort();
        texts.dedup();
        let all = texts.join(", ");
        let mut read = Vec::new();
        for t in &texts {
            match Rule::read(t) {
                Some(r) => read.push(r),
                None => return Choice::Unclear(t.to_string()),
            }
        }
        // A rule for exactly one version says where the project stands, even when we have no list for it.
        if let Some(v) = read.iter().find_map(Rule::only).filter(|v| !known.contains(v) && read.iter().all(|r| r.allows(*v))) {
            return Choice::NoList(v, How::Rules(all));
        }
        if let Some(to) = step {
            let allowed = |v: &&Version| read.iter().all(|r| r.allows(**v)) && stays(**v);
            let before = |end: Version| known.iter().rev().filter(allowed).find(|v| **v < end);
            if let Some(v) = before(Version(to.0, 0, 0)).or_else(|| before(to)) {
                return Choice::Known(*v, How::Before(all));
            }
        }
        match known.iter().rev().find(|v| read.iter().all(|r| r.allows(**v)) && stays(**v)) {
            Some(v) if all.is_empty() => Choice::Known(*v, How::Newest),
            Some(v) => Choice::Known(*v, How::Rules(all)),
            None => Choice::NothingFits(all),
        }
    }
}
