//! Writes the new names into the code, but only where the meaning surely stays the same:
//! the replacement is marked as safe, the new name exists in the new version, it does not stand there already, and a second
//! check of the changed text finds nothing new. Everything else is left for a person.
use crate::{
    check::*,
    facts::{Do, Facts, How},
    lists::Known,
    project::{role, Choice, File, Project, Role},
    syntax::*,
    upgrade::*,
    version::Version,
};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Edit {
    file: u32,
    start: usize,
    end: usize,
    new: String,
}
pub struct Changed {
    pub path: String,
    pub old: Vec<u8>,
    pub new: Vec<u8>,
}
#[derive(Default)]
pub struct Patch {
    pub files: Vec<Changed>,
    /// Places that were changed.
    pub done: Vec<Finding>,
    /// Places that break or are old and have to be changed by a person.
    pub left: Vec<Finding>,
    /// Safe changes that work only together with the update. They are in `done` when somebody asked for them, else here.
    pub later: Vec<Finding>,
    /// How many of `done` already work with the version of today.
    pub now: usize,
    /// The version of today, when all folders have the same one.
    pub from: Option<Version>,
}

/// The new path for a name, when it only gets another name.
pub fn new_name(facts: &Facts, a: &About) -> Option<String> {
    let r = facts.replacement(a.thing, &a.name, &a.path, if a.read { How::Read } else { How::Set })?;
    match &r.todo {
        Do::Rename(to) | Do::Value(to, _) => Some(sibling(&a.path, to)),
        _ => None,
    }
}
fn sibling(path: &str, to: &str) -> String {
    path.rsplit_once('.').map_or(to.to_string(), |x| format!("{}.{to}", x.0))
}
/// Would the patch change this place? `None` when not.
pub fn can_change(room: &Room, f: &Finding, to: Version) -> bool {
    edits(room, f, to).is_some()
}

/// The versions of today, or `None` when one of them is not known. Then nobody can say what works today.
fn today(roots: &[Root]) -> Option<BTreeSet<Version>> {
    roots.iter().map(|r| if let Choice::Known(v, _) = r.from { Some(v) } else { None }).collect()
}
/// Does the new name already exist today? Only the lists are asked; `patch` checks the changed code once more.
pub fn works_today(room: &Room, f: &Finding, roots: &[Root]) -> bool {
    let (Some(a), Some(today)) = (&f.about, today(roots)) else { return false };
    let Some(r) = room.facts.replacement(a.thing, &a.name, &a.path, if a.read { How::Read } else { How::Set }) else { return false };
    today.iter().all(|v| {
        let exists = |new: &str| match room.lists.number(*v).map(|v| room.lists.known(a.thing, &a.name, v)) {
            Some(Known::Shape(s)) => match find_path(room.lists, s, &sibling(&a.path, new)) {
                Some(Found::Arg(x)) => a.read || x.can_be_set(),
                Some(Found::Block(_)) => true,
                None => false,
            },
            _ => false,
        };
        match &r.todo {
            Do::Rename(new) | Do::Value(new, _) => r.to_since.is_none_or(|t| t <= *v) && exists(new),
            // A line that will have no effect can still have one today.
            Do::Remove => r.no_effect.or(r.old_since).is_some_and(|t| t <= *v),
            _ => false,
        }
    })
}

impl Room<'_> {
    /// Question 5: the changed files for the step to `to`. Without `with_update` only the changes that already work today: after
    /// them the project must not have more faults with the version of today than before.
    pub fn patch(&self, given: Option<Version>, to: Version, with_update: bool) -> Patch {
        let a = self.upgrade(given, to);
        let work: Vec<(Finding, Option<Vec<Edit>>)> =
            a.findings.iter().filter(|f| matches!(f.level, Level::Breaks | Level::Old)).map(|f| (f.clone(), edits(self, f, to))).collect();
        let mut wanted: Vec<usize> = (0..work.len()).filter(|i| work[*i].1.is_some()).collect();
        let was = keys(&a, true);
        // Second check: first with all changes, and when that finds something new, one after the other.
        if !wanted.is_empty() && !self.still_right(&work, &wanted, given, to, &was) {
            let mut good: Vec<usize> = vec![];
            for i in core::mem::take(&mut wanted) {
                good.push(i);
                if !self.still_right(&work, &good, given, to, &was) {
                    good.pop();
                }
            }
            wanted = good;
        }
        let mut now: Vec<usize> = wanted.iter().copied().filter(|i| works_today(self, &work[*i].0, &a.roots)).collect();
        if !now.is_empty() {
            let was = self.faults_today(&a.roots);
            if !self.right_today(&a.roots, &work, &now, &was) {
                let mut good = vec![];
                for i in core::mem::take(&mut now) {
                    good.push(i);
                    if !self.right_today(&a.roots, &work, &good, &was) {
                        good.pop();
                    }
                }
                now = good;
            }
        }
        let today = today(&a.roots).unwrap_or_default();
        let mut p = Patch { from: today.first().copied().filter(|_| today.len() == 1), now: now.len(), ..Patch::default() };
        let safe = wanted.clone();
        if !with_update {
            wanted = now;
        }
        for (i, new) in self.apply(&work, &wanted) {
            let f = &self.project.files[i as usize];
            p.files.push(Changed { path: f.path.clone(), old: f.text.clone(), new });
        }
        for (i, (f, _)) in work.into_iter().enumerate() {
            let to = if wanted.contains(&i) {
                &mut p.done
            } else if safe.contains(&i) {
                &mut p.later
            } else {
                &mut p.left
            };
            to.push(f);
        }
        p
    }
    fn apply(&self, work: &[(Finding, Option<Vec<Edit>>)], which: &[usize]) -> BTreeMap<u32, Vec<u8>> {
        let mut all: Vec<Edit> = which.iter().filter_map(|i| work[*i].1.clone()).flatten().collect();
        all.sort();
        all.dedup();
        let mut out = BTreeMap::new();
        for file in all.iter().map(|e| e.file).collect::<BTreeSet<_>>() {
            let old = &self.project.files[file as usize].text;
            let (mut new, mut at) = (Vec::with_capacity(old.len()), 0);
            for e in all.iter().filter(|e| e.file == file) {
                if e.start >= at {
                    new.extend_from_slice(&old[at..e.start]);
                    new.extend_from_slice(e.new.as_bytes());
                    at = e.end;
                }
            }
            new.extend_from_slice(&old[at..]);
            out.insert(file, new);
        }
        out
    }
    /// What is wrong with the version of today, by kind and without the lines.
    fn faults_today(&self, roots: &[Root]) -> BTreeMap<(String, String), usize> {
        keys(&self.today(roots), false)
    }
    fn right_today(&self, roots: &[Root], work: &[(Finding, Option<Vec<Edit>>)], which: &[usize], was: &BTreeMap<(String, String), usize>) -> bool {
        let project = self.changed(work, which);
        let room = Room { project: &project, ..*self };
        let now = room.faults_today(roots);
        now.iter().all(|(k, n)| was.get(k).is_some_and(|w| n <= w))
    }
    fn changed(&self, work: &[(Finding, Option<Vec<Edit>>)], which: &[usize]) -> Project {
        let new = self.apply(work, which);
        let files = self.project.files.iter().enumerate().map(|(i, f)| File::new(&f.path, new.get(&(i as u32)).unwrap_or(&f.text).clone())).collect();
        self.project.again(files)
    }
    fn still_right(
        &self,
        work: &[(Finding, Option<Vec<Edit>>)],
        which: &[usize],
        given: Option<Version>,
        to: Version,
        was: &BTreeMap<(String, String), usize>,
    ) -> bool {
        let project = self.changed(work, which);
        let room = Room { project: &project, ..*self };
        let now = keys(&room.upgrade(given, to), true);
        // Fewer findings than before, and none of a new sort.
        now.iter().all(|(k, n)| was.get(k).is_some_and(|w| n <= w)) && now.values().sum::<usize>() < was.values().sum()
    }
}
/// What is wrong (and with `old`: what is old) in each file, without the lines, because they can move.
fn keys(a: &Answer, old: bool) -> BTreeMap<(String, String), usize> {
    let mut l = BTreeMap::new();
    for f in a.findings.iter().chain(&a.before).filter(|f| f.level == Level::Breaks || old && f.level == Level::Old || f.what.code == "ignored_key") {
        *l.entry((f.span.file.to_string(), format!("{} {:?}", f.what.code, f.what.args))).or_insert(0) += 1;
    }
    l
}

fn edits(room: &Room, f: &Finding, to: Version) -> Option<Vec<Edit>> {
    let a = f.about.as_ref()?;
    let r = room.facts.replacement(a.thing, &a.name, &a.path, if a.read { How::Read } else { How::Set })?;
    if !r.safe || r.to_since.is_some_and(|v| v > to) {
        return None;
    }
    // Only the name itself is replaced, so the finding must point at it.
    let old = a.path.rsplit('.').next().filter(|n| !n.is_empty())?;
    let file = &room.project.files[f.span.file as usize];
    let text = &file.text;
    let (start, end) = (f.span.start as usize, f.span.end as usize);
    if text.get(start..end)? != old.as_bytes() || !matches!(role(&file.path), Some(Role::Code { json: false, .. })) {
        return None;
    }
    // Quotes before the name: the label of a `dynamic` block, whose name is also used inside of it.
    if start > 0 && text[start - 1] == b'"' {
        return None;
    }
    if !matches!(f.what.code, "no_argument" | "no_block" | "no_attribute" | "old_argument" | "old_block" | "old_attribute") {
        return None;
    }
    let exists = |new: &str| match room.lists.number(to).map(|v| room.lists.known(a.thing, &a.name, v)) {
        Some(Known::Shape(s)) => has_path(room.lists, s, &sibling(&a.path, new)),
        _ => false,
    };
    // A folder outside of what the person named: others may use it too.
    if room.project.modules.iter().any(|m| m.added && m.files.contains(&(f.span.file as usize))) {
        return None;
    }
    let edit = |start: usize, end: usize, new: &str| Edit { file: f.span.file, start, end, new: new.to_string() };
    if a.read {
        return match &r.todo {
            Do::Rename(new) if exists(new) => Some(vec![edit(start, end, new)]),
            _ => None,
        };
    }
    let body = room.project.modules.iter().find(|m| m.files.contains(&(f.span.file as usize)))?.blocks.iter().find_map(|b| body_with(&b.body, f.span))?;
    // Both names side by side: a person has to decide which value counts.
    let taken =
        |new: &str| body.attr(new).is_some() || body.block(new).is_some() || body.blocks.iter().any(|b| &*b.kind.text == "dynamic" && b.label(0) == new);
    match &r.todo {
        Do::Rename(new) if exists(new) && !taken(new) => Some(vec![name_edit(text, f.span, new)]),
        Do::Value(new, values) if exists(new) && !taken(new) => {
            let v = body.attrs.iter().find(|x| x.name.span == f.span)?.value.span;
            let have = core::str::from_utf8(text.get(v.start as usize..v.end as usize)?).ok()?;
            let (_, to) = values.iter().find(|x| x.0 == have || format!("\"{}\"", x.0) == have)?;
            Some(vec![name_edit(text, f.span, new), edit(v.start as usize, v.end as usize, to)])
        }
        Do::Remove => {
            let v = body.attrs.iter().find(|x| x.name.span == f.span)?.value.span;
            let from = text[..start].iter().rposition(|c| *c == b'\n').map_or(0, |i| i + 1);
            let stop = text[v.end as usize..].iter().position(|c| *c == b'\n').map_or(text.len(), |i| v.end as usize + i + 1);
            // The lines go only when nothing else stands in them.
            let alone = text[from..start].iter().chain(&text[v.end as usize..stop]).all(|c| c.is_ascii_whitespace());
            alone.then(|| vec![edit(from, stop, "")])
        }
        _ => None,
    }
}
/// The new name, with the equals sign left in its column where there is room.
fn name_edit(text: &[u8], name: Span, new: &str) -> Edit {
    let (start, end) = (name.start as usize, name.end as usize);
    let spaces = text[end..].iter().take_while(|c| **c == b' ').count();
    let mut new = new.to_string();
    let mut stop = end;
    if spaces > 0 && text.get(end + spaces) == Some(&b'=') {
        stop = end + spaces;
        let width = (end - start + spaces).max(new.len() + 1);
        new.push_str(&" ".repeat(width - new.len()));
    }
    Edit { file: name.file, start, end: stop, new }
}
fn body_with(b: &Body, name: Span) -> Option<&Body> {
    if b.attrs.iter().any(|a| a.name.span == name) || b.blocks.iter().any(|x| x.kind.span == name) {
        return Some(b);
    }
    b.blocks.iter().find_map(|x| body_with(&x.body, name))
}

/// The changes in the form that `git apply` and `patch` read.
pub fn diff(files: &[Changed]) -> String {
    let mut out = String::new();
    for f in files {
        let (a, b) = (lines(&f.old), lines(&f.new));
        // Lines are only changed or taken out, so walking both side by side is enough.
        let mut ops: Vec<(char, &[u8])> = vec![];
        let (mut i, mut k) = (0, 0);
        while i < a.len() || k < b.len() {
            if i < a.len() && k < b.len() && a[i] == b[k] {
                ops.push((' ', a[i]));
                (i, k) = (i + 1, k + 1);
                continue;
            }
            // How many old lines until both meet again?
            let (di, dk) = (0..=a.len() - i + b.len() - k)
                .flat_map(|sum| (0..=sum).map(move |d| (sum - d, d)))
                .find(|(d, e)| match (a.get(i + d), b.get(k + e)) {
                    // An empty line is found everywhere, so it counts only when both sides went the same way.
                    (Some(x), Some(y)) => x == y && (d == e || !x.trim_ascii().is_empty()),
                    (None, None) => i + d == a.len() && k + e == b.len(),
                    _ => false,
                })
                .unwrap_or((a.len() - i, b.len() - k));
            a[i..i + di].iter().for_each(|l| ops.push(('-', l)));
            b[k..k + dk].iter().for_each(|l| ops.push(('+', l)));
            (i, k) = (i + di, k + dk);
        }
        // As Git does it: a tab after a path with a space, so that `patch` sees where the path ends.
        let end = if f.path.contains(' ') { "\t" } else { "" };
        out.push_str(&format!("--- a/{0}{end}\n+++ b/{0}{end}\n", f.path));
        let changed: Vec<usize> = (0..ops.len()).filter(|i| ops[*i].0 != ' ').collect();
        let mut at = 0;
        while at < changed.len() {
            let first = changed[at].saturating_sub(3);
            let mut last = at;
            while changed.get(last + 1).is_some_and(|n| n - changed[last] <= 7) {
                last += 1;
            }
            let end = (changed[last] + 4).min(ops.len());
            at = last + 1;
            let count = |upto: usize, sign: char| ops[..upto].iter().filter(|o| o.0 == ' ' || o.0 == sign).count();
            let (a0, b0) = (count(first, '-'), count(first, '+'));
            let (an, bn) = (count(end, '-') - a0, count(end, '+') - b0);
            out.push_str(&format!("@@ -{},{an} +{},{bn} @@\n", a0 + (an > 0) as usize, b0 + (bn > 0) as usize));
            for (sign, l) in &ops[first..end] {
                out.push(*sign);
                out.push_str(&String::from_utf8_lossy(l));
                if !l.ends_with(b"\n") {
                    out.push_str("\n\\ No newline at end of file\n");
                }
            }
        }
    }
    out
}
fn lines(t: &[u8]) -> Vec<&[u8]> {
    t.split_inclusive(|c| *c == b'\n').collect()
}
