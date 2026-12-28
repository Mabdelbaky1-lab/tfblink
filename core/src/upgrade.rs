//! Questions about a whole project: is it right for one version, what changes on the way to another one, how far can it go.
use crate::{
    check::*,
    facts::{in_lang, Facts, When},
    lists::*,
    project::*,
    syntax::*,
    version::{self, Rule, Version},
    words::{self, Lang, Say},
};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};

/// Everything a question needs.
#[derive(Clone, Copy)]
pub struct Room<'a> {
    pub project: &'a Project,
    pub lists: &'a Lists,
    pub facts: &'a Facts,
}
/// One place where the work of the plug-in starts, with the version that counts there.
#[derive(Clone, Debug)]
pub struct Root {
    pub module: usize,
    pub from: Choice,
    /// None: only one version was asked about.
    pub to: Option<Version>,
}
impl Root {
    /// The code stands in the wished big version already, for example in the pull request of a robot that has changed the lock file
    /// and the rule. Then nobody can say "wrong before the step": where the project comes from is not written there any more.
    pub fn arrived(&self) -> bool {
        match (&self.from, self.to) {
            (Choice::Known(v, how), Some(to)) => *v == to || v.0 == to.0 && *v < to && matches!(how, How::Before(_) | How::Rules(_)),
            _ => false,
        }
    }
}
/// What one folder has to do: one line of the table for many folders.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    pub breaks: usize,
    pub before: usize,
    pub rule: usize,
    pub old: usize,
    pub look: usize,
    pub names: usize,
    pub skipped: usize,
}
/// What one check of a module with one version has found: places with their codes, names, names left out.
type Seen = BTreeMap<(usize, Option<Version>), (BTreeSet<(Span, &'static str)>, usize, usize)>;
/// A sentence about no line in particular.
pub struct General {
    pub text: String,
    pub source: String,
    pub since: Version,
}
#[derive(Default)]
pub struct Answer {
    pub roots: Vec<Root>,
    pub findings: Vec<Finding>,
    /// Places that were wrong before the step. They are not counted as broken by it.
    pub before: Vec<Finding>,
    pub general: Vec<General>,
    pub skips: Vec<Skip>,
    pub files: usize,
    pub lines: usize,
    /// Names that were compared, and names that were not.
    pub names: usize,
    pub names_skipped: usize,
    /// Folders outside of what the person named, read because the code calls them.
    pub added: Vec<String>,
    seen: Seen,
}
impl Answer {
    /// Names that no list has and that look like no known one. A newer version may have them, or somebody invented them.
    pub fn unknown_names(&self) -> usize {
        self.findings.iter().filter(|f| f.level == Level::Look && f.more.iter().any(|m| m.code == "lists_end")).count()
    }
    pub fn count(&self, l: Level) -> usize {
        self.findings.iter().filter(|f| f.level == l).count()
    }
    /// 0: nothing breaks. 1: something breaks, or was wrong before and still is. 2: nothing could be checked. With `strict` 3: nothing breaks, but
    /// not everything was checked, or a name stands in none of the lists.
    pub fn exit(&self, strict: bool) -> i32 {
        if self.count(Level::Breaks) + self.before.len() > 0 {
            1
        } else if self.names == 0 || self.files == 0 {
            2
        } else if strict && (self.names_skipped > 0 || !self.skips.is_empty() || self.unknown_names() > 0) {
            3
        } else {
            0
        }
    }
}

impl Room<'_> {
    fn known(&self) -> &[Version] {
        self.lists.versions()
    }
    /// The roots with their versions. `given` stands above everything that the code says.
    pub fn check_roots(&self) -> Vec<Root> {
        self.roots(None, None)
    }
    fn roots(&self, given: Option<Version>, step: Option<Version>) -> Vec<Root> {
        self.project
            .roots()
            .into_iter()
            .map(|module| Root { module, from: self.project.choose(module, &self.lists.provider, given, step, self.known(), &self.facts.withdrawn), to: None })
            .collect()
    }
    fn against(&self, c: &Choice) -> Against {
        let provider = self.lists.provider.as_str();
        let skip = |why: &'static str, args: &[&str]| {
            Against::Nothing(Skip { why, args: args.iter().map(|a| a.to_string()).collect(), item: String::new(), span: None, names: 0 })
        };
        match c {
            Choice::Known(v, how) => match self.lists.number(*v) {
                Some(n) => Against::Version(n, n + 1 == self.known().len() && matches!(how, How::Rules(_) | How::Newest)),
                None => skip("skip_no_list", &[&v.to_string(), provider, ""]),
            },
            Choice::NoList(v, _) => {
                let at = self.known().partition_point(|k| k < v);
                let near: Vec<String> =
                    [at.checked_sub(1), Some(at)].into_iter().flatten().filter_map(|i| self.known().get(i)).map(|v| v.to_string()).collect();
                skip("skip_no_list", &[&v.to_string(), provider, &near.join(", ")])
            }
            Choice::NothingFits(r) => skip("skip_nothing_fits", &[r, provider]),
            Choice::Unclear(r) => skip("skip_unclear_rule", &[r, provider]),
        }
    }
    /// Every folder against its version of today.
    pub fn today(&self, roots: &[Root]) -> Answer {
        let mut a = Answer::default();
        self.run(&self.jobs(roots, |r| r.from.clone()), &mut a);
        a
    }
    /// Which modules are checked against which versions.
    fn jobs(&self, roots: &[Root], of: impl Fn(&Root) -> Choice) -> BTreeMap<usize, Vec<(Option<Version>, Against)>> {
        let mut jobs: BTreeMap<usize, Vec<(Option<Version>, Against)>> = BTreeMap::new();
        for r in roots {
            let c = of(r);
            let v = match &c {
                Choice::Known(v, _) | Choice::NoList(v, _) => Some(*v),
                _ => None,
            };
            let mut reach = BTreeSet::new();
            self.project.reach(r.module, &mut reach);
            for m in reach {
                let l = jobs.entry(m).or_default();
                if !l.iter().any(|x| x.0 == v) {
                    l.push((v, self.against(&c)));
                }
            }
        }
        jobs
    }
    /// Runs all checks and puts the results together. Code of others is summed up at the place where it is called.
    fn run(&self, jobs: &BTreeMap<usize, Vec<(Option<Version>, Against)>>, a: &mut Answer) -> BTreeSet<(About, Span)> {
        let mut reads = BTreeSet::new();
        let mut foreign: BTreeMap<usize, (usize, String)> = BTreeMap::new();
        for (m, l) in jobs {
            let module = &self.project.modules[*m];
            let mut names = (0, 0);
            for (v, against) in l {
                let c = check(self.project, *m, self.lists, self.facts, against);
                let breaks = c.findings.iter().filter(|f| f.level == Level::Breaks).count();
                if module.foreign {
                    if breaks > 0 {
                        foreign.insert(*m, (breaks, v.map_or(String::new(), |v| v.to_string())));
                    }
                    continue;
                }
                let skipped = c.skips.iter().map(|s| s.names).sum();
                a.seen.insert((*m, *v), (c.findings.iter().map(|f| (f.span, f.what.code)).collect(), c.names, skipped));
                names = (names.0.max(c.names), names.1.max(skipped));
                a.findings.extend(c.findings);
                a.skips.extend(c.skips);
                reads.extend(c.reads);
            }
            if !module.foreign {
                a.names += names.0;
                a.names_skipped += names.1;
                a.files += module.files.len();
                a.lines += module.files.iter().map(|f| self.project.files[*f].line_count()).sum::<usize>();
            }
        }
        for m in jobs.keys().map(|m| &self.project.modules[*m]).filter(|m| !m.foreign) {
            for (name, (block, target)) in &m.calls {
                let Target::Here(i) = target else { continue };
                if !self.project.modules[*i].foreign {
                    continue;
                }
                let mut reach = BTreeSet::new();
                self.project.reach(*i, &mut reach);
                let n: usize = reach.iter().filter_map(|i| foreign.get(i)).map(|x| x.0).sum();
                let version = reach.iter().filter_map(|i| foreign.get(i)).map(|x| x.1.clone()).next();
                if let Some(v) = version {
                    let b = &m.blocks[*block];
                    let source =
                        b.body.attr("source").and_then(|a| if let Kind::Text(t) = &a.value.kind { Some(t.to_string()) } else { None }).unwrap_or_default();
                    a.findings.push(Finding {
                        span: b.kind.span,
                        level: Level::Breaks,
                        what: Say::new("foreign_breaks", &[name, &format!("`{source}`"), &n.to_string(), &v]),
                        more: vec![],
                        about: None,
                    });
                }
            }
        }
        a.findings.sort();
        // The same finding for two versions, or twice at one place.
        a.findings.dedup_by(|x, y| x.span == y.span && x.what == y.what);
        a.skips.sort();
        a.skips.dedup();
        reads
    }
    /// The files with code of the person that this answer is about, in the order of their paths.
    pub fn own_files(&self, a: &Answer) -> Vec<u32> {
        let modules: BTreeSet<usize> = a.seen.keys().map(|k| k.0).collect();
        // The files of the project are sorted by path.
        modules.iter().flat_map(|m| &self.project.modules[*m].files).map(|f| *f as u32).collect::<BTreeSet<_>>().into_iter().collect()
    }
    /// The numbers of each folder, in the order of `roots`.
    pub fn tally(&self, a: &Answer) -> Vec<Tally> {
        let mut home = BTreeMap::new();
        for (i, m) in self.project.modules.iter().enumerate() {
            home.extend(m.files.iter().map(|f| (*f as u32, i)));
        }
        let mut places: BTreeMap<usize, Vec<(&Finding, bool)>> = BTreeMap::new();
        for (f, before) in a.findings.iter().map(|f| (f, false)).chain(a.before.iter().map(|f| (f, true))) {
            if let Some(m) = home.get(&f.span.file) {
                places.entry(*m).or_default().push((f, before));
            }
        }
        let one = |r: &Root| {
            let version = r.to.or_else(|| Self::number_of(&r.from));
            let mut reach = BTreeSet::new();
            self.project.reach(r.module, &mut reach);
            let mut t = Tally::default();
            for m in reach {
                let own = a.seen.get(&(m, version));
                if let Some((_, names, skipped)) = own {
                    (t.names, t.skipped) = (t.names + names, t.skipped + skipped);
                }
                for (f, before) in places.get(&m).into_iter().flatten() {
                    // A folder that others call with another version can have places that do not count here.
                    let key = (f.span, f.what.code);
                    let elsewhere = || a.seen.iter().any(|(k, x)| k.0 == m && x.0.contains(&key));
                    if !own.is_some_and(|x| x.0.contains(&key)) && elsewhere() {
                        continue;
                    }
                    *match (before, f.level) {
                        (true, _) => &mut t.before,
                        (_, Level::Breaks) => &mut t.breaks,
                        (_, Level::Rule) => &mut t.rule,
                        (_, Level::Old) => &mut t.old,
                        (_, Level::Look) => &mut t.look,
                    } += 1;
                }
            }
            t
        };
        a.roots.iter().map(one).collect()
    }
    fn tests(&self, a: &mut Answer) {
        a.skips.extend(self.project.tests.iter().map(|i| Skip {
            why: "skip_tests",
            args: vec![],
            item: format!("`{}`", self.project.files[*i].path),
            span: None,
            names: 0,
        }));
    }

    /// Question 1: is everything right for the version that the code itself asks for (or for a given one)?
    pub fn check(&self, given: Option<Version>) -> Answer {
        let mut a = Answer { roots: self.roots(given, None), ..Answer::default() };
        let jobs = self.jobs(&a.roots, |r| r.from.clone());
        self.run(&jobs, &mut a);
        for r in &a.roots {
            if let Choice::NothingFits(rules) = &r.from {
                if let Some((_, at)) = self.project.rules(r.module, &self.lists.provider).into_iter().next() {
                    a.findings.push(Finding { span: at, level: Level::Look, what: Say::new("rules_fight", &[rules]), more: vec![], about: None });
                }
            }
        }
        self.withdrawn(&mut a);
        self.tests(&mut a);
        a
    }
    /// A version that was taken back by its makers, in the lock file or asked for.
    fn withdrawn(&self, a: &mut Answer) {
        for r in a.roots.clone() {
            if let Choice::Known(v, How::Lock(at)) | Choice::NoList(v, How::Lock(at)) = &r.from {
                if let Some(new) = version::instead_of(*v, &self.facts.withdrawn) {
                    a.findings.push(Finding {
                        span: *at,
                        level: Level::Look,
                        what: Say::new("withdrawn", &[&v.to_string(), &new.to_string()]),
                        more: vec![],
                        about: None,
                    });
                }
            }
        }
        if let Some((v, new)) = a.roots.iter().find_map(|r| r.to).and_then(|v| Some((v, version::instead_of(v, &self.facts.withdrawn)?))) {
            let t = |lang| words::text("withdrawn", &[v.to_string(), new.to_string()], lang);
            a.general.push(General { text: format!("{}\n{}", t(Lang::En), t(Lang::Ar)), source: String::new(), since: v });
        }
    }

    /// Question 2: what happens on the way from the version of today to `to`?
    pub fn upgrade(&self, given: Option<Version>, to: Version) -> Answer {
        let mut a = Answer { roots: self.roots(given, Some(to)), ..Answer::default() };
        a.roots.iter_mut().for_each(|r| r.to = Some(to));
        let coming: Vec<Root> = a.roots.iter().filter(|r| !r.arrived()).cloned().collect();
        let old = self.today(&coming);
        let jobs = self.jobs(&a.roots, |_| {
            if self.lists.number(to).is_some() {
                Choice::Known(to, How::Given)
            } else {
                Choice::NoList(to, How::Given)
            }
        });
        let reads = self.run(&jobs, &mut a);

        // What was wrong before is not broken by the step. Compared by place and name, because the sentence may change.
        let was: BTreeSet<(Span, Option<String>)> =
            old.findings.iter().filter(|f| f.level == Level::Breaks).map(|f| (f.span, f.what.args.first().cloned())).collect();
        let known = a.roots.iter().any(|r| matches!(r.from, Choice::Known(..)));
        let (before, new): (Vec<_>, Vec<_>) =
            a.findings.drain(..).partition(|f| known && f.level == Level::Breaks && was.contains(&(f.span, f.what.args.first().cloned())));
        (a.before, a.findings) = (before, new);

        let mut seen = BTreeSet::new();
        for r in a.roots.clone() {
            for (rule, at) in self.project.rules(r.module, &self.lists.provider) {
                if Rule::read(&rule).is_some_and(|r| !r.allows(to)) && seen.insert(at) && !self.is_foreign(at) {
                    a.findings.push(Finding {
                        span: at,
                        level: Level::Rule,
                        what: Say::new("rule_excludes", &[&rule, &to.to_string()]),
                        more: vec![],
                        about: None,
                    });
                }
            }
        }
        self.hints(&mut a, to, &reads);
        self.replacement_works_now(&mut a);
        self.withdrawn(&mut a);
        for r in a.roots.iter().filter(|r| !r.arrived()) {
            // Without the list of today nobody can tell "broken by the step" from "wrong for a long time".
            let Against::Nothing(s) = self.against(&r.from) else { continue };
            a.skips.push(match &r.from {
                Choice::NoList(v, _) => Skip { why: "skip_from", args: vec![v.to_string(), s.args.last().cloned().unwrap_or_default()], ..s },
                Choice::Unclear(rule) => Skip { why: "skip_from_unclear", args: vec![rule.clone()], ..s },
                _ => Skip { why: "skip_from_rule", args: vec![s.args.first().cloned().unwrap_or_default()], ..s },
            });
        }
        a.skips.sort();
        a.skips.dedup();
        a.findings.sort();
        a.findings.dedup();
        self.tests(&mut a);
        a
    }
    fn is_foreign(&self, at: Span) -> bool {
        self.project.modules.iter().any(|m| m.foreign && m.files.contains(&(at.file as usize)))
    }
    /// The version from which we count hints: the one of today, as far as it is known.
    fn number_of(c: &Choice) -> Option<Version> {
        match c {
            Choice::Known(v, _) | Choice::NoList(v, _) => Some(*v),
            _ => None,
        }
    }
    /// The hints of a step begin after this version. Where the code has arrived already, the whole last big step counts.
    fn hints_from(r: &Root) -> Option<Version> {
        match r.to {
            Some(to) if r.arrived() => Some(to.0.checked_sub(1).map_or(Version(0, 0, 0), |n| Version(n, u32::MAX, u32::MAX))),
            _ => Self::number_of(&r.from),
        }
    }
    fn hints(&self, a: &mut Answer, to: Version, reads: &BTreeSet<(About, Span)>) {
        let mut any = false;
        let mut done = BTreeSet::new();
        for r in a.roots.clone() {
            let from = Self::hints_from(&r).unwrap_or(Version(0, 0, 0));
            let mut reach = BTreeSet::new();
            self.project.reach(r.module, &mut reach);
            for (i, h) in self.facts.hints.iter().enumerate().filter(|(_, h)| from < h.since && h.since <= to) {
                for m in reach.iter().map(|m| &self.project.modules[*m]).filter(|m| !m.foreign) {
                    for b in &m.blocks {
                        let thing = Thing::from_word(&b.kind.text);
                        let name = if thing == Some(Thing::Provider) {
                            m.provider(b.label(0)).rsplit('/').next().unwrap_or("").to_string()
                        } else {
                            b.label(0).to_string()
                        };
                        let ours =
                            thing.is_some() && (name.starts_with("aws_") || thing == Some(Thing::Provider) && m.provider(b.label(0)) == self.lists.provider);
                        any |= ours;
                        if h.thing.is_none() || thing != h.thing || name != h.name || !ours {
                            continue;
                        }
                        // `owners`: written at all; `allow_unsafe_filter=true`: written with this value.
                        let stands = |u: &String| match u.split_once('=') {
                            Some((p, v)) => places(b, p, &When::Equals(v.into())).iter().any(|x| x.1.is_none()),
                            None => !places(b, u, &When::Present).is_empty(),
                        };
                        if h.unless.iter().any(stands) {
                            continue;
                        }
                        let more = if h.stops { vec![Say::new("can_stop", &[])] } else { vec![] };
                        for (at, value) in places(b, &h.path, &h.when) {
                            if done.insert((i, at)) {
                                let what = match value {
                                    Some(v) => Say { code: "hint_if", args: vec![h.text[0].clone(), v, h.text[1].clone()] },
                                    None => Say { code: "hint", args: h.text.to_vec() },
                                };
                                let about = About { thing: thing.unwrap_or(Thing::Resource), name: h.name.clone(), path: h.path.clone(), read: false };
                                a.findings.push(Finding { span: at, level: Level::Look, what, more: more.clone(), about: Some(about) });
                            }
                        }
                    }
                }
                if h.when == When::Import {
                    let blocks = reach.iter().map(|m| &self.project.modules[*m]).filter(|m| !m.foreign).flat_map(|m| &m.blocks);
                    for b in blocks.filter(|b| &*b.kind.text == "import") {
                        let to = b.body.attr("to").and_then(|a| dotted(&a.value)).unwrap_or_default();
                        if let (Some(id), true) = (b.body.attr("id"), to.split('.').next() == Some(&h.name)) {
                            if done.insert((i, id.name.span)) {
                                a.findings.push(Finding {
                                    span: id.name.span,
                                    level: Level::Look,
                                    what: Say { code: "hint", args: h.text.to_vec() },
                                    more: vec![],
                                    about: None,
                                });
                            }
                        }
                    }
                }
                if h.when == When::Read {
                    for (about, at) in reads.iter().filter(|(x, _)| Some(x.thing) == h.thing && x.name == h.name && x.path == h.path) {
                        if done.insert((i, *at)) {
                            a.findings.push(Finding {
                                span: *at,
                                level: Level::Look,
                                what: Say { code: "hint", args: h.text.to_vec() },
                                more: vec![],
                                about: Some(about.clone()),
                            });
                        }
                    }
                }
            }
        }
        if any {
            let from = a.roots.iter().filter_map(Self::hints_from).min().unwrap_or(Version(0, 0, 0));
            for h in self.facts.hints.iter().filter(|h| h.thing.is_none() && from < h.since && h.since <= to) {
                // Both languages; `report` takes the right one.
                a.general.push(General {
                    text: format!("{}\n{}", in_lang(&h.text, Lang::En), in_lang(&h.text, Lang::Ar)),
                    source: h.source.clone(),
                    since: h.since,
                });
            }
        }
    }
    /// A new name that already works today can be written before the update, one step at a time.
    fn replacement_works_now(&self, a: &mut Answer) {
        let from: Vec<Version> = a.roots.iter().filter_map(|r| if let Choice::Known(v, _) = r.from { Some(v) } else { None }).collect();
        let Some(oldest) = from.iter().min().and_then(|v| self.lists.number(*v)) else { return };
        if from.len() < a.roots.len() || a.roots.iter().any(Root::arrived) {
            return;
        }
        for f in a.findings.iter_mut().filter(|f| f.level != Level::Look) {
            let Some(new) = f.about.as_ref().and_then(|x| crate::patch::new_name(self.facts, x)) else { continue };
            // Only after an advice that names it.
            if !f.more.iter().any(|m| matches!(m.code, "instead" | "write_instead" | "read_instead")) {
                continue;
            }
            let about = f.about.as_ref().map(|x| (x.thing, x.name.clone()));
            let Some((thing, name)) = about else { continue };
            if let Known::Shape(s) = self.lists.known(thing, &name, oldest) {
                if has_path(self.lists, s, &new) {
                    f.more.push(Say::new("works_now", &[&self.known()[oldest].to_string()]));
                }
            }
        }
    }

    /// Every word that stands anywhere in the files: more than the names that are used, never less.
    fn words(&self) -> BTreeSet<&[u8]> {
        let word = |c: &u8| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-');
        self.project.files.iter().flat_map(|f| f.text.split(move |c| !word(c))).filter(|w| !w.is_empty()).collect()
    }
    /// The versions at which one type changes in a way that this code can notice: a name that stands in it, or something that is needed only before
    /// or only after.
    fn turns(&self, thing: Thing, name: &str, words: &BTreeSet<&[u8]>, points: &mut BTreeSet<usize>) {
        let mut last = None;
        for (i, now) in self.lists.changes(thing, name) {
            let mut seen = true;
            if let (Some(Known::Shape(a)), Known::Shape(b)) = (last, now) {
                // Both ways, because the range goes both ways: what is needed only in the older version is missing when somebody goes back.
                seen = [(a, b), (b, a)].into_iter().any(|(a, b)| {
                    let mut seen = false;
                    compare(self.lists, a, b, "", &mut |what, path, _| {
                        seen |= match what {
                            "old" | "not_old" => false,
                            "came_required" | "required" | "block" | "argument" => true,
                            _ => path.rsplit('.').next().is_some_and(|n| words.contains(n.as_bytes())),
                        }
                    });
                    seen
                });
            }
            if seen {
                points.insert(i);
            }
            last = Some(now);
        }
    }

    /// Question 3: up to which version does the code stay right without a change, and from which one on?
    pub fn range(&self, given: Option<Version>) -> Range {
        let roots = self.roots(given, None);
        let start = roots.iter().filter_map(|r| if let Choice::Known(v, _) = r.from { self.lists.number(v) } else { None }).min();
        let last = self.known().len() - 1;
        // Only versions at which something used here changes can give another answer.
        let mut points = BTreeSet::from([0]);
        for i in 1..=last {
            if self.lists.is_complete(i) != self.lists.is_complete(i - 1) {
                points.insert(i);
            }
        }
        let mut jobs: BTreeSet<usize> = BTreeSet::new();
        roots.iter().for_each(|r| self.project.reach(r.module, &mut jobs));
        let types: BTreeSet<(Thing, &str)> = jobs
            .iter()
            .flat_map(|m| &self.project.modules[*m].blocks)
            .flat_map(|b| core::iter::once(b).chain(&b.body.blocks))
            .filter_map(|b| Some((Thing::from_word(&b.kind.text)?, b.label(0))))
            .collect();
        let words = self.words();
        types.iter().for_each(|(t, name)| self.turns(*t, name, &words, &mut points));
        points.extend(self.lists.changes(Thing::Provider, "aws").iter().map(|c| c.0));
        let at = |v: usize| {
            let mut a = Answer::default();
            let jobs: BTreeMap<usize, _> = jobs.iter().map(|m| (*m, vec![(Some(self.known()[v]), Against::Version(v, false))])).collect();
            self.run(&jobs, &mut a);
            a
        };
        let breaks =
            |a: &Answer| -> BTreeSet<(Span, Say)> { a.findings.iter().filter(|f| f.level == Level::Breaks).map(|f| (f.span, f.what.clone())).collect() };
        let start = start.unwrap_or(last);
        let base = at(start);
        let wrong_now = breaks(&base);
        let mut r = Range {
            roots,
            start: self.known()[start],
            highest: self.known()[last],
            lowest: self.known()[0],
            newest: self.known()[last],
            oldest: self.known()[0],
            next: None,
            before: None,
            unsure: vec![],
            open_rules: vec![],
            now: base,
        };
        // A type whose content is missing in some versions could break there without our noticing.
        let gaps = |a: &Answer| -> Vec<String> { a.skips.iter().filter(|s| s.why == "skip_type").map(|s| s.item.clone()).collect() };
        let mut unsure = BTreeSet::new();
        for p in points.range(start + 1..) {
            let mut a = at(*p);
            unsure.extend(gaps(&a));
            a.findings.retain(|f| f.level == Level::Breaks && !wrong_now.contains(&(f.span, f.what.clone())));
            if !a.findings.is_empty() {
                r.highest = self.known()[p - 1];
                r.next = Some((self.known()[*p], a));
                break;
            }
        }
        // Downwards: every point covers the versions from itself to the next one.
        let mut below = start;
        while let Some(p) = points.range(..=below).next_back().copied() {
            if p < start {
                let mut a = at(p);
                unsure.extend(gaps(&a));
                a.findings.retain(|f| f.level == Level::Breaks && !wrong_now.contains(&(f.span, f.what.clone())));
                if !a.findings.is_empty() {
                    // The next point ends what this one covers; the version where we started is right in any case.
                    let good = points.range(p + 1..).next().map_or(start, |n| start.min(*n));
                    r.lowest = self.known()[good];
                    r.before = Some((self.known()[good - 1], a));
                    break;
                }
            }
            if p == 0 {
                break;
            }
            below = p - 1;
        }
        // A rule without an upper end lets the next big version in on the day it comes.
        let next = Version(self.known()[last].0 + 1, 0, 0);
        for root in &r.roots {
            let m = &self.project.modules[root.module];
            let rules = self.project.rules(root.module, &self.lists.provider);
            let read: Vec<Option<Rule>> = rules.iter().map(|x| Rule::read(&x.0)).collect();
            if m.locks.is_empty() && !read.is_empty() && read.iter().all(|x| x.as_ref().is_some_and(|x| x.allows(next))) {
                let own = rules.iter().find(|x| m.files.contains(&(x.1.file as usize)));
                if let Some((rule, at)) = own {
                    r.open_rules.push(Finding {
                        span: *at,
                        level: Level::Look,
                        what: Say::new("open_rule", &[rule, &next.0.to_string()]),
                        more: vec![],
                        about: None,
                    });
                }
            }
        }
        unsure.extend(gaps(&r.now));
        r.unsure = unsure.into_iter().collect();
        r
    }
}
pub struct Range {
    pub roots: Vec<Root>,
    pub start: Version,
    pub highest: Version,
    pub lowest: Version,
    pub newest: Version,
    pub oldest: Version,
    /// The first newer version with new breaks, and these.
    pub next: Option<(Version, Answer)>,
    /// The last older version with breaks.
    pub before: Option<(Version, Answer)>,
    /// Types that are not completely known in every version that was looked at: they may break earlier.
    pub unsure: Vec<String>,
    /// Rules that will let the next big version in, where no lock file holds it back.
    pub open_rules: Vec<Finding>,
    pub now: Answer,
}

/// Where a hint counts in a block. With a text: the value there is not known, and the hint counts only for this one.
fn places(b: &Block, path: &str, when: &When) -> Vec<(Span, Option<String>)> {
    let place = b.labels.first().map_or(b.kind.span, |l| l.span);
    if *when == When::Always {
        return vec![(place, None)];
    }
    let mut out = vec![];
    look(&b.body, place, path, when, &mut out);
    out
}
fn look(b: &Body, place: Span, path: &str, when: &When, out: &mut Vec<(Span, Option<String>)>) {
    let (first, rest) = path.split_once('.').map_or((path, None), |x| (x.0, Some(x.1)));
    let mut found = false;
    let inner = b.blocks.iter().filter_map(|x| match &*x.kind.text {
        "dynamic" if x.label(0) == first => x.body.block("content").map(|c| (&c.body, x.labels[0].span)),
        k if k == first => Some((&x.body, x.kind.span)),
        _ => None,
    });
    for (body, at) in inner {
        found = true;
        match rest {
            Some(r) => look(body, at, r, when, out),
            None if *when == When::Present => out.push((at, None)),
            None => {}
        }
    }
    // `x = null` is the same as nothing.
    let written = |a: &&Attr| rest.is_some() || !matches!(a.value.kind, Kind::Null) || matches!(when, When::Equals(w) if w.is_empty());
    if let Some(a) = b.attr(first).filter(written) {
        found = true;
        match (rest, when) {
            (None, When::Present) => out.push((a.name.span, None)),
            (None, When::Equals(want)) => {
                let have = match &a.value.kind {
                    Kind::Text(t) => Some(t.to_string()),
                    Kind::Bool(b) => Some(b.to_string()),
                    Kind::Number(n) => Some(n.to_string()),
                    Kind::Null => Some(String::new()),
                    _ => None,
                };
                match have {
                    Some(h) if h == *want => out.push((a.name.span, None)),
                    Some(_) => {}
                    None => out.push((a.name.span, Some(want.clone()))),
                }
            }
            _ => {}
        }
    }
    if !found && rest.is_none() && *when == When::Missing {
        out.push((place, None));
    }
}

/// One change in the life of a type.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub version: Version,
    /// `came`, `gone`, `old`, `not_old`, `required`, `optional`, `read_only`, `kind`, `block`
    pub what: &'static str,
    /// "" is the type itself.
    pub path: String,
    /// The kind of value, where it matters.
    pub kind: String,
}
/// Question 4: everything that ever changed in one type.
pub fn history(lists: &Lists, thing: Thing, name: &str) -> Vec<Event> {
    let mut out = vec![];
    let mut before = Known::Unsure;
    // The last content that the lists knew. When some versions between know only the name, the next content is compared with this one.
    let mut last = None;
    for (i, now) in lists.changes(thing, name) {
        let v = lists.versions()[i];
        let mut add = |what: &'static str, path: &str, kind: String| out.push(Event { version: v, what, path: path.to_string(), kind });
        match (before, now) {
            (Known::Shape(_) | Known::NameOnly | Known::Unsure, Known::Shape(b)) if last.is_some() => compare(lists, last.unwrap_or(b), b, "", &mut add),
            (Known::Shape(_) | Known::NameOnly, Known::No) => add("gone", "", String::new()),
            // Whether it is new, the lists know only when they knew that it was not there before.
            (Known::No, Known::Shape(_) | Known::NameOnly) => add("came", "", String::new()),
            // Never "new" here: older lists were only silent about it.
            (Known::Unsure, Known::Shape(_) | Known::NameOnly) => add("first", "", String::new()),
            _ => {}
        }
        match now {
            Known::Shape(s) => last = Some(s),
            Known::No => last = None,
            _ => {}
        }
        if now != Known::Unsure {
            before = now;
        }
    }
    out
}
/// How many names the newest known content of a type has, with everything inside of its blocks.
pub fn size(lists: &Lists, thing: Thing, name: &str) -> usize {
    fn count(lists: &Lists, s: u32) -> usize {
        let s = lists.shape(s);
        s.args.len() + s.blocks.iter().map(|b| 1 + count(lists, b.1.shape)).sum::<usize>()
    }
    let newest = lists.changes(thing, name).into_iter().rev().find_map(|c| if let Known::Shape(s) = c.1 { Some(s) } else { None });
    newest.map_or(0, |s| count(lists, s))
}
fn compare(lists: &Lists, a: u32, b: u32, path: &str, add: &mut dyn FnMut(&'static str, &str, String)) {
    if a == b {
        return;
    }
    let (x, y) = (lists.shape(a), lists.shape(b));
    let way = |n: &str| if path.is_empty() { n.to_string() } else { format!("{path}.{n}") };
    if x.old != y.old {
        add(if y.old { "old" } else { "not_old" }, path, String::new());
    }
    let names: BTreeSet<&str> =
        x.args.iter().map(|n| &*n.0).chain(x.blocks.iter().map(|n| &*n.0)).chain(y.args.iter().map(|n| &*n.0)).chain(y.blocks.iter().map(|n| &*n.0)).collect();
    for n in names {
        let here = way(n);
        match (x.arg(n), x.block(n), y.arg(n), y.block(n)) {
            (None, None, Some(q), _) => add(
                if q.required {
                    "came_required"
                } else if q.can_be_set() {
                    "came"
                } else {
                    "came_read"
                },
                &here,
                kind_text(lists, &q.ty),
            ),
            (None, None, _, Some(i)) => add(if i.min > 0 { "came_required" } else { "came" }, &here, "{ }".into()),
            (_, _, None, None) => add("gone", &here, String::new()),
            (Some(_), _, _, Some(_)) => add("block", &here, String::new()),
            (_, Some(_), Some(q), _) => add("argument", &here, kind_text(lists, &q.ty)),
            (Some(p), _, Some(q), _) => {
                if p.old != q.old {
                    add(if q.old { "old" } else { "not_old" }, &here, String::new());
                }
                if p.required != q.required {
                    add(if q.required { "required" } else { "optional" }, &here, String::new());
                } else if p.can_be_set() != q.can_be_set() {
                    add(if q.can_be_set() { "optional" } else { "read_only" }, &here, String::new());
                }
                match (inner(&p.ty), inner(&q.ty)) {
                    (Some(s), Some(t)) => compare(lists, s, t, &here, add),
                    _ if p.ty != q.ty => add("kind", &here, format!("{} -> {}", kind_text(lists, &p.ty), kind_text(lists, &q.ty))),
                    _ => {}
                }
            }
            (_, Some(p), _, Some(q)) => {
                if p.min == 0 && q.min > 0 {
                    add("required", &here, String::new());
                } else if p.min > 0 && q.min == 0 {
                    add("optional", &here, String::new());
                }
                if p.nesting != q.nesting || p.max != q.max {
                    let word = |i: &Inner| match (i.nesting, i.max) {
                        (Nesting::Single | Nesting::Group, _) | (_, 1) => "1".to_string(),
                        (_, 0) => "*".to_string(),
                        (_, n) => format!("{n}"),
                    };
                    if word(p) != word(q) {
                        add("times", &here, format!("{} -> {}", word(p), word(q)));
                    }
                }
                compare(lists, p.shape, q.shape, &here, add);
            }
        }
    }
}
fn inner(t: &Ty) -> Option<u32> {
    match t {
        Ty::Shape(s) => Some(*s),
        Ty::List(t) | Ty::Set(t) | Ty::Map(t) => inner(t),
        _ => None,
    }
}
/// The type as somebody would write it for a variable.
pub fn kind_text(lists: &Lists, t: &Ty) -> String {
    match t {
        Ty::Own(o) => kind_text(lists, &o.ty),
        Ty::Any => "any".into(),
        Ty::Text => "string".into(),
        Ty::Number => "number".into(),
        Ty::Bool => "bool".into(),
        Ty::List(t) => format!("list({})", kind_text(lists, t)),
        Ty::Set(t) => format!("set({})", kind_text(lists, t)),
        Ty::Map(t) => format!("map({})", kind_text(lists, t)),
        Ty::Tuple(_) => "tuple".into(),
        Ty::Object(f) => format!("object({{ {} }})", f.iter().map(|f| f.name.to_string()).collect::<Vec<_>>().join(", ")),
        Ty::Shape(s) => format!("object({{ {} }})", lists.shape(*s).args.iter().map(|a| a.0.to_string()).collect::<Vec<_>>().join(", ")),
    }
}
