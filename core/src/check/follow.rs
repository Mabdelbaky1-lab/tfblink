//! References: what a name in a value means, and where the names after its dots lead.
use super::*;

impl<'a> Check<'a> {
    pub(super) fn path(&mut self, p: &Path) -> Ty {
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
                    // `module.m["a"]["n"]`: after the instance only a name with a dot may follow, as long as both keys are written out.
                    if let (Some(StepKind::Index(a)), Some(Step { kind: StepKind::Index(b), span: at })) = (p.steps.get(1).map(|s| &s.kind), p.steps.get(2)) {
                        if let (Kind::Text(_) | Kind::Number(_), Kind::Text(t)) = (&a.kind, &b.kind) {
                            if is_name(t) {
                                self.say(Level::Breaks, *at, "dot_needed", &[&format!("module.{n}[...]"), t]);
                                return Ty::Any;
                            }
                        }
                    }
                    let t = self.module_value(*block, target, &p.steps[1..]);
                    if matches!(t, Ty::Any) {
                        let (why, item) = not_here(n, target);
                        let names = names_in(&p.steps[1..]);
                        if names > 0 {
                            self.skip(why, &[], &item, Some(at), names);
                        }
                        return Ty::Any;
                    }
                    // The names of outputs of a repeated module are looked up only while calculating, even behind `[0]`.
                    let b = &self.m.blocks[*block].body;
                    let star = matches!(p.steps.get(1).map(|s| &s.kind), Some(StepKind::Star | StepKind::DotStar));
                    if star && b.attr("for_each").is_some() {
                        self.star_of_each(&format!("module.{n}"), at, &p.steps[1..]);
                        return Ty::Any;
                    }
                    let copies = (b.attr("count").is_some() || b.attr("for_each").is_some()).then(|| !star || surely_some(b));
                    self.with_copies(copies, |s| s.follow(t, &p.steps[1..], &format!("module.{n}"), None, false))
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
            (root @ ("each" | "count"), Some((n, at))) => {
                let known: &[&str] = if root == "each" { &["key", "value"] } else { &["index"] };
                self.say_near(Level::Look, at, "unknown_setting", &[n, root], known.iter().copied());
                Ty::Any
            }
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
            copies: None,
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
                self.with_copies((!fixed).then_some(true), |s| s.follow(one, &rest[1..], &shown, from, fixed))
            }
            Some(StepKind::Star | StepKind::DotStar) if each => {
                self.star_of_each(&shown, at, rest);
                Ty::Any
            }
            Some(StepKind::Star | StepKind::DotStar) if count => {
                let some = surely_some(b);
                self.with_copies(Some(some), |s| s.follow(Ty::List(one.into()), rest, &shown, from, false))
            }
            Some(_) => self.follow(one, rest, &shown, from, !matches!(rest[0].kind, StepKind::Star | StepKind::DotStar)),
        }
    }

    /// `x[*].id` over something with `for_each`: the star takes the whole group as its only member, so the name is looked for among the keys.
    /// `tofu validate` does not notice it, `plan` does. Only "look": a key could have this very name.
    fn star_of_each(&mut self, shown: &str, at: Span, rest: &[Step]) {
        if let (Some(Step { kind: StepKind::Name(n), .. }), 0) = (rest.get(1), self.around.trying) {
            self.say(Level::Look, at, "each_star", &[shown, n]);
        }
    }
    fn with_copies<T>(&mut self, copies: Option<bool>, f: impl FnOnce(&mut Self) -> T) -> T {
        let old = core::mem::replace(&mut self.copies, copies);
        let r = f(self);
        self.copies = old;
        r
    }
    /// The member of a loop: when the loop has no members, nobody ever notices a wrong name.
    pub(super) fn follow_asleep(&mut self, t: Ty, steps: &[Step], shown: &str) -> Ty {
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
    pub(super) fn follow(&mut self, start: Ty, steps: &[Step], shown: &str, from: Option<(Thing, &str)>, firm: bool) -> Ty {
        let copies = self.copies;
        let t = self.follow_from(start, steps, shown, "", from.map(|f| (f.0, f.1.into())), (firm, from.is_some()));
        self.copies = copies;
        t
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
            // `local.nets[*].name`, where the local value holds all copies of a resource.
            if let (false, Ty::List(one) | Ty::Map(one)) = (direct, &ty) {
                if matches!(&**one, Ty::Own(o) if o.path.is_empty()) {
                    self.copies = Some(!matches!(s.kind, StepKind::Star | StepKind::DotStar));
                }
            }
            if let (Ty::Shape(_), StepKind::Index(e), true, true) = (&ty, &s.kind, firm, direct) {
                if let (Kind::Text(t), true) = (&e.kind, self.is_block(from_ref, &path)) {
                    if is_name(t) {
                        self.broken_step(s.span, "dot_needed", &[&shown, t], &at, from_ref);
                        return Ty::Any;
                    }
                }
            }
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
                                if self.copies.is_some() {
                                    self.sleeps(direct);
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
    /// Is this place of a type a block, or the resource itself, and no attribute?
    fn is_block(&self, from: Option<(Thing, &str)>, path: &str) -> bool {
        let (Some((thing, name)), Against::Version(v, _)) = (from, self.against) else { return false };
        match self.lists.known(thing, name, *v) {
            Known::Shape(s) => path.is_empty() || matches!(find_path(self.lists, s, path), Some(Found::Block(_))),
            _ => false,
        }
    }
    /// A wrong step after the value of a loop, or after a local value in a `dynamic` block: OpenTofu reads it only when the loop
    /// has members. With `count = 0` it stays asleep for ever, so it is no break. The same behind one of several copies, unless it
    /// surely is calculated.
    fn sleeps(&mut self, direct: bool) {
        let a = &self.around;
        let perhaps = self.copies.is_some_and(|some| !some || a.maybe || a.chosen > 0 || a.loops > 0 || a.asleep > 0);
        if self.quiet > 0 || !perhaps && (direct || a.asleep == 0) {
            return;
        }
        if let Some(f) = self.out.findings.last_mut().filter(|f| f.level == Level::Breaks) {
            f.level = Level::Look;
            if perhaps && !f.more.iter().any(|m| m.code == "when_used") {
                f.more.push(Say::new("when_used", &[]));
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
/// Can this stand after a dot?
fn is_name(t: &str) -> bool {
    t.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
}
