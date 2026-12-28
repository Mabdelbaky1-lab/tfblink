//! Writes the edits into the text of a file: puts moved arguments into their block, and keeps the columns as `tofu fmt` wants them.
//! The rules for the columns follow hclwrite (MPL-2.0, `format.go`): neighbouring lines with an equals sign share one column for it,
//! neighbouring lines with a comment behind the code share one for that. Nothing is moved where the text was not in this form before.
use super::Edit;
use crate::syntax::*;
use alloc::{
    collections::BTreeMap,
    string::{String, ToString},
    vec,
    vec::Vec,
};

/// A line that goes into a block beside it. `start` and `end` of its edit are the whole line.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Move {
    /// Where the first argument around it stands: lines with the same number belong to the same block.
    pub home: usize,
    pub block: String,
    pub name: String,
    pub value: (usize, usize),
    /// What stands behind the value: a comment, or nothing.
    pub note: String,
    /// Where the comments directly above begin.
    pub above: usize,
    /// The block stands there already: its two brackets.
    pub there: Option<(usize, usize)>,
}
/// One change of the text. `block`: a new block, whose lines have no columns yet.
struct Plain {
    start: usize,
    end: usize,
    new: String,
    block: bool,
}

pub(super) fn line_start(text: &[u8], at: usize) -> usize {
    text[..at].iter().rposition(|c| *c == b'\n').map_or(0, |i| i + 1)
}
/// Behind the line break.
pub(super) fn line_end(text: &[u8], at: usize) -> usize {
    text[at..].iter().position(|c| *c == b'\n').map_or(text.len(), |i| at + i + 1)
}
fn string(t: &[u8]) -> String {
    String::from_utf8_lossy(t).into_owned()
}
fn indent(text: &[u8], line: usize) -> String {
    string(&text[line..]).chars().take_while(|c| matches!(c, ' ' | '\t')).collect()
}

pub(super) fn apply(text: &[u8], edits: &[Edit]) -> Vec<u8> {
    let (mut new, mut at) = (Vec::with_capacity(text.len() + 64), 0);
    let mut marks = vec![];
    for p in plain(text, edits) {
        if p.start >= at {
            new.extend_from_slice(&text[at..p.start]);
            let from = new.len();
            new.extend_from_slice(p.new.as_bytes());
            marks.push(Mark { old: (p.start, p.end), new: (from, new.len()), block: p.block });
            at = p.end;
        }
    }
    new.extend_from_slice(&text[at..]);
    tidy(text, new, &marks)
}

/// Turns the moved lines into blocks. All lines for the same block become one, at the place of the first of them.
fn plain(text: &[u8], edits: &[Edit]) -> Vec<Plain> {
    let mut groups: BTreeMap<(usize, &str), Vec<(&Edit, &Move)>> = BTreeMap::new();
    let mut rest: Vec<&Edit> = vec![];
    for e in edits {
        match &e.into {
            Some(m) => groups.entry((m.home, &m.block)).or_default().push((e, m)),
            None => rest.push(e),
        }
    }
    let mut out = vec![];
    let mut gone = vec![];
    for ((_, block), l) in groups {
        let first = l[0].0;
        let end = if text[first.start..first.end].ends_with(b"\r\n") { "\r\n" } else { "\n" };
        let line = |m: &Move, place: usize, inner: &str, rest: &mut Vec<&Edit>| {
            let mut o = String::new();
            for c in string(&text[m.above..place]).lines() {
                o.push_str(&[inner, c.trim(), end].concat());
            }
            // The value may hold a name that changes too.
            let (mut value, mut at) = (String::new(), m.value.0);
            rest.retain(|e| {
                let here = m.value.0 <= e.start && e.end <= m.value.1;
                if here {
                    value.push_str(&string(&text[at..e.start]));
                    value.push_str(&e.new);
                    at = e.end;
                }
                !here
            });
            value.push_str(&string(&text[at..m.value.1]));
            let space = if m.note.is_empty() { "" } else { " " };
            o + &[inner, &m.name, " = ", &value, space, &m.note, end].concat()
        };
        match l[0].1.there {
            None => {
                let out_of = indent(text, first.start);
                let inner = out_of.clone() + "  ";
                let mut new = [&out_of, block, " {", end].concat();
                for (i, (e, m)) in l.iter().enumerate() {
                    // A comment above the first line stays there: it stands above the block then.
                    new.push_str(&line(m, if i == 0 { m.above } else { e.start }, &inner, &mut rest));
                    if i > 0 {
                        gone.push((m.above, e.end));
                    }
                }
                new.push_str(&[&out_of, "}", end].concat());
                out.push(Plain { start: first.start, end: first.end, new, block: true });
            }
            Some((open, close)) => {
                let out_of = indent(text, line_start(text, open));
                let inside = &text[open + 1..close];
                let inner = match inside.iter().position(|c| !c.is_ascii_whitespace()) {
                    Some(i) if inside[..i].contains(&b'\n') => indent(text, line_start(text, open + 1 + i)),
                    _ => out_of.clone() + "  ",
                };
                let lines: String = l.iter().map(|(e, m)| line(m, e.start, &inner, &mut rest)).collect();
                gone.extend(l.iter().map(|(e, m)| (m.above, e.end)));
                if inside.contains(&b'\n') {
                    let at = line_start(text, close);
                    out.push(Plain { start: at, end: at, new: lines, block: false });
                } else {
                    // `cpu_options { x = 1 }` in one line has to be opened first.
                    let old = string(inside);
                    let old = if old.trim().is_empty() { String::new() } else { [&inner, old.trim(), end].concat() };
                    out.push(Plain { start: open + 1, end: close, new: [end, &old, &lines, &out_of].concat(), block: true });
                }
            }
        }
    }
    out.extend(holes(text, gone));
    out.extend(rest.iter().map(|e| Plain { start: e.start, end: e.end, new: e.new.clone(), block: false }));
    out.sort_by_key(|p| (p.start, p.end));
    out
}
/// Lines that go. Two empty lines do not stay one above the other, nor one at the edge of a block.
fn holes(text: &[u8], mut l: Vec<(usize, usize)>) -> Vec<Plain> {
    l.sort_unstable();
    let mut out: Vec<Plain> = vec![];
    for (start, end) in l {
        match out.last_mut() {
            Some(p) if p.end == start => p.end = end,
            _ => out.push(Plain { start, end, new: String::new(), block: false }),
        }
    }
    let empty = |a: usize, b: usize| a < b && text[a..b].iter().all(|c| c.is_ascii_whitespace());
    let mut i = 0;
    while i < out.len() {
        let (mut start, mut end) = (out[i].start, out[i].end);
        let (above, below) = (line_start(text, start.saturating_sub(1)), line_end(text, end));
        if above < start && empty(above, start) {
            if empty(end, below) {
                end = below;
            } else if text[end..below].trim_ascii().starts_with(b"}") {
                start = above;
            }
        } else if text[above..start].trim_ascii().ends_with(b"{") && empty(end, below) {
            end = below;
        }
        if out.get(i + 1).is_some_and(|n| n.start <= end) {
            // Only empty lines stood between the two: now they are one, with other neighbours.
            out[i].end = out.remove(i + 1).end;
            continue;
        }
        (out[i].start, out[i].end) = (start, end);
        i += 1;
    }
    out
}

/// A changed part: where it stood, and where it stands now.
struct Mark {
    old: (usize, usize),
    new: (usize, usize),
    block: bool,
}
/// A line that begins with a name and an equals sign, and whose value ends in the same line.
#[derive(Clone, Copy)]
struct Row {
    line: usize,
    /// The same line, but for a `<<` text, which counts as one line for `fmt`.
    last: usize,
    start: usize,
    name_end: usize,
    equals: usize,
    code_end: usize,
    note: Option<usize>,
}
struct Rows<'a> {
    text: &'a [u8],
    starts: Vec<usize>,
    rows: Vec<Row>,
}
impl<'a> Rows<'a> {
    fn read(text: &'a [u8]) -> Rows<'a> {
        let mut starts = vec![0];
        starts.extend(text.iter().enumerate().filter(|c| *c.1 == b'\n').map(|c| c.0 + 1));
        let mut r = Rows { text, starts, rows: vec![] };
        let (body, _) = read_native(text, 0);
        r.body(&body);
        r.rows.sort_by_key(|x| x.line);
        r.rows.dedup_by_key(|x| x.line);
        r
    }
    fn line(&self, at: usize) -> usize {
        self.starts.partition_point(|s| *s <= at) - 1
    }
    fn body(&mut self, b: &Body) {
        for a in &b.attrs {
            self.add(a.name.span, a.value.span);
            self.value(&a.value);
        }
        b.blocks.iter().for_each(|b| self.body(&b.body));
    }
    fn value(&mut self, e: &Expr) {
        match &e.kind {
            Kind::Object(l) => {
                for (k, v) in l {
                    if let Key::Name(n) = k {
                        self.add(n.span, v.span);
                    }
                    self.value(v);
                }
            }
            Kind::List(l) => l.iter().for_each(|v| self.value(v)),
            Kind::Call(c) => c.args.iter().for_each(|v| self.value(v)),
            Kind::If(l) => l.iter().for_each(|v| self.value(v)),
            _ => {}
        }
    }
    fn add(&mut self, name: Span, value: Span) {
        let t = self.text;
        let (mut name_start, mut name_end) = (name.start as usize, name.end as usize);
        let (value_start, mut code_end) = (value.start as usize, value.end as usize);
        if name_start > 0 && t[name_start - 1] == b'"' && t.get(name_end) == Some(&b'"') {
            (name_start, name_end) = (name_start - 1, name_end + 1);
        }
        let line = self.line(name_start);
        let start = self.starts[line];
        let blank = |a: usize, b: usize| t[a..b].iter().all(|c| matches!(c, b' ' | b'\t'));
        let Some(equals) = t[name_end..].iter().position(|c| !matches!(c, b' ' | b'\t')).map(|i| name_end + i) else { return };
        if t[equals] != b'=' || !blank(start, name_start) || !blank(equals + 1, value_start) {
            return;
        }
        let end = line_end(t, value_start);
        if t[value_start..].starts_with(b"<<") {
            return self.rows.push(Row { line, last: self.line(value.end as usize - 1), start, name_end, equals, code_end: end, note: None });
        }
        if code_end > end || t[value_start..code_end].contains(&b'\n') {
            return;
        }
        let after = |i: usize| t[i..end].iter().position(|c| !c.is_ascii_whitespace()).map(|k| i + k);
        if let Some(i) = after(code_end).filter(|i| t[*i] == b',') {
            code_end = i + 1;
        }
        let note = after(code_end);
        if note.is_none_or(|i| t[i] == b'#' || t[i..].starts_with(b"//")) {
            self.rows.push(Row { line, last: line, start, name_end, equals, code_end, note });
        }
    }
    /// How many signs stand between two places of a line.
    fn columns(&self, a: usize, b: usize) -> usize {
        String::from_utf8_lossy(&self.text[a..b]).chars().count()
    }
    /// Neighbouring lines.
    fn chains(&self, fits: impl Fn(&Row) -> bool) -> Vec<Vec<Row>> {
        let mut out: Vec<Vec<Row>> = vec![];
        for r in self.rows.iter().filter(|r| fits(r)) {
            match out.last_mut() {
                Some(c) if c[c.len() - 1].last + 1 == r.line => c.push(*r),
                _ => out.push(vec![*r]),
            }
        }
        out
    }
    /// Spaces from `a` to `b`, and no other sign.
    fn gap(&self, a: usize, b: usize) -> Option<usize> {
        self.text[a..b].iter().all(|c| *c == b' ').then_some(b - a)
    }
    fn lead(&self, r: &Row) -> usize {
        self.columns(r.start, r.name_end)
    }
    /// Where the equals signs of a chain have to stand.
    fn width(&self, chain: &[Row]) -> usize {
        chain.iter().map(|r| self.lead(r)).max().unwrap_or(0) + 1
    }
    fn signs_right(&self, chain: &[Row]) -> bool {
        let w = self.width(chain);
        chain.iter().all(|r| self.gap(r.name_end, r.equals) == Some(w - self.lead(r)))
    }
    /// The comments of a chain stand right. `false` too where a neighbour that is no such line has a comment: nobody can say it then.
    fn notes_right(&self, chain: &[Row]) -> bool {
        let far = |r: &Row| self.columns(r.start, r.code_end);
        let w = chain.iter().map(far).max().unwrap_or(0) + 1;
        self.alone(chain) && chain.iter().all(|r| self.gap(r.code_end, r.note.unwrap_or(r.code_end)) == Some(w - far(r)))
    }
    fn alone(&self, chain: &[Row]) -> bool {
        let silent = |line: usize| {
            let Some(s) = self.starts.get(line) else { return true };
            let t = self.text[*s..line_end(self.text, *s)].trim_ascii();
            t.starts_with(b"#") || t.starts_with(b"//") || !t.contains(&b'#') && !t.windows(2).any(|w| w == b"//" || w == b"/*")
        };
        (chain[0].line == 0 || silent(chain[0].line - 1)) && silent(chain[chain.len() - 1].last + 1)
    }
}

/// Puts the equals signs and the comments around each change back into their columns, where they stood right before.
fn tidy(old: &[u8], new: Vec<u8>, marks: &[Mark]) -> Vec<u8> {
    let (was, now) = (Rows::read(old), Rows::read(&new));
    let near = |rows: &Rows, chain: &[Row], (a, b): (usize, usize)| {
        let (first, last) = (rows.line(a).saturating_sub(1), rows.line(b));
        chain[0].line <= last && first <= chain[chain.len() - 1].last
    };
    // For each chain of the new text: is it to be set?
    let chosen = |old_chains: &[Vec<Row>], right: &dyn Fn(&[Row]) -> bool, chain: &[Row]| {
        let mut any = false;
        for m in marks {
            if m.block && m.new.0 <= chain[0].start && chain[chain.len() - 1].code_end <= m.new.1 {
                return true;
            }
            if near(&now, chain, m.new) {
                any = true;
                if old_chains.iter().any(|c| near(&was, c, m.old) && !right(c)) {
                    return false;
                }
            }
        }
        any
    };
    let mut spaces: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
    let mut moved: BTreeMap<usize, usize> = BTreeMap::new();
    let old_chains = was.chains(|_| true);
    for c in now.chains(|_| true) {
        if chosen(&old_chains, &|c| was.signs_right(c), &c) {
            let w = now.width(&c);
            for r in &c {
                spaces.insert(r.name_end, (r.equals, w - now.lead(r)));
                moved.insert(r.line, w);
            }
        }
    }
    let old_notes = was.chains(|r| r.note.is_some());
    for c in now.chains(|r| r.note.is_some()) {
        if now.alone(&c) && chosen(&old_notes, &|c| was.notes_right(c), &c) {
            let far = |r: &Row| moved.get(&r.line).copied().unwrap_or_else(|| now.columns(r.start, r.equals)) + now.columns(r.equals, r.code_end);
            let w = c.iter().map(far).max().unwrap_or(0) + 1;
            for r in &c {
                spaces.insert(r.code_end, (r.note.unwrap_or(r.code_end), w - far(r)));
            }
        }
    }
    let (mut out, mut at) = (Vec::with_capacity(new.len() + 16), 0);
    for (start, (end, n)) in spaces {
        out.extend_from_slice(&new[at..start]);
        out.resize(out.len() + n, b' ');
        at = end;
    }
    out.extend_from_slice(&new[at..]);
    out
}
/// For the proofs: how many chains a text has, and how many of them stand as `fmt` would set them.
pub fn columns_of(text: &[u8]) -> (usize, usize) {
    let r = Rows::read(text);
    let (signs, notes) = (r.chains(|_| true), r.chains(|r| r.note.is_some()));
    let notes: Vec<_> = notes.iter().filter(|c| r.alone(c)).collect();
    (signs.len() + notes.len(), signs.iter().filter(|c| r.signs_right(c)).count() + notes.iter().filter(|c| r.notes_right(c)).count())
}
/// Can this line go into a block: nothing but the name, the value and a comment? Gives the comment, and where the comments above begin.
pub(super) fn whole_line(text: &[u8], name: Span, value: Span) -> Option<(String, usize)> {
    let start = line_start(text, name.start as usize);
    let end = line_end(text, name.end as usize);
    if value.end as usize > end || !text[start..name.start as usize].iter().all(|c| matches!(c, b' ' | b'\t')) {
        return None;
    }
    let note = core::str::from_utf8(&text[value.end as usize..end]).ok()?.trim();
    if !note.is_empty() && !note.starts_with('#') && !note.starts_with("//") {
        return None;
    }
    let mut above = start;
    while above > 0 {
        let s = line_start(text, above - 1);
        let t = text[s..above].trim_ascii();
        if t.ends_with(b"*/") {
            return None;
        }
        if !t.starts_with(b"#") && !t.starts_with(b"//") {
            break;
        }
        above = s;
    }
    Some((note.to_string(), above))
}
