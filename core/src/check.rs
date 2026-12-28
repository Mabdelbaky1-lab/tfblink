//! Compares one module with the lists of one version. The rules that are not in the lists follow OpenTofu (MPL-2.0):
//! internal/tofu/evaluate_valid.go, internal/configs/configschema/validate_traversal.go, internal/lang/blocktoattr.
//!
//! One principle everywhere: only what cannot be right is reported. Whatever is not known has the type `Any`, and about `Any`
//! nothing is said.
use crate::{
    facts::{Do, Facts, How, Replacement},
    lists::*,
    near::nearest,
    project::*,
    syntax::*,
    version::Version,
    words::{clean, Say},
};
use alloc::{
    boxed::Box,
    collections::{BTreeMap, BTreeSet},
    format,
    rc::Rc,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use core::cell::RefCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// It cannot work with this version.
    Breaks,
    /// The version rule in the code stands in the way.
    Rule,
    /// It works, but the provider calls it deprecated.
    Old,
    /// A person has to look at it.
    Look,
}
/// Which name of the provider a finding is about. Replacements and patches start from here.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct About {
    pub thing: Thing,
    pub name: String,
    /// `block.argument`
    pub path: String,
    pub read: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub span: Span,
    pub level: Level,
    pub what: Say,
    pub more: Vec<Say>,
    pub about: Option<About>,
}
/// Something that was not checked, and why.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Skip {
    pub why: &'static str,
    /// Belongs to the whole reason, for example the version.
    pub args: Vec<String>,
    /// One example or member: a type, a module, a file.
    pub item: String,
    pub span: Option<Span>,
    /// How many names of the code this concerns.
    pub names: usize,
}

/// A place where a hint could matter: see `upgrade`.
#[derive(Default)]
pub struct Checked {
    pub findings: Vec<Finding>,
    pub skips: Vec<Skip>,
    /// Names compared with something.
    pub names: usize,
    /// Every attribute of the provider that the code reads: what for the hints.
    pub reads: BTreeSet<(About, Span)>,
}

/// Which version is meant, or why none is.
#[derive(Clone, Debug)]
pub enum Against {
    /// The number of the version. `true`: only assumed, because the code names none and this is the end of our lists. The real
    /// one may be newer and know more names.
    Version(usize, bool),
    Nothing(Skip),
}

enum Each {
    /// This block has no `for_each`.
    Missing,
    Value(Ty),
}
/// What the names mean at the place that is being read.
struct Around {
    names: Vec<(Box<str>, Ty)>,
    each: Each,
    count: bool,
    /// The resource that `self` means. None: `self` does not work here.
    own: Option<Ty>,
    /// Inside the content of a `dynamic` block. OpenTofu reads the values there only when the block is really made, so a wrong
    /// reference can stay asleep for years.
    asleep: u32,
    /// Inside `try` or `can`: a missing part may be intended.
    trying: u32,
    /// Inside one side of a condition, which may have asked before whether a part is there. That can be so for the objects of
    /// people, never for the attributes of the provider or the outputs of a module.
    chosen: u32,
}
impl Default for Around {
    fn default() -> Self {
        Around { names: vec![], each: Each::Missing, count: false, own: None, asleep: 0, trying: 0, chosen: 0 }
    }
}
/// Which block is being compared.
struct At<'a> {
    thing: Thing,
    name: &'a str,
    /// `aws_vpc.main` or `aws_vpc.main.timeouts`
    shown: String,
    path: String,
}
impl At<'_> {
    fn inner(&self, name: &str) -> At<'_> {
        At { thing: self.thing, name: self.name, shown: format!("{}.{name}", self.shown), path: joined(&self.path, name) }
    }
}
fn joined(a: &str, b: &str) -> String {
    if a.is_empty() {
        b.to_string()
    } else {
        format!("{a}.{b}")
    }
}

pub struct Check<'a> {
    project: &'a Project,
    lists: &'a Lists,
    facts: &'a Facts,
    m: &'a Module,
    against: &'a Against,
    out: Checked,
    around: Around,
    locals: BTreeMap<&'a str, Option<Ty>>,
    /// What the outputs of called modules are. Shared with the checks that find this out; `None` while one is being read.
    outputs: Outputs,
    quiet: u32,
    /// How many modules lie above this one.
    deep: u32,
}
type Outputs = Rc<RefCell<BTreeMap<(usize, String), Option<Ty>>>>;

/// Checks one module of the project.
pub fn check(project: &Project, module: usize, lists: &Lists, facts: &Facts, against: &Against) -> Checked {
    let m = &project.modules[module];
    let mut c = Check {
        project,
        lists,
        facts,
        m,
        against,
        out: Checked::default(),
        around: Around::default(),
        locals: BTreeMap::new(),
        outputs: Outputs::default(),
        quiet: 0,
        deep: 0,
    };
    c.module();
    // Not a single variable is declared, but several are used: more likely a file was not given to us than that all are wrong.
    let unknown = |f: &Finding| f.what.code == "no_variable";
    let n = c.out.findings.iter().filter(|f| unknown(f)).count();
    if m.vars.is_empty() && n > 1 {
        let first = c.out.findings.iter().filter(|f| unknown(f)).map(|f| f.span).min().unwrap_or_default();
        c.out.findings.retain(|f| !unknown(f));
        c.say(Level::Look, first, "no_variables", &[&n.to_string()]);
    }
    // The same thing can be found on two ways.
    c.out.findings.sort();
    c.out.findings.dedup_by(|a, b| a.span == b.span && a.what == b.what);
    c.out
}

impl<'a> Check<'a> {
    fn say(&mut self, level: Level, span: Span, code: &'static str, args: &[&str]) -> Option<&mut Finding> {
        if self.quiet > 0 {
            return None;
        }
        let asleep = self.around.asleep > 0 && level == Level::Breaks;
        let (level, more) = if asleep { (Level::Look, vec![Say::new("when_used", &[])]) } else { (level, vec![]) };
        self.out.findings.push(Finding { span, level, what: said(code, args), more, about: None });
        self.out.findings.last_mut()
    }
    /// The same, with the most similar name behind it.
    fn say_near<'x>(&mut self, level: Level, span: Span, code: &'static str, args: &[&str], all: impl Iterator<Item = &'x str>) {
        let near = nearest(args[0], all).map(|n| Say::new("did_you_mean", &[n]));
        if let Some(f) = self.say(level, span, code, args) {
            f.more.extend(near);
        }
    }
    fn skip(&mut self, why: &'static str, args: &[&str], item: &str, span: Option<Span>, names: usize) {
        if self.quiet == 0 {
            self.out.skips.push(Skip { why, args: args.iter().map(|a| a.to_string()).collect(), item: one_line(item), span, names });
        }
    }
    fn count_name(&mut self) {
        self.out.names += (self.quiet == 0) as usize;
    }
    fn file(&self, s: Span) -> &'a str {
        &self.project.files[s.file as usize].path
    }
    fn quietly<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.quiet += 1;
        let r = f(self);
        self.quiet -= 1;
        r
    }
    /// Runs with other meanings of the names and puts the old ones back.
    fn with<T>(&mut self, around: Around, f: impl FnOnce(&mut Self) -> T) -> T {
        let old = core::mem::replace(&mut self.around, around);
        let r = f(self);
        self.around = old;
        r
    }
    fn with_names<T>(&mut self, names: Vec<(Box<str>, Ty)>, f: impl FnOnce(&mut Self) -> T) -> T {
        let n = self.around.names.len();
        self.around.names.extend(names);
        let r = f(self);
        self.around.names.truncate(n);
        r
    }

    // ---- the module ----

    fn module(&mut self) {
        let m = self.m;
        for i in &m.generated {
            self.skip("skip_generated", &[], &self.project.files[*i].path.clone(), None, 0);
        }
        for (file, b) in &m.broken {
            let span = Span { file: *file as u32, start: b.at, end: b.at + 1 };
            // `{{ name }}` and `<% name %>`: the file becomes code only after another tool has filled it.
            let line = self.project.files[*file].line(self.project.files[*file].place(b.at).0);
            let template = ["{{", "{%", "<%", "<<["].iter().any(|t| line.contains(t));
            self.say(if template { Level::Look } else { Level::Breaks }, span, if template { "a_template" } else { b.fault.code() }, &[]);
            self.skip("skip_broken", &[], self.file(span), Some(span), 0);
        }
        for i in &m.templates {
            self.skip("skip_template", &[], &format!("`{}`", self.project.files[*i].path), None, 0);
        }
        for i in &m.replaced {
            self.skip("skip_replaced", &[], &self.project.files[*i].path.clone(), None, 0);
        }
        for (kind, name, at, first) in &m.twice {
            let (line, _) = self.project.files[first.file as usize].place(first.start);
            let place = format!("{}:{line}", self.file(*first));
            self.say(Level::Breaks, *at, "declared_twice", &[&format!("@{kind}"), name, &place]);
        }
        for b in &m.blocks {
            self.top(b);
        }
    }
    fn top(&mut self, b: &Block) {
        let kind = &*b.kind.text;
        let labels = match kind {
            "resource" | "data" | "ephemeral" => 2,
            "variable" | "output" | "module" | "provider" | "check" => 1,
            "locals" | "terraform" => 0,
            "moved" | "removed" | "import" | "language" | "symbols" | "action" | "required_providers" | "list" => return self.other_block(b),
            _ => {
                let known =
                    ["resource", "data", "ephemeral", "variable", "output", "module", "provider", "check", "locals", "terraform", "moved", "removed", "import"];
                self.say_near(Level::Look, b.kind.span, "unknown_block", &[kind], known.into_iter());
                return;
            }
        };
        if b.labels.len() != labels {
            self.say(Level::Breaks, b.kind.span, "labels", &[kind, &labels.to_string(), &b.labels.len().to_string()]);
            return;
        }
        match kind {
            "locals" => {
                self.twice(&b.body, "locals");
                for a in &b.body.attrs {
                    self.eval(&a.value);
                }
            }
            "variable" => self.variable(b),
            "output" => {
                self.settings(
                    b,
                    &["description", "value", "sensitive", "ephemeral", "deprecated", "type", "depends_on"],
                    &["precondition", "postcondition"],
                    &["type", "depends_on"],
                );
                self.depends_on(&b.body);
                if b.body.attr("value").is_none() {
                    self.say(Level::Breaks, b.kind.span, "missing_argument", &["value", &format!("output.{}", b.label(0))]);
                }
            }
            "module" => self.call(b),
            "resource" | "data" | "ephemeral" => self.resource(b),
            "check" => {
                for x in &b.body.blocks {
                    if &*x.kind.text == "data" && x.labels.len() == 2 {
                        self.resource(x);
                    } else {
                        self.loose(&x.body);
                    }
                }
            }
            "provider" => self.provider(b),
            _ => {}
        }
    }
    fn other_block(&mut self, b: &Block) {
        if &*b.kind.text != "import" {
            // Their names are not compared with anything yet, so they are counted as not checked.
            let kind = if b.labels.is_empty() {
                format!("`{}`", b.kind.text)
            } else {
                format!("`{} \"{}\"`", b.kind.text, clean(b.label(0)))
            };
            return self.skip("skip_block", &[], &kind, Some(b.kind.span), count_names(&b.body).max(1));
        }
        let (around, _) = self.repeated(&b.body);
        if let Some(a) = b.body.attr("provider") {
            self.alias(&a.value);
        }
        if let Some(a) = b.body.attr("to") {
            self.import_to(&a.value, b);
        }
        self.with(around, |s| {
            for a in ["id", "identity"].into_iter().filter_map(|n| b.body.attr(n)) {
                s.eval(&a.value);
            }
        });
    }
    /// `to = module.net["a"].aws_eip.nat[0]`: the type has to exist. The resource itself may still be missing, because
    /// `plan -generate-config-out` can write it.
    fn import_to(&mut self, e: &Expr, b: &Block) {
        let read = match &e.kind {
            Kind::Text(t) => read_expr(t.as_bytes(), e.span),
            _ => None,
        };
        let Kind::Path(p) = &read.as_ref().unwrap_or(e).kind else { return };
        let mut names: Vec<(&str, Span)> = vec![(&p.root.text, p.root.span)];
        names.extend(p.steps.iter().filter_map(|s| if let StepKind::Name(n) = &s.kind { Some((&**n, s.span)) } else { None }));
        let mut names = &names[..];
        while names.len() > 2 && names[0].0 == "module" {
            names = &names[2..];
        }
        let (name, at) = names[0];
        let local = b.body.attr("provider").and_then(|a| dotted(&a.value)).unwrap_or_else(|| name.split('_').next().unwrap_or("").to_string());
        let full = self.m.provider(local.split('.').next().unwrap_or(""));
        if full != self.lists.provider {
            let own = self.lists.provider.clone();
            return self.skip("skip_other_provider", &[&own], &full, Some(at), 1);
        }
        match self.against {
            Against::Nothing(k) => self.skip(k.why, &k.args.iter().map(|a| a.as_str()).collect::<Vec<_>>(), "", Some(at), 1),
            Against::Version(v, _) => match self.lists.known(Thing::Resource, name, *v) {
                Known::No => {
                    self.count_name();
                    let to = At { thing: Thing::Resource, name, shown: name.to_string(), path: String::new() };
                    self.about(Level::Breaks, at, "no_resource", &[name], &to, "", false);
                    let near = nearest(name, self.lists.names(Thing::Resource, *v));
                    self.never_seen(near);
                }
                Known::Unsure => self.skip("skip_type", &[&self.lists.versions()[*v].to_string()], &format!("`{name}`"), Some(at), 1),
                _ => self.count_name(),
            },
        }
    }
    fn twice(&mut self, b: &Body, shown: &str) {
        for (i, a) in b.attrs.iter().enumerate() {
            if b.attrs[..i].iter().any(|x| x.name.text == a.name.text) {
                self.say(Level::Breaks, a.name.span, "argument_twice", &[&a.name.text, shown]);
            }
        }
    }
    /// A block that belongs to the language. Its names may be newer than this tool, so an unknown one is only a hint.
    fn settings(&mut self, b: &Block, attrs: &[&str], blocks: &[&str], not_values: &[&str]) {
        let shown = if b.labels.is_empty() {
            b.kind.text.to_string()
        } else {
            format!("{}.{}", b.kind.text, b.label(0))
        };
        self.twice(&b.body, &shown);
        for a in &b.body.attrs {
            self.count_name();
            if !attrs.contains(&&*a.name.text) {
                self.say_near(Level::Look, a.name.span, "unknown_setting", &[&a.name.text, &shown], attrs.iter().copied());
            } else if !not_values.contains(&&*a.name.text) {
                self.eval(&a.value);
            }
        }
        for x in &b.body.blocks {
            self.count_name();
            if !blocks.contains(&&*x.kind.text) {
                self.say_near(Level::Look, x.kind.span, "unknown_setting", &[&x.kind.text, &shown], blocks.iter().copied());
            } else {
                self.loose(&x.body);
            }
        }
    }
    fn variable(&mut self, b: &Block) {
        self.settings(
            b,
            &["type", "default", "description", "sensitive", "ephemeral", "nullable", "const", "deprecated"],
            &["validation"],
            &["type", "default"],
        );
        if let Some(t) = b.body.attr("type") {
            self.type_words(&t.value);
            if let Some(d) = b.body.attr("default") {
                let ty = type_of(&t.value);
                self.fits(&d.value, &ty, "default", &format!("var.{}", b.label(0)), None);
            }
        }
    }
    /// Finds words in a type that are no types.
    fn type_words(&mut self, e: &Expr) {
        match &e.kind {
            Kind::Path(p) if p.steps.is_empty() => {
                if !["string", "number", "bool", "any", "list", "map", "set"].contains(&&*p.root.text) {
                    self.say_near(Level::Breaks, e.span, "bad_type", &[&p.root.text], ["string", "number", "bool", "any"].into_iter());
                }
            }
            Kind::Call(c) => match (&*c.name.text, c.args.first().map(|a| &a.kind)) {
                ("list" | "set" | "map" | "optional", _) => {
                    if let Some(a) = c.args.first() {
                        self.type_words(a);
                    }
                }
                ("tuple", Some(Kind::List(l))) => l.iter().for_each(|x| self.type_words(x)),
                ("object", Some(Kind::Object(l))) => l.iter().for_each(|x| self.type_words(&x.1)),
                ("tuple" | "object", _) => {}
                (w, _) => self.say_near(Level::Look, c.name.span, "unknown_function", &[w], ["list", "set", "map", "object", "tuple", "optional"].into_iter()),
            },
            _ => {}
        }
    }

    /// `count` and `for_each` of a block: what the names inside mean. Also reads both values.
    fn repeated(&mut self, b: &Body) -> (Around, bool) {
        let mut a = Around::default();
        let mut any = false;
        if let Some(c) = b.attr("count") {
            let t = self.eval(&c.value);
            self.kind_of(&c.value, &t, &Ty::Number, "count", "count", None);
            a.count = true;
            any = true;
        }
        if let Some(c) = b.attr("for_each") {
            let t = self.eval(&c.value);
            a.each = Each::Value(member(&t));
            any = true;
        }
        (a, any)
    }
    fn depends_on(&mut self, b: &Body) {
        let Some(a) = b.attr("depends_on") else { return };
        let Kind::List(l) = &a.value.kind else { return };
        for e in l {
            self.reference(e);
        }
    }
    /// A list member that is a reference and no value; in JSON it stands in quotes.
    fn reference(&mut self, e: &Expr) {
        match &e.kind {
            Kind::Path(_) => {
                self.eval(e);
            }
            Kind::Text(t) => {
                if let Some(e) = read_expr(t.as_bytes(), e.span).filter(|e| matches!(e.kind, Kind::Path(_))) {
                    self.eval(&e);
                }
            }
            _ => {}
        }
    }
    /// `provider = aws.west`
    fn alias(&mut self, e: &Expr) {
        let Some(p) = dotted(e) else { return };
        self.count_name();
        if p.contains('.') && !self.m.aliases.contains(&p) && self.m.is_whole() {
            let all: Vec<&str> = self.m.aliases.iter().map(|a| a.as_str()).collect();
            self.say_near(Level::Breaks, e.span, "no_alias", &[&p], all.into_iter());
        }
    }

    // ---- calls of modules ----

    fn call(&mut self, b: &Block) {
        let name = b.label(0);
        let (around, _) = self.repeated(&b.body);
        let target = self.m.calls.get(name).map(|c| &c.1);
        let own = |n: &str| matches!(n, "source" | "version" | "providers" | "count" | "for_each" | "depends_on");
        let inputs = b.body.attrs.iter().filter(|a| !own(&a.name.text)).count();
        self.twice(&b.body, &format!("module.{name}"));
        self.depends_on(&b.body);
        if let Some(Attr { value: Expr { kind: Kind::Object(l), .. }, .. }) = b.body.attr("providers") {
            l.iter().for_each(|(_, v)| self.alias(v));
        }
        let to = match target {
            Some(Target::Here(i)) => Some(&self.project.modules[*i]),
            other => {
                let (why, item) = not_here(name, other.unwrap_or(&Target::Computed));
                self.skip(why, &[], &item, Some(b.kind.span), inputs);
                None
            }
        };
        self.with(around, |s| {
            for a in b.body.attrs.iter().filter(|a| !own(&a.name.text)) {
                let ty = s.eval(&a.value);
                let Some(to) = to else { continue };
                s.count_name();
                match to.vars.get(&a.name.text) {
                    Some(v) => s.fits_as(&a.value, &ty, &v.ty, &a.name.text, &format!("module.{name}"), None),
                    None if to.is_whole() => s.say_near(Level::Breaks, a.name.span, "no_input", &[&a.name.text, name], to.vars.keys().map(|k| &**k)),
                    None => {}
                }
            }
        });
        if let Some(to) = to {
            for (v, _) in to.vars.iter().filter(|(v, x)| x.needed && b.body.attr(v).is_none()) {
                self.say(Level::Breaks, b.kind.span, "missing_input", &[v, name]);
            }
        }
        for x in b.body.blocks.iter().filter(|x| !matches!(&*x.kind.text, "lifecycle" | "_")) {
            // `providers { }` is the usual mistake.
            self.say(Level::Look, x.kind.span, "unknown_setting", &[&x.kind.text, &format!("module.{name}")]);
        }
    }

    // ---- resources ----

    fn provider(&mut self, b: &Block) {
        let local = b.label(0);
        let full = self.m.provider(local);
        let names = count_names(&b.body);
        let (around, _) = self.repeated(&b.body);
        self.with(around, |s| {
            if full != s.lists.provider {
                return s.unlisted(b, "skip_other_provider", &full, names);
            }
            match s.against {
                Against::Nothing(k) => {
                    s.skip(k.why, &k.args.iter().map(|a| a.as_str()).collect::<Vec<_>>(), "", None, names);
                    s.loose(&b.body);
                }
                Against::Version(v, _) => match s.lists.known(Thing::Provider, full.rsplit('/').next().unwrap_or(""), *v) {
                    Known::Shape(shape) => {
                        let at = At { thing: Thing::Provider, name: "aws", shown: format!("provider.{local}"), path: String::new() };
                        s.block(&b.body, shape, &at, b.kind.span, true);
                    }
                    _ => {
                        s.skip("skip_provider_block", &[local], "", Some(b.kind.span), names);
                        s.loose(&b.body);
                    }
                },
            }
        });
    }
    /// A block of a provider whose lists we do not have.
    fn unlisted(&mut self, b: &Block, why: &'static str, full: &str, names: usize) {
        let own = self.lists.provider.clone();
        self.skip(why, &[&own], full, Some(b.kind.span), names);
        self.loose(&b.body);
    }
    fn resource(&mut self, b: &Block) {
        let thing = Thing::from_word(&b.kind.text).unwrap_or(Thing::Resource);
        let (name, label) = (b.label(0), b.label(1));
        let shown = if thing == Thing::Resource {
            format!("{name}.{label}")
        } else {
            format!("{}.{name}.{label}", thing.word())
        };
        self.twice(&b.body, &shown);
        self.depends_on(&b.body);
        let explicit = b.body.attr("provider").map(|a| &a.value);
        if let Some(e) = explicit {
            self.alias(e);
        }
        let own = self.instance(thing, name, label);
        let (around, _) = self.repeated(&b.body);
        let full = self.owner(b);
        self.with(around, |s| {
            s.around.own = Some(own.owned(thing, name, ""));
            s.lifecycle(b, &shown);
            s.around.own = None;
            let names = count_names(&b.body) + 1;
            if full != s.lists.provider {
                s.maybe_ours(thing, name, b.labels[0].span, explicit.is_some());
                return s.unlisted(b, "skip_other_provider", &full, names);
            }
            let version = match s.against {
                Against::Version(v, _) => *v,
                Against::Nothing(k) => {
                    s.skip(k.why, &k.args.iter().map(|a| a.as_str()).collect::<Vec<_>>(), "", None, names);
                    return s.loose(&b.body);
                }
            };
            s.count_name();
            match s.lists.known(thing, name, version) {
                Known::Shape(n) => {
                    let at = At { thing, name, shown, path: String::new() };
                    if s.lists.shape(n).old || s.silently_old(thing, name, "", How::Set) {
                        let code = ["old_resource", "old_data", "old_ephemeral"][thing as usize];
                        s.about(Level::Old, b.labels[0].span, code, &[name], &at, "", false);
                    }
                    s.block(&b.body, n, &at, b.labels[0].span, true);
                }
                Known::No => {
                    let at = At { thing, name, shown, path: String::new() };
                    s.about(Level::Breaks, b.labels[0].span, ["no_resource", "no_data", "no_ephemeral"][thing as usize], &[name], &at, "", false);
                    let near = nearest(name, s.lists.names(thing, version));
                    s.never_seen(near);
                    s.loose(&b.body);
                }
                Known::NameOnly | Known::Unsure => {
                    let v = s.lists.versions()[version].to_string();
                    s.skip("skip_type", &[&v], &format!("`{name}`"), Some(b.labels[0].span), names);
                    s.loose(&b.body);
                }
            }
        });
    }
    /// `asw_eip`: the slip stands in the part that names the provider, so it looks like a type of somebody else.
    fn maybe_ours(&mut self, thing: Thing, name: &str, span: Span, explicit: bool) {
        let local = name.split('_').next().unwrap_or("");
        let Against::Version(v, _) = self.against else { return };
        // `awscc` is a provider of its own.
        let similar = local != "awscc" && (local.starts_with("aws") || nearest(local, ["aws"].into_iter()).is_some());
        if explicit || !similar || self.m.required.contains_key(local) {
            return;
        }
        let near = nearest(name, self.lists.names(thing, *v)).map(|n| Say::new("did_you_mean", &[n]));
        if let (Some(n), Some(f)) = (near, self.say(Level::Look, span, "unknown_type", &[name])) {
            f.more.push(n);
        }
    }
    /// The full name of the provider that a resource belongs to.
    fn owner(&self, b: &Block) -> String {
        let local = match b.body.attr("provider").and_then(|a| dotted(&a.value)) {
            Some(p) => p.split('.').next().unwrap_or("").to_string(),
            None => b.label(0).split('_').next().unwrap_or("").to_string(),
        };
        // `terraform_data` and `terraform_remote_state` belong to the program itself.
        if local == "terraform" && !self.m.required.contains_key("terraform") {
            return "terraform.io/builtin/terraform".into();
        }
        self.m.provider(&local)
    }
    /// The type of one copy of a declared resource. `Any` when its content is not known.
    fn instance(&self, thing: Thing, name: &str, label: &str) -> Ty {
        let Against::Version(v, _) = self.against else { return Ty::Any };
        let Some(Some(i)) = self.m.things.get(&(thing, name.into(), label.into())) else { return Ty::Any };
        if self.owner(&self.m.blocks[*i]) != self.lists.provider {
            return Ty::Any;
        }
        match self.lists.known(thing, name, *v) {
            Known::Shape(n) => Ty::Shape(n),
            _ => Ty::Any,
        }
    }
    fn lifecycle(&mut self, b: &Block, shown: &str) {
        for x in &b.body.blocks {
            match &*x.kind.text {
                "lifecycle" => {
                    let known = ["create_before_destroy", "prevent_destroy", "destroy", "ignore_changes", "replace_triggered_by", "enabled"];
                    for a in &x.body.attrs {
                        self.count_name();
                        match &*a.name.text {
                            "ignore_changes" => self.ignored(&a.value, b, shown),
                            "replace_triggered_by" => {
                                if let Kind::List(l) = &a.value.kind {
                                    l.iter().for_each(|e| self.reference(e));
                                }
                            }
                            n if known.contains(&n) => {
                                self.eval(&a.value);
                            }
                            n => self.say_near(Level::Look, a.name.span, "unknown_setting", &[n, "lifecycle"], known.into_iter()),
                        }
                    }
                    for y in &x.body.blocks {
                        if &*y.kind.text != "action_trigger" {
                            self.loose(&y.body);
                            continue;
                        }
                        // `events = [after_create]` are words of the language and no values; the actions are not checked yet.
                        if let Some(a) = y.body.attr("condition") {
                            self.eval(&a.value);
                        }
                        self.skip("skip_block", &[], "`action_trigger`", Some(y.kind.span), count_names(&y.body).max(1));
                    }
                }
                "provisioner" | "connection" => self.loose(&x.body),
                _ => {}
            }
        }
    }
    /// `ignore_changes = [tags, settings[0].name]`: names of the resource itself.
    fn ignored(&mut self, e: &Expr, b: &Block, shown: &str) {
        let Kind::List(l) = &e.kind else { return };
        let thing = Thing::from_word(&b.kind.text).unwrap_or(Thing::Resource);
        let Ty::Shape(shape) = self.instance(thing, b.label(0), b.label(1)) else { return };
        for x in l {
            let read;
            let x = match &x.kind {
                Kind::Text(t) => match read_expr(t.as_bytes(), x.span) {
                    Some(e) => {
                        read = e;
                        &read
                    }
                    None => continue,
                },
                _ => x,
            };
            if let Kind::Path(p) = &x.kind {
                if &*p.root.text == "all" && p.steps.is_empty() {
                    continue;
                }
                let mut steps = vec![Step { kind: StepKind::Name(p.root.text.clone()), span: p.root.span }];
                steps.extend(p.steps.iter().cloned());
                let from = Some((thing, b.label(0)));
                self.follow(Ty::Shape(shape), &steps, shown, from, true);
            }
        }
    }

    /// Only reads the values, because nothing is known about the names.
    fn loose(&mut self, b: &Body) {
        for a in &b.attrs {
            // These are no values, or they were read before.
            if !matches!(
                &*a.name.text,
                "count" | "for_each" | "provider" | "depends_on" | "when" | "on_failure" | "providers" | "iterator" | "alias" | "version"
            ) {
                self.eval(&a.value);
            }
        }
        for x in &b.blocks {
            match &*x.kind.text {
                // Read before, by `lifecycle`.
                "lifecycle" | "provisioner" | "connection" if self.around.own.is_none() => {}
                "dynamic" => self.dynamic(x, |s, content, _| s.loose(content)),
                _ => self.loose(&x.body),
            }
        }
    }
    /// `dynamic "name" { for_each = ... content { ... } }`
    fn dynamic(&mut self, b: &Block, inside: impl FnOnce(&mut Self, &Body, Span)) {
        let over = b.body.attr("for_each").map_or(Ty::Any, |a| self.eval(&a.value));
        let name: Box<str> = b.body.attr("iterator").and_then(|a| dotted(&a.value)).map_or(b.label(0).into(), |n| n.into());
        let one = Ty::Object(
            vec![Field { name: "key".into(), ty: Ty::Any, optional: false }, Field { name: "value".into(), ty: member(&over), optional: false }].into(),
        );
        self.with_names(vec![(name, one)], |s| {
            if let Some(l) = b.body.attr("labels") {
                s.eval(&l.value);
            }
            if let Some(c) = b.body.block("content") {
                s.around.asleep += 1;
                inside(s, &c.body, c.kind.span);
                s.around.asleep -= 1;
            }
        });
    }

    /// Compares a block with what the lists say about it.
    fn block(&mut self, b: &Body, shape: u32, at: &At, place: Span, top: bool) {
        let s = self.lists.shape(shape);
        if !top {
            self.twice(b, &at.shown);
        }
        // In JSON the list decides which names are blocks.
        let mut from_json: Vec<Block> = vec![];
        let mut open: Vec<&str> = vec![];
        for a in &b.attrs {
            let name = &*a.name.text;
            if top && matches!(name, "count" | "for_each" | "provider" | "depends_on")
                || top && at.thing == Thing::Provider && matches!(name, "alias" | "version")
            {
                continue;
            }
            if b.json && s.block(name).is_some() {
                match body_from_json(&a.name, &a.value) {
                    Some(l) => from_json.extend(l),
                    None => {
                        self.eval(&a.value);
                        self.skip("skip_json_shape", &[], &format!("`{}.{name}`", at.shown), Some(a.name.span), 1);
                        open.push(name);
                    }
                }
                continue;
            }
            self.count_name();
            let ty = self.eval(&a.value);
            let Some(arg) = s.arg(name) else {
                if s.block(name).is_some() {
                    self.about(Level::Breaks, a.name.span, "is_block", &[name, &at.shown], at, name, false);
                } else {
                    self.unknown(a.name.span, "no_argument", name, at, &s, false);
                    self.fit_advice(b, a);
                }
                continue;
            };
            if !arg.can_be_set() {
                // A value that may turn out as `null` is allowed.
                if matches!(a.value.kind, Kind::Text(_) | Kind::Bool(_) | Kind::Number(_) | Kind::List(_) | Kind::Object(_)) {
                    self.about(Level::Breaks, a.name.span, "only_read", &[name, &at.shown], at, name, false);
                }
                continue;
            }
            if self.does_nothing(at, name) {
                self.about(Level::Look, a.name.span, "no_effect", &[name, &at.shown], at, name, false);
            } else if arg.old {
                self.about(Level::Old, a.name.span, "old_argument", &[name, &at.shown], at, name, false);
                self.fit_advice(b, a);
            }
            self.fits_as(&a.value, &ty, &arg.ty, name, &at.shown, Some(at));
        }
        for x in &from_json {
            self.count_name();
            self.inner(&x.kind.text, x.kind.span, &x.body, &s, at);
        }
        let mut static_blocks: BTreeMap<&str, usize> = BTreeMap::new();
        for x in &b.blocks {
            let kind = &*x.kind.text;
            if top && matches!(kind, "lifecycle" | "provisioner" | "connection") {
                continue;
            }
            self.count_name();
            if kind == "dynamic" {
                let name = x.label(0);
                let span = x.labels.first().map_or(x.kind.span, |l| l.span);
                open.push(name);
                self.dynamic(x, |c, content, _| c.inner(name, span, content, &s, at));
            } else {
                *static_blocks.entry(kind).or_default() += 1;
                self.inner(kind, x.kind.span, &x.body, &s, at);
            }
        }
        for x in &from_json {
            *static_blocks.entry(&x.kind.text).or_default() += 1;
        }
        for (name, _) in s.args.iter().filter(|a| a.1.required) {
            if b.attr(name).is_none() && !static_blocks.contains_key(&**name) && !open.contains(&&**name) {
                self.about(Level::Breaks, place, "missing_argument", &[name, &at.shown], at, name, false);
            }
        }
        for (name, i) in &s.blocks {
            let have = static_blocks.get(&**name).copied().unwrap_or(0);
            if i.min > 0 && have == 0 && !open.contains(&&**name) {
                self.about(Level::Breaks, place, "missing_block", &[name, &at.shown], at, name, false);
            }
            let max = if i.nesting == Nesting::Single || i.nesting == Nesting::Group { 1 } else { i.max as usize };
            if max > 0 && have > max {
                let span = b.blocks.iter().filter(|x| *x.kind.text == **name).nth(max).map_or(place, |x| x.kind.span);
                if max == 1 {
                    self.about(Level::Breaks, span, "too_many_single", &[name, &at.shown], at, name, false);
                } else {
                    self.about(Level::Breaks, span, "too_many_blocks", &[name, &at.shown, &max.to_string(), &have.to_string()], at, name, false);
                }
            }
        }
    }
    /// One block inside another one.
    fn inner(&mut self, name: &str, span: Span, body: &Body, s: &Shape, at: &At) {
        let to = at.inner(name);
        if let Some(i) = s.block(name) {
            if self.lists.shape(i.shape).old {
                self.about(Level::Old, span, "old_block", &[name, &at.shown], at, name, false);
            }
            return self.block(body, i.shape, &to, span, false);
        }
        let Some(a) = s.arg(name) else {
            self.unknown(span, "no_block", name, at, s, false);
            return self.loose(body);
        };
        // A list of objects may also be written as blocks (OpenTofu: blocktoattr).
        if let (Ty::List(t) | Ty::Set(t), true) = (&a.ty, a.can_be_set()) {
            if let Ty::Object(fields) = &**t {
                if a.old {
                    self.about(Level::Old, span, "old_argument", &[name, &at.shown], at, name, false);
                }
                for x in &body.attrs {
                    self.count_name();
                    let ty = self.eval(&x.value);
                    match fields.iter().find(|f| f.name == x.name.text) {
                        Some(f) => self.fits_as(&x.value, &ty, &f.ty, &x.name.text, &to.shown, None),
                        None => {
                            let all: Vec<&str> = fields.iter().map(|f| &*f.name).collect();
                            self.say_near(Level::Breaks, x.name.span, "no_argument", &[&x.name.text, &to.shown], all.into_iter());
                        }
                    }
                }
                body.blocks.iter().for_each(|b| self.loose(&b.body));
                return;
            }
        }
        self.about(Level::Breaks, span, "needs_equals", &[name, &at.shown], at, name, false);
        self.loose(body);
    }

    // ---- what is said about a name of the provider ----

    /// `name`: the last part, or "" when the type itself is meant.
    #[allow(clippy::too_many_arguments)]
    fn about(&mut self, level: Level, span: Span, code: &'static str, args: &[&str], at: &At, name: &str, read: bool) {
        if self.quiet > 0 {
            return;
        }
        let about = About { thing: at.thing, name: at.name.to_string(), path: if name.is_empty() { at.path.clone() } else { joined(&at.path, name) }, read };
        let mut more = self.explain(&about, code);
        if self.around.asleep > 0 && level == Level::Breaks {
            more.push(Say::new("when_used", &[]));
        }
        self.out.findings.push(Finding { span, level, what: said(code, args), more, about: Some(about) });
    }
    fn now(&self) -> Version {
        match self.against {
            Against::Version(v, _) => self.lists.versions()[*v],
            _ => Version::default(),
        }
    }
    fn does_nothing(&self, at: &At, name: &str) -> bool {
        self.facts.replacement(at.thing, at.name, &joined(&at.path, name), How::Set).and_then(|r| r.no_effect).is_some_and(|v| v <= self.now())
    }
    /// The advice of a record does not fit every place: the new name can stand there already, or the value is one that nothing
    /// replaces (`vpc = false`).
    fn fit_advice(&mut self, b: &Body, a: &Attr) {
        let facts = self.facts;
        let Some(f) = self.out.findings.last_mut().filter(|f| self.quiet == 0 && f.span == a.name.span) else { return };
        let Some(r) = f.about.as_ref().and_then(|x| facts.replacement(x.thing, &x.name, &x.path, How::Set)) else { return };
        let (Do::Rename(to) | Do::Value(to, _)) = &r.todo else { return };
        let is_advice = |m: &Say| matches!(m.code, "instead" | "write_instead");
        if b.attr(to).is_some() || b.block(to).is_some() {
            f.more.iter_mut().filter(|m| is_advice(m)).for_each(|m| *m = Say::new("take_out", &[to]));
        } else if let Do::Value(_, values) = &r.todo {
            let word = match &a.value.kind {
                Kind::Bool(b) => b.to_string(),
                Kind::Text(t) => t.to_string(),
                _ => return,
            };
            if !values.iter().any(|v| v.0 == word) {
                f.more.retain(|m| !is_advice(m));
            }
        }
    }
    /// Old names that the lists do not mark, but that the makers have announced.
    fn silently_old(&self, thing: Thing, name: &str, path: &str, how: How) -> bool {
        self.facts.replacement(thing, name, path, how).is_some_and(|r| r.list_is_silent && r.old_since.unwrap_or_default() <= self.now())
    }
    /// A name that the list does not have.
    fn unknown(&mut self, span: Span, code: &'static str, name: &str, at: &At, s: &Shape, read: bool) {
        if self.quiet > 0 {
            return;
        }
        self.about(Level::Breaks, span, code, &[name, &at.shown], at, name, read);
        let near = nearest(name, s.args.iter().filter(|a| read || a.1.can_be_set()).map(|a| &*a.0).chain(s.blocks.iter().map(|b| &*b.0)));
        self.never_seen(near);
    }
    /// The last finding is about a name that this version does not have. When no other version has it either, it is a slip of
    /// the finger, or it is newer than our lists.
    fn never_seen(&mut self, near: Option<&str>) {
        let Some(f) = self.out.findings.last_mut().filter(|_| self.quiet == 0) else { return };
        if f.more.iter().any(|m| m.code != "when_used") {
            return;
        }
        match (near, self.against) {
            (Some(n), _) => f.more.insert(0, Say::new("did_you_mean", &[n])),
            (None, Against::Version(v, true)) => {
                f.level = Level::Look;
                f.more.insert(0, Say::new("lists_end", &[&self.lists.versions()[*v].to_string()]));
            }
            _ => {}
        }
    }
    /// What the other versions and the collected replacements say about this name.
    fn explain(&self, a: &About, code: &str) -> Vec<Say> {
        let Against::Version(v, _) = self.against else { return vec![] };
        let mut l = vec![];
        let missing = matches!(code, "no_resource" | "no_data" | "no_ephemeral" | "no_argument" | "no_block" | "no_attribute" | "ignored_key");
        let replacement = self.facts.replacement(a.thing, &a.name, &a.path, if a.read { How::Read } else { How::Set });
        if missing {
            l.extend(when_there(self.lists, a, *v, replacement.and_then(|r| r.gone_since)));
        }
        // About a name that is still fine, a replacement has nothing to say.
        if missing || code.starts_with("old_") || code == "no_effect" || matches!(code, "only_read" | "is_block" | "needs_equals") {
            match replacement {
                Some(r) => {
                    l.push(match &r.todo {
                        // Whoever reads the value has to compare it with something else than before.
                        Do::Value(to, values) if a.read => {
                            let values: Vec<String> = values.iter().map(|(a, b)| format!("`{a}` -> `{b}`")).collect();
                            Say::new("read_instead", &[to, &values.join(", ")])
                        }
                        _ => advice(r),
                    });
                    if let (Some((v, other)), false) = (r.planned, missing) {
                        l.push(Say::new(if other { "planned_other" } else { "planned_gone" }, &[&v.to_string()]));
                    }
                }
                None if self.lists.advice(a.thing, &a.name, &a.path).is_some() => {
                    l.push(Say::new("provider_says", &[self.lists.advice(a.thing, &a.name, &a.path).unwrap_or("").trim()]));
                }
                None if l.iter().any(|s| matches!(s.code, "gone_since" | "gone_by")) => l.push(Say::new("no_replacement", &[])),
                None => {}
            }
        }
        if code == "missing_argument" {
            l.extend(required_since(self.lists, a, *v));
        }
        l
    }
}

/// The sentence of a replacement. The Arabic one is chosen where the answer is written (`report`).
pub fn advice(r: &Replacement) -> Say {
    match &r.todo {
        _ if !r.text[0].is_empty() => Say::new("instead", &[&r.text[0], &r.text[1]]),
        Do::Rename(to) | Do::Value(to, _) | Do::Move(to) => Say::new("write_instead", &[to]),
        _ => Say::new("no_replacement", &[]),
    }
}

/// Is this path known in this shape?
pub fn has_path(lists: &Lists, shape: u32, path: &str) -> bool {
    find_path(lists, shape, path).is_some()
}
pub enum Found {
    Arg(Arg),
    Block(Inner),
}
pub fn find_path(lists: &Lists, shape: u32, path: &str) -> Option<Found> {
    let s = lists.shape(shape);
    let (first, rest) = path.split_once('.').map_or((path, None), |x| (x.0, Some(x.1)));
    if let Some(b) = s.block(first) {
        return match rest {
            None => Some(Found::Block(*b)),
            Some(r) => find_path(lists, b.shape, r),
        };
    }
    let a = s.arg(first)?;
    let Some(rest) = rest else { return Some(Found::Arg(a.clone())) };
    let mut ty = a.ty.clone();
    let mut rest = rest;
    loop {
        ty = match &ty {
            Ty::List(t) | Ty::Set(t) | Ty::Map(t) => (**t).clone(),
            Ty::Shape(s) => return find_path(lists, *s, rest),
            Ty::Object(f) => {
                let (first, more) = rest.split_once('.').map_or((rest, None), |x| (x.0, Some(x.1)));
                let f = f.iter().find(|f| &*f.name == first)?;
                match more {
                    None => return Some(Found::Arg(Arg { required: false, optional: true, computed: a.computed, old: false, ty: f.ty.clone() })),
                    Some(m) => {
                        rest = m;
                        f.ty.clone()
                    }
                }
            }
            _ => return None,
        };
    }
}
/// "It was there until ..." or "It exists only since ...". `known`: the version from the checked records. It comes first, because
/// the lists can have gaps, and then they only show the next version that they have.
fn when_there(lists: &Lists, a: &About, now: usize, known: Option<Version>) -> Option<Say> {
    let there = |k: Known| match k {
        Known::Shape(s) => a.path.is_empty() || has_path(lists, s, &a.path),
        Known::NameOnly => a.path.is_empty(),
        _ => false,
    };
    let changes = lists.changes(a.thing, &a.name);
    let v = |i: usize| lists.versions()[i];
    if let Some(i) = changes.iter().rposition(|c| c.0 <= now && there(c.1)) {
        // The first change after it at which the name is certainly gone.
        let gone = changes.get(i + 1)?;
        let (last, next) = (v(gone.0 - 1), v(gone.0));
        return Some(match known {
            Some(k) if k <= next => Say::new("gone_since", &[&last.to_string(), &k.to_string()]),
            _ if follows(last, next) => Say::new("gone_since", &[&last.to_string(), &next.to_string()]),
            _ => Say::new("gone_by", &[&last.to_string(), &next.to_string()]),
        });
    }
    if let Some(k) = known.filter(|k| *k <= v(now)) {
        return Some(Say::new("gone_in", &[&k.to_string()]));
    }
    changes.iter().find(|c| c.0 > now && there(c.1)).map(|c| Say::new("comes_with", &[&v(c.0).to_string()]))
}
/// Is there surely no version between these two?
pub fn follows(a: Version, b: Version) -> bool {
    a.0 == b.0 && (a.1 == b.1 && b.2 == a.2 + 1 || b.1 == a.1 + 1 && b.2 == 0)
}
fn required_since(lists: &Lists, a: &About, now: usize) -> Option<Say> {
    let must = |k: Known| match k {
        Known::Shape(s) => Some(matches!(find_path(lists, s, &a.path), Some(Found::Arg(Arg { required: true, .. })))),
        _ => None,
    };
    let l: Vec<_> = lists.changes(a.thing, &a.name).into_iter().filter(|c| c.0 <= now).filter_map(|c| Some((c.0, must(c.1)?))).collect();
    let i = l.iter().rposition(|c| !c.1)?;
    let next = l.get(i + 1)?.0;
    Some(Say::new("required_since", &[&lists.versions()[next - 1].to_string(), &lists.versions()[next].to_string()]))
}

/// A sentence with parts from the code of a person.
fn said(code: &'static str, args: &[&str]) -> Say {
    Say { code, args: args.iter().map(|a| clean(a)).collect() }
}
/// The items of the reasons carry their backticks already.
fn one_line(t: &str) -> String {
    t.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}
/// Why the variables and outputs of a called module are not known.
fn not_here(name: &str, t: &Target) -> (&'static str, String) {
    match t {
        Target::Outside(s) => ("skip_outside", format!("`{name}` ({s})")),
        Target::Missing(d) => ("skip_folder", format!("`{d}`")),
        // Its own file is broken.
        Target::Here(_) => ("skip_unread", format!("`{name}`")),
        Target::Computed => ("skip_computed", format!("`{name}`")),
    }
}
/// Names after a dot. Numbers and calculated keys are no names.
fn names_in(steps: &[Step]) -> usize {
    steps.iter().filter(|s| matches!(s.kind, StepKind::Name(_))).count()
}
/// The name of the module when `shown` is the module itself (`module.net`, `module.net[0]`) and not something inside of it.
fn module_itself(shown: &str) -> Option<&str> {
    let rest = shown.strip_prefix("module.")?;
    let end = rest.find('[').unwrap_or(rest.len());
    (!rest[..end].contains('.') && (end == rest.len() || rest.ends_with(']') && !rest[end..].contains("]."))).then_some(rest)
}
/// How many names stand in a block, for the honest count at the end.
fn count_names(b: &Body) -> usize {
    b.attrs.len() + b.blocks.iter().map(|x| 1 + count_names(&x.body)).sum::<usize>()
}
/// What `each.value` or the name of a loop is, when somebody goes through this.
fn member(t: &Ty) -> Ty {
    match t {
        Ty::List(t) | Ty::Set(t) | Ty::Map(t) => (**t).clone(),
        Ty::Tuple(l) => same(l.iter()),
        Ty::Object(l) => same(l.iter().map(|f| &f.ty)),
        Ty::Own(o) => member(&o.ty),
        _ => Ty::Any,
    }
}
fn same<'x>(mut l: impl Iterator<Item = &'x Ty>) -> Ty {
    match l.next() {
        Some(first) if l.all(|t| t == first) => first.clone(),
        _ => Ty::Any,
    }
}
/// The word for a type in a sentence.
fn word(t: &Ty) -> &'static str {
    match t.bare() {
        Ty::Any => "",
        Ty::Text => "@text",
        Ty::Number => "@number",
        Ty::Bool => "@bool",
        Ty::List(_) | Ty::Tuple(_) => "@list",
        Ty::Set(_) => "@set",
        _ => "@map",
    }
}
/// Can a value of the first type never become the second one?
fn never_fits(have: &Ty, want: &Ty) -> bool {
    use Ty::*;
    match (have.bare(), want.bare()) {
        (Any, _) | (_, Any) => false,
        (Text, Text | Number | Bool) | (Number, Number | Text) | (Bool, Bool | Text) => false,
        (List(a) | Set(a), List(b) | Set(b)) => never_fits(a, b),
        (Tuple(l), List(b) | Set(b)) => l.iter().any(|a| never_fits(a, b)),
        (List(_) | Set(_) | Tuple(_), Tuple(_)) => false,
        (Map(a), Map(b)) => never_fits(a, b),
        (Object(l), Map(b)) => l.iter().any(|a| never_fits(&a.ty, b)),
        (Map(_) | Object(_) | Shape(_), Map(_) | Object(_) | Shape(_)) => false,
        _ => true,
    }
}
const FUNCTIONS: &str = include_str!("functions.txt");

impl<'a> Check<'a> {
    // ---- values and their types ----

    fn fits(&mut self, e: &Expr, want: &Ty, name: &str, shown: &str, at: Option<&At>) {
        let have = self.eval(e);
        self.fits_as(e, &have, want, name, shown, at);
    }
    /// Does the value fit? First as it is written, then by its type.
    fn fits_as(&mut self, e: &Expr, have: &Ty, want: &Ty, name: &str, shown: &str, at: Option<&At>) {
        match (&e.kind, want) {
            (_, Ty::Any) | (Kind::Null, _) => {}
            (Kind::Text(t), Ty::Number) if t.trim().parse::<f64>().is_err() => {
                self.say(Level::Breaks, e.span, "not_a_number", &[name, shown, t]);
            }
            (Kind::Text(t), Ty::Bool) if !matches!(&**t, "true" | "false" | "1" | "0") => {
                self.say(Level::Breaks, e.span, "not_yes_no", &[name, shown, t]);
            }
            (Kind::List(l), Ty::List(t) | Ty::Set(t)) => {
                for x in l {
                    let have = self.quietly(|s| s.eval(x));
                    self.fits_as(x, &have, t, name, shown, at);
                }
            }
            (Kind::Object(l), Ty::Map(t)) => {
                for (_, x) in l {
                    let have = self.quietly(|s| s.eval(x));
                    self.fits_as(x, &have, t, name, shown, at);
                }
            }
            (Kind::Object(l), Ty::Object(fields)) => {
                let to = format!("{shown}.{name}");
                let mut open = false;
                for (k, x) in l {
                    let Key::Name(k) = k else {
                        open = true;
                        continue;
                    };
                    self.count_name();
                    match fields.iter().find(|f| f.name == k.text) {
                        Some(f) => {
                            let have = self.quietly(|s| s.eval(x));
                            self.fits_as(x, &have, &f.ty, &k.text, &to, None);
                        }
                        None => {
                            let all: Vec<&str> = fields.iter().map(|f| &*f.name).collect();
                            self.say_near(Level::Look, k.span, "ignored_key", &[&k.text, &to], all.into_iter());
                        }
                    }
                }
                if !open {
                    for f in fields.iter().filter(|f| !f.optional && !l.iter().any(|(k, _)| matches!(k, Key::Name(k) if k.text == f.name))) {
                        self.say(Level::Breaks, e.span, "missing_key", &[&f.name, &to]);
                    }
                }
            }
            (Kind::Object(l), Ty::Shape(n)) => {
                let s = self.lists.shape(*n);
                let none = At { thing: Thing::Resource, name: "", shown: shown.to_string(), path: String::new() };
                let to = at.unwrap_or(&none).inner(name);
                let mut open = false;
                for (k, x) in l {
                    let Key::Name(k) = k else {
                        open = true;
                        continue;
                    };
                    self.count_name();
                    match s.arg(&k.text) {
                        Some(a) => {
                            if a.old {
                                self.about(Level::Old, k.span, "old_argument", &[&k.text, &to.shown], &to, &k.text, false);
                            }
                            let have = self.quietly(|s| s.eval(x));
                            self.fits_as(x, &have, &a.ty, &k.text, &to.shown, Some(&to));
                        }
                        None => {
                            let near = nearest(&k.text, s.args.iter().map(|a| &*a.0));
                            self.about(Level::Look, k.span, "ignored_key", &[&k.text, &to.shown], &to, &k.text, false);
                            if let (Some(n), 0, Some(f)) = (near, self.quiet, self.out.findings.last_mut()) {
                                f.more.push(Say::new("did_you_mean", &[n]));
                            }
                        }
                    }
                }
                if !open {
                    for (n, _) in s.args.iter().filter(|a| a.1.required && !l.iter().any(|(k, _)| matches!(k, Key::Name(k) if *k.text == *a.0))) {
                        self.about(Level::Breaks, e.span, "missing_key", &[n, &to.shown], &to, n, false);
                    }
                }
            }
            _ => self.kind_of(e, have, want, name, shown, at),
        }
    }
    fn kind_of(&mut self, e: &Expr, have: &Ty, want: &Ty, name: &str, shown: &str, at: Option<&At>) {
        if !never_fits(have, want) {
            return;
        }
        let args = [name, shown, word(want), word(have)];
        match at {
            // The same words on both sides: the difference lies deeper.
            _ if word(want) == word(have) => {}
            Some(at) => self.about(Level::Breaks, e.span, "wrong_kind", &args, at, name, false),
            None => {
                self.say(Level::Breaks, e.span, "wrong_kind", &args);
            }
        }
    }

    /// Reads a value: reports references that lead nowhere, and says what kind of value comes out.
    fn eval(&mut self, e: &Expr) -> Ty {
        match &e.kind {
            Kind::Null => Ty::Any,
            Kind::Bool(_) => Ty::Bool,
            Kind::Number(_) => Ty::Number,
            Kind::Text(_) => Ty::Text,
            Kind::Template(l) => {
                if let [Part::Value(e)] = l.as_slice() {
                    return self.eval(e);
                }
                self.parts(l);
                Ty::Text
            }
            Kind::List(l) => Ty::Tuple(l.iter().map(|x| self.eval(x)).collect::<Vec<_>>().into()),
            Kind::Object(l) => {
                let mut fields = vec![];
                let mut open = false;
                for (k, v) in l {
                    let ty = self.eval(v);
                    match k {
                        Key::Name(n) => fields.push(Field { name: n.text.clone(), ty, optional: false }),
                        Key::Computed(e) => {
                            open = true;
                            // `aws_x.y = 1` without brackets is no reference that one could check.
                            if !matches!(e.kind, Kind::Path(_)) {
                                self.eval(e);
                            }
                        }
                    }
                }
                if open {
                    Ty::Any
                } else {
                    Ty::Object(fields.into())
                }
            }
            Kind::For(f) => {
                let over = self.eval(&f.over);
                let one = member(&over);
                let mut names = vec![(f.value.text.clone(), one)];
                names.extend(f.key.iter().map(|k| (k.text.clone(), Ty::Any)));
                self.with_names(names, |s| {
                    for e in f.result.iter().chain(&f.filter) {
                        s.eval(e);
                    }
                });
                Ty::Any
            }
            Kind::If(three) => {
                self.eval(&three[0]);
                self.around.chosen += 1;
                let (a, b) = (self.eval(&three[1]), self.eval(&three[2]));
                self.around.chosen -= 1;
                if a == b {
                    a
                } else {
                    Ty::Any
                }
            }
            Kind::Math(l) => {
                l.iter().for_each(|x| {
                    self.eval(x);
                });
                Ty::Number
            }
            Kind::Logic(l) => {
                // The second part often runs only when the first one is true.
                for (i, x) in l.iter().enumerate() {
                    self.around.chosen += (i > 0) as u32;
                    self.eval(x);
                    self.around.chosen -= (i > 0) as u32;
                }
                Ty::Bool
            }
            Kind::Call(c) => self.function(c),
            Kind::Steps(x) => {
                let t = self.eval(&x.0);
                self.indexes(&x.1);
                self.follow(t, &x.1, "(...)", None, false)
            }
            Kind::Path(p) => {
                self.indexes(&p.steps);
                self.path(p)
            }
        }
    }
    fn parts(&mut self, l: &[Part]) {
        for p in l {
            match p {
                Part::Text => {}
                Part::Value(e) => {
                    self.eval(e);
                }
                Part::If(e, a, b) => {
                    self.eval(e);
                    self.around.chosen += 1;
                    self.parts(a);
                    self.parts(b);
                    self.around.chosen -= 1;
                }
                Part::For(f) => {
                    let one = member(&self.eval(&f.over));
                    let mut names = vec![(f.value.text.clone(), one)];
                    names.extend(f.key.iter().map(|k| (k.text.clone(), Ty::Any)));
                    self.with_names(names, |s| s.parts(&f.body));
                }
            }
        }
    }
    /// Values inside of brackets: `x[each.key]`.
    fn indexes(&mut self, steps: &[Step]) {
        for s in steps {
            if let StepKind::Index(e) | StepKind::DotIndex(e) = &s.kind {
                self.eval(e);
            }
        }
    }
    fn function(&mut self, c: &Call) -> Ty {
        let name = c.name.text.strip_prefix("core::").unwrap_or(&c.name.text);
        self.count_name();
        let lenient = matches!(name, "try" | "can");
        self.around.trying += lenient as u32;
        let args: Vec<Ty> = c.args.iter().map(|a| self.eval(a)).collect();
        self.around.trying -= lenient as u32;
        if name.contains("::") {
            // `provider::aws::arn_parse`
            let mut parts = name.split("::").skip(1);
            let (local, own) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
            if let (Against::Version(v, _), true) = (self.against, self.m.provider(local) == self.lists.provider) {
                match self.lists.known(Thing::Function, own, *v) {
                    Known::No => {
                        let all: Vec<&str> = self.lists.names(Thing::Function, *v).collect();
                        self.say_near(Level::Breaks, c.name.span, "no_function", &[own], all.into_iter());
                        return Ty::Any;
                    }
                    Known::NameOnly => return Ty::Any,
                    _ => {}
                }
            }
            self.skip("skip_provider_function", &[], &format!("`{name}`"), Some(c.name.span), 1);
            return Ty::Any;
        }
        if !FUNCTIONS.split_ascii_whitespace().any(|f| f == name) {
            self.say_near(Level::Look, c.name.span, "unknown_function", &[name], FUNCTIONS.split_ascii_whitespace());
            return Ty::Any;
        }
        let first = args.first().cloned().unwrap_or(Ty::Any);
        match name {
            "tostring" | "join" | "format" | "jsonencode" | "yamlencode" | "file" | "templatefile" | "base64encode" | "lower" | "upper" | "replace"
            | "trimspace" | "trimprefix" | "trimsuffix" | "trim" | "substr" | "title" | "md5" | "sha1" | "sha256" | "basename" | "dirname" | "abspath"
            | "cidrsubnet" | "cidrhost" | "timestamp" | "formatdate" | "uuid" => Ty::Text,
            "length" | "tonumber" | "ceil" | "floor" | "max" | "min" | "abs" | "sum" | "parseint" => Ty::Number,
            "tobool" | "can" | "contains" | "alltrue" | "anytrue" | "startswith" | "endswith" | "strcontains" | "fileexists" => Ty::Bool,
            "split" | "keys" | "formatlist" => Ty::List(Ty::Text.into()),
            "sensitive" | "nonsensitive" => first,
            "toset" => match first {
                Ty::List(t) | Ty::Set(t) => Ty::Set(t),
                t @ Ty::Tuple(_) => Ty::Set(member(&t).into()),
                _ => Ty::Any,
            },
            "tolist" => match first {
                Ty::List(t) | Ty::Set(t) => Ty::List(t),
                t @ Ty::Tuple(_) => Ty::List(member(&t).into()),
                _ => Ty::Any,
            },
            "one" | "element" => match first {
                Ty::List(t) | Ty::Set(t) => (*t).clone(),
                _ => Ty::Any,
            },
            "distinct" | "reverse" | "sort" | "compact" | "slice" if matches!(first, Ty::List(_)) => first,
            "values" => match first {
                Ty::Map(t) => Ty::List(t),
                _ => Ty::Any,
            },
            _ => Ty::Any,
        }
    }

    // ---- references ----

    fn path(&mut self, p: &Path) -> Ty {
        let root = &*p.root.text;
        if let Some((_, t)) = self.around.names.iter().rev().find(|n| *n.0 == *root) {
            let t = t.clone();
            return self.follow_asleep(t, &p.steps, root);
        }
        self.count_name();
        let second = match p.steps.first().map(|s| &s.kind) {
            Some(StepKind::Name(n)) => Some((&**n, p.steps[0].span)),
            _ => None,
        };
        let whole = self.m.is_whole();
        match (root, second) {
            ("var", Some((n, at))) => match self.m.vars.get(n) {
                Some(v) => self.follow(v.ty.clone(), &p.steps[1..], &format!("var.{n}"), None, false),
                None => {
                    if whole {
                        self.say_near(Level::Breaks, at, "no_variable", &[n], self.m.vars.keys().map(|k| &**k));
                    } else {
                        self.elsewhere(&format!("var.{n}"), at, &p.steps[1..]);
                    }
                    Ty::Any
                }
            },
            ("local", Some((n, at))) => match self.m.locals.get(n) {
                Some(_) => {
                    let t = self.local(n);
                    self.follow(t, &p.steps[1..], &format!("local.{n}"), None, false)
                }
                None => {
                    if whole {
                        self.say_near(Level::Breaks, at, "no_local", &[n], self.m.locals.keys().map(|k| &**k));
                    } else {
                        self.elsewhere(&format!("local.{n}"), at, &p.steps[1..]);
                    }
                    Ty::Any
                }
            },
            ("module", Some((n, at))) => match self.m.calls.get(n) {
                Some((block, target)) => {
                    let t = self.module_value(*block, target, &p.steps[1..]);
                    if matches!(t, Ty::Any) {
                        let (why, item) = not_here(n, target);
                        let names = names_in(&p.steps[1..]);
                        if names > 0 {
                            self.skip(why, &[], &item, Some(at), names);
                        }
                        return Ty::Any;
                    }
                    self.follow(t, &p.steps[1..], &format!("module.{n}"), None, false)
                }
                None => {
                    if whole {
                        self.say_near(Level::Breaks, at, "no_module", &[n], self.m.calls.keys().map(|k| &**k));
                    } else {
                        self.elsewhere(&format!("module.{n}"), at, &p.steps[1..]);
                    }
                    Ty::Any
                }
            },
            ("path", Some((n, at))) => {
                if !["module", "root", "cwd"].contains(&n) {
                    self.say_near(Level::Look, at, "unknown_setting", &[n, "path"], ["module", "root", "cwd"].into_iter());
                }
                Ty::Text
            }
            ("terraform" | "tofu", Some((n, at))) => {
                if !["workspace", "applying"].contains(&n) {
                    self.say_near(Level::Look, at, "unknown_setting", &[n, root], ["workspace", "applying"].into_iter());
                }
                Ty::Any
            }
            ("count", Some(("index", at))) => {
                if !self.around.count {
                    self.say(Level::Breaks, Span { start: p.root.span.start, ..at }, "count_without", &[]);
                }
                Ty::Number
            }
            ("each", Some((n @ ("key" | "value"), at))) => match &self.around.each {
                Each::Missing => {
                    self.say(Level::Breaks, Span { start: p.root.span.start, ..at }, "each_without", &[&format!("each.{n}")]);
                    Ty::Any
                }
                Each::Value(t) if n == "value" => {
                    let t = t.clone();
                    self.follow_asleep(t, &p.steps[1..], "each.value")
                }
                _ => Ty::Text,
            },
            ("self", _) => match &self.around.own {
                Some(t) => {
                    let t = t.clone();
                    self.follow(t, &p.steps, "self", None, true)
                }
                None => {
                    self.say(Level::Breaks, p.root.span, "self_outside", &[]);
                    Ty::Any
                }
            },
            ("count" | "each" | "template" | "lazy" | "arg" | "symbols" | "action" | "run" | "provider" | "output" | "check", _) => Ty::Any,
            ("data" | "ephemeral" | "resource", Some((t, _))) => {
                let thing = Thing::from_word(root).unwrap_or(Thing::Resource);
                match p.steps.get(1) {
                    Some(Step { kind: StepKind::Name(n), span }) => self.declared(thing, t, n, Span { start: p.steps[0].span.start, ..*span }, &p.steps[2..]),
                    _ => Ty::Any,
                }
            }
            (t, Some((n, at))) => self.declared(Thing::Resource, t, n, Span { start: p.root.span.start, ..at }, &p.steps[1..]),
            (t, None) if p.steps.is_empty() => {
                self.say(Level::Breaks, p.root.span, "bare_word", &[t]);
                Ty::Any
            }
            _ => Ty::Any,
        }
    }
    /// The type of a local value. A circle of them ends in "not known".
    fn local(&mut self, name: &str) -> Ty {
        let Some((key, (b, a))) = self.m.locals.get_key_value(name) else { return Ty::Any };
        match self.locals.get(&**key) {
            Some(t) => return t.clone().unwrap_or(Ty::Any),
            None => self.locals.insert(key, None),
        };
        let e = &self.m.blocks[*b].body.attrs[*a].value;
        let t = self.quietly(|s| s.with(Around::default(), |s| s.eval(e)));
        self.locals.insert(key, Some(t.clone()));
        t
    }
    /// What `module.name` is: an object with the outputs, or a list or map of such objects. Only of the output that is read here
    /// the type is found out.
    fn module_value(&mut self, block: usize, target: &Target, steps: &[Step]) -> Ty {
        let Target::Here(i) = target else { return Ty::Any };
        let to = &self.project.modules[*i];
        if !to.is_whole() {
            return Ty::Any;
        }
        let read = steps.iter().find_map(|s| if let StepKind::Name(n) = &s.kind { Some(&**n) } else { None });
        let known = read.map_or(Ty::Any, |n| self.output(*i, n));
        let ty = |o: &str| if Some(o) == read { known.clone() } else { Ty::Any };
        let one = Ty::Object(to.outputs.iter().map(|o| Field { name: o.clone(), ty: ty(o), optional: false }).collect::<Vec<_>>().into());
        let b = &self.m.blocks[block].body;
        if b.attr("count").is_some() {
            Ty::List(one.into())
        } else if b.attr("for_each").is_some() {
            Ty::Map(one.into())
        } else {
            one
        }
    }
    /// The type of an output, read inside of its own module. A circle ends in "not known", and so does a very long chain.
    fn output(&mut self, module: usize, name: &str) -> Ty {
        let m = &self.project.modules[module];
        let Some(e) = m.blocks.iter().find(|b| &*b.kind.text == "output" && b.label(0) == name).and_then(|b| b.body.attr("value")) else {
            return Ty::Any;
        };
        let key = (module, name.to_string());
        if let Some(t) = self.outputs.borrow().get(&key) {
            return t.clone().unwrap_or(Ty::Any);
        }
        if self.deep > 20 {
            return Ty::Any;
        }
        self.outputs.borrow_mut().insert(key.clone(), None);
        let mut c = Check {
            project: self.project,
            lists: self.lists,
            facts: self.facts,
            m,
            against: self.against,
            out: Checked::default(),
            around: Around::default(),
            locals: BTreeMap::new(),
            outputs: self.outputs.clone(),
            quiet: 1,
            deep: self.deep + 1,
        };
        let t = c.eval(&e.value);
        self.outputs.borrow_mut().insert(key, Some(t.clone()));
        t
    }
    /// A reference to a resource or a data source of this module.
    fn declared(&mut self, thing: Thing, t: &str, n: &str, at: Span, rest: &[Step]) -> Ty {
        let shown = if thing == Thing::Resource { format!("{t}.{n}") } else { format!("{}.{t}.{n}", thing.word()) };
        let Some(block) = self.m.things.get(&(thing, t.into(), n.into())) else {
            if self.m.is_whole() {
                let all: Vec<String> = self.m.things.keys().filter(|k| k.0 == thing).map(|k| format!("{}.{}", k.1, k.2)).collect();
                // The most usual mistake: `data.` was forgotten.
                let other = [Thing::Data, Thing::Resource].into_iter().find(|o| *o != thing && self.m.things.contains_key(&(*o, t.into(), n.into())));
                let near = match other {
                    Some(Thing::Data) => Some(format!("data.{t}.{n}")),
                    Some(_) => Some(format!("{t}.{n}")),
                    None => nearest(&format!("{t}.{n}"), all.iter().map(|a| a.as_str())).map(|a| {
                        if thing == Thing::Resource {
                            a.to_string()
                        } else {
                            format!("{}.{a}", thing.word())
                        }
                    }),
                };
                if let (Some(f), Some(n)) = (self.say(Level::Breaks, at, "undeclared", &[&shown]), near) {
                    f.more.push(Say::new("did_you_mean", &[&n]));
                }
            } else {
                self.elsewhere(&shown, at, rest);
            }
            return Ty::Any;
        };
        let one = self.instance(thing, t, n);
        let Some(block) = block else {
            self.behind(&shown, at, rest);
            return Ty::Any;
        };
        if matches!(one, Ty::Any) {
            self.behind_type(thing, t, *block, at, rest);
        }
        let b = &self.m.blocks[*block].body;
        let (count, each) = (b.attr("count").is_some(), b.attr("for_each").is_some());
        let from = Some((thing, t));
        match rest.first().map(|s| &s.kind) {
            None if count => Ty::List(one.owned(thing, t, "").into()),
            None if each => Ty::Map(one.owned(thing, t, "").into()),
            None => one.owned(thing, t, ""),
            Some(StepKind::Name(_)) if count => {
                self.say(Level::Breaks, at, "needs_index_count", &[&shown]);
                Ty::Any
            }
            Some(StepKind::Name(_)) if each => {
                self.say(Level::Breaks, at, "needs_index_each", &[&shown]);
                Ty::Any
            }
            Some(StepKind::Index(e) | StepKind::DotIndex(e)) if !count && !each => {
                // Only a fixed key is part of the reference; everything else is decided later.
                if matches!(e.kind, Kind::Number(_) | Kind::Text(_)) {
                    self.say(Level::Breaks, at, "index_without", &[&shown]);
                }
                Ty::Any
            }
            // Its content is not known; that was said above.
            Some(_) if matches!(one, Ty::Any) => Ty::Any,
            Some(StepKind::Index(e) | StepKind::DotIndex(e)) => {
                let fixed = matches!(e.kind, Kind::Number(_) | Kind::Text(_));
                self.follow(one, &rest[1..], &shown, from, fixed)
            }
            Some(StepKind::Star | StepKind::DotStar) if each => Ty::Any,
            Some(StepKind::Star | StepKind::DotStar) if count => self.follow(Ty::List(one.into()), rest, &shown, from, false),
            Some(_) => self.follow(one, rest, &shown, from, !matches!(rest[0].kind, StepKind::Star | StepKind::DotStar)),
        }
    }

    /// The member of a loop: when the loop has no members, nobody ever notices a wrong name.
    fn follow_asleep(&mut self, t: Ty, steps: &[Step], shown: &str) -> Ty {
        self.around.asleep += 1;
        let t = self.follow(t, steps, shown, None, false);
        self.around.asleep -= 1;
        t
    }
    /// Declared nowhere in what we could read, but a part of the folder is missing: neither wrong nor checked.
    fn elsewhere(&mut self, shown: &str, at: Span, steps: &[Step]) {
        if self.quiet == 0 {
            // `path` has counted it as checked.
            self.out.names = self.out.names.saturating_sub(1);
        }
        self.skip("skip_elsewhere", &[], &format!("`{}`", clean(shown)), Some(at), 1 + names_in(steps));
    }
    /// Names behind a value whose content nobody can know from the code: counted, never called right.
    fn behind(&mut self, shown: &str, at: Span, steps: &[Step]) {
        let names = names_in(steps);
        if names > 0 {
            self.skip("skip_behind", &[], &format!("`{}`", clean(shown)), Some(at), names);
        }
    }
    /// The same for a resource, with the reason why its content is not known.
    fn behind_type(&mut self, thing: Thing, name: &str, block: usize, at: Span, steps: &[Step]) {
        let names = names_in(steps);
        if names == 0 {
            return;
        }
        let full = self.owner(&self.m.blocks[block]);
        if full != self.lists.provider {
            let own = self.lists.provider.clone();
            return self.skip("skip_other_provider", &[&own], &full, Some(at), names);
        }
        match self.against {
            Against::Nothing(k) => self.skip(k.why, &k.args.iter().map(|a| a.as_str()).collect::<Vec<_>>(), "", Some(at), names),
            // A type that does not exist is reported where it is declared.
            Against::Version(v, _) if self.lists.known(thing, name, *v) == Known::No => {}
            Against::Version(v, _) => self.skip("skip_type", &[&self.lists.versions()[*v].to_string()], &format!("`{name}`"), Some(at), names),
        }
    }
    /// Goes the steps after a value and says where they lead. `from`: the type of the provider that this value belongs to.
    /// `firm`: OpenTofu checks this reference without calculating it, so `try` does not help against a wrong name.
    fn follow(&mut self, start: Ty, steps: &[Step], shown: &str, from: Option<(Thing, &str)>, firm: bool) -> Ty {
        self.follow_from(start, steps, shown, "", from.map(|f| (f.0, f.1.into())), (firm, from.is_some()))
    }
    /// `path`: the way from the resource to the start. `direct`: the resource is named right here. When its value came through a
    /// local value, a loop or an output, OpenTofu reads it only while calculating.
    fn follow_from(&mut self, start: Ty, steps: &[Step], shown: &str, path: &str, mut from: Option<(Thing, Box<str>)>, (mut firm, direct): (bool, bool)) -> Ty {
        let mut ty = start;
        let mut shown = shown.to_string();
        let mut path = path.to_string();
        let mut i = 0;
        while let Some(s) = steps.get(i) {
            i += 1;
            if let Ty::Own(o) = &ty {
                from = Some((o.thing, o.name.clone()));
                path = o.path.clone();
                ty = o.ty.clone();
            }
            let module = module_itself(&shown).map(|m| m.to_string());
            let silent = !firm && (self.around.trying > 0 || self.around.chosen > 0 && !direct && module.is_none());
            let from_ref = from.as_ref().map(|f| (f.0, &*f.1));
            let at = At { thing: from_ref.map_or(Thing::Resource, |f| f.0), name: from_ref.map_or("", |f| f.1), shown: shown.clone(), path: path.clone() };
            // A key in quotes is the same as a name after a dot, for objects.
            let name: Option<&str> = match &s.kind {
                StepKind::Name(n) => Some(n),
                StepKind::Index(e) => match (&e.kind, &ty) {
                    (Kind::Text(t), Ty::Object(_)) => Some(t),
                    _ => None,
                },
                _ => None,
            };
            let next = match (&ty, &s.kind, name) {
                (Ty::Any, ..) => {
                    self.behind(&shown, s.span, &steps[i - 1..]);
                    return Ty::Any;
                }
                (_, StepKind::Star | StepKind::DotStar, _) => {
                    let one = match &ty {
                        Ty::List(t) | Ty::Set(t) => (**t).clone(),
                        Ty::Tuple(_) => member(&ty),
                        Ty::Map(_) => Ty::Any,
                        t => t.clone(),
                    };
                    // How many of the following steps go into each member? After `.*` the names and the numbers after a dot
                    // (HCL, parser.go: `foo.bar.*.baz.0.foo`), after `[*]` everything.
                    let inner = match s.kind {
                        StepKind::Star => steps.len(),
                        _ => i + steps[i..].iter().take_while(|x| matches!(x.kind, StepKind::Name(_) | StepKind::DotIndex(_))).count(),
                    };
                    let out = self.follow_from(one, &steps[i..inner], &format!("{shown}[*]"), &path, from.clone(), (false, direct));
                    ty = Ty::List(out.into());
                    shown.push_str("[*]");
                    i = inner;
                    firm = false;
                    continue;
                }
                (Ty::Shape(n), _, Some(name)) => {
                    self.count_name();
                    let shape = self.lists.shape(*n);
                    if let (Some(f), 0) = (from_ref, self.quiet) {
                        let about = About { thing: f.0, name: f.1.to_string(), path: joined(&path, name), read: true };
                        self.out.reads.insert((about, s.span));
                    }
                    if let Some(a) = shape.arg(name) {
                        if a.old && from.is_some() {
                            self.about(Level::Old, s.span, "old_attribute", &[name, &shown], &at, name, true);
                        }
                        a.ty.clone()
                    } else if let Some(b) = shape.block(name) {
                        let one = Ty::Shape(b.shape);
                        match b.nesting {
                            Nesting::Single | Nesting::Group => one,
                            Nesting::List => Ty::List(one.into()),
                            Nesting::Set => Ty::Set(one.into()),
                            Nesting::Map => Ty::Map(one.into()),
                        }
                    } else {
                        if !silent {
                            self.unknown(s.span, "no_attribute", name, &at, &shape, true);
                            self.sleeps(direct);
                        }
                        return Ty::Any;
                    }
                }
                (Ty::Object(l), _, Some(name)) => {
                    self.count_name();
                    match l.iter().find(|f| *f.name == *name) {
                        Some(f) => {
                            let ty = f.ty.clone();
                            if from_ref.is_some_and(|x| self.silently_old(x.0, x.1, &joined(&path, name), How::Read)) {
                                self.about(Level::Old, s.span, "old_attribute", &[name, &shown], &at, name, true);
                            }
                            ty
                        }
                        None => {
                            if !silent {
                                let all: Vec<&str> = l.iter().map(|f| &*f.name).collect();
                                match module {
                                    Some(m) => self.say_near(Level::Breaks, s.span, "no_output", &[name, &m], all.into_iter()),
                                    None => self.say_near(Level::Breaks, s.span, "no_attribute", &[name, &shown], all.into_iter()),
                                }
                            }
                            return Ty::Any;
                        }
                    }
                }
                (Ty::Map(t), StepKind::Name(_) | StepKind::Index(_) | StepKind::DotIndex(_), _) => (**t).clone(),
                (Ty::List(t), StepKind::Index(_) | StepKind::DotIndex(_), _) => (**t).clone(),
                (Ty::Tuple(_), StepKind::Index(_) | StepKind::DotIndex(_), _) => member(&ty),
                (Ty::Object(_), StepKind::Index(_) | StepKind::DotIndex(_), _) => {
                    self.behind(&shown, s.span, &steps[i..]);
                    return Ty::Any;
                }
                (Ty::List(_) | Ty::Tuple(_), StepKind::Name(n), _) => {
                    if !silent {
                        self.broken_step(s.span, "list_needs_index", &[&shown, n], &at, from_ref);
                        self.sleeps(direct);
                    }
                    return Ty::Any;
                }
                (Ty::Set(_), _, _) => {
                    if !silent {
                        self.broken_step(s.span, "set_without_index", &[&shown], &at, from_ref);
                        self.sleeps(direct);
                    }
                    return Ty::Any;
                }
                (Ty::Shape(_), StepKind::Index(e) | StepKind::DotIndex(e), _) => {
                    if !silent && matches!(e.kind, Kind::Number(_)) {
                        self.broken_step(s.span, "no_index_here", &[&shown], &at, from_ref);
                        self.sleeps(direct);
                    }
                    return Ty::Any;
                }
                // The last kinds: a text, a number, yes/no.
                _ => {
                    if !silent {
                        self.broken_step(s.span, "no_parts", &[&shown, word(&ty)], &at, from_ref);
                        self.sleeps(direct);
                    }
                    return Ty::Any;
                }
            };
            ty = next;
            match (&s.kind, name) {
                (StepKind::Name(n), _) => {
                    shown = if shown.is_empty() { n.to_string() } else { format!("{shown}.{n}") };
                    path = joined(&path, n);
                }
                (StepKind::Index(e) | StepKind::DotIndex(e), _) => {
                    if !matches!(e.kind, Kind::Number(_) | Kind::Text(_)) {
                        firm = false;
                    }
                    match &e.kind {
                        Kind::Number(n) => shown.push_str(&format!("[{n}]")),
                        Kind::Text(t) => shown.push_str(&format!("[\"{t}\"]")),
                        _ => shown.push_str("[...]"),
                    }
                    // `x["name"]` of an object.
                    if let Some(n) = name {
                        path = joined(&path, n);
                    }
                }
                _ => {}
            }
        }
        match from {
            Some((thing, name)) => ty.owned(thing, &name, &path),
            None => ty,
        }
    }
    /// A wrong step after the value of a loop, or after a local value in a `dynamic` block: OpenTofu reads it only when the loop
    /// has members. With `count = 0` it stays asleep for ever, so it is no break.
    fn sleeps(&mut self, direct: bool) {
        if let (false, true, 0, Some(f)) = (direct, self.around.asleep > 0, self.quiet, self.out.findings.last_mut()) {
            if f.level == Level::Breaks {
                f.level = Level::Look;
            }
        }
    }
    fn broken_step(&mut self, span: Span, code: &'static str, args: &[&str], at: &At, from: Option<(Thing, &str)>) {
        if from.is_some() {
            self.about(Level::Breaks, span, code, args, at, "", true);
        } else {
            self.say(Level::Breaks, span, code, args);
        }
    }
}
