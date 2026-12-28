//! Makes the file with the lists of all versions, and says how it is built.
//!
//! All numbers are written with 7 bits in a byte, the smallest part first; the highest bit says that more follows.
//!
//! ```text
//! "TFBL" 3
//! provider, where the lists come from, date          three texts: length and bytes
//! names       count; each: letters shared with the name before it, number of new letters, new letters
//! versions    count; each: three numbers, 1 when the list of this version is complete
//! types       count; each: 0 any, 1 text, 2 number, 3 yes/no, 4 list, 5 set, 6 map (+ type),
//!             7 object (count; name, type), 8 tuple (count; types), 9 content of a block (+ shape)
//! shapes      count, then the length of each one in bytes, then the shapes:
//!               bits: 1 deprecated, 2 "like an earlier one, except"
//!               (number of the earlier one; count and names of arguments that are gone; the same for blocks)
//!               arguments: count; each: name, bits (1 required 2 optional 4 computed 8 deprecated), type
//!               blocks: count; each: name, bits (nesting + 8 when there are limits), [at least, at most], shape
//! things      five times (resource, data, ephemeral, provider, function): count; each: name,
//!             count of changes; each: versions since the last change, 0 gone / 1 name only / 2 not known / 3 + shape
//! advice      the provider's own words about deprecated names:
//!             count of texts; each: length and bytes; count of places; each: kind of thing, count of names, names, text
//! ```
//! Names inside one shape and one group are sorted; each is written as the distance to the one before it.
use super::*;
use crate::{
    json::{self, Json, Value},
    version::Version,
};
use alloc::{
    collections::BTreeMap,
    string::{String, ToString},
    vec,
};

/// Collects versions, from the oldest to the newest, and writes them.
#[derive(Default)]
pub struct Maker {
    names: BTreeMap<Rc<str>, u32>,
    types: Vec<RawType>,
    type_index: BTreeMap<RawType, u32>,
    shapes: Vec<RawShape>,
    shape_index: BTreeMap<RawShape, u32>,
    /// The shape that this one was made from: the same thing in the version before.
    base: Vec<Option<u32>>,
    versions: Vec<(Version, bool)>,
    things: [Runs; 5],
    seen: [BTreeMap<Rc<str>, Code>; 5],
    advice: BTreeMap<(u32, Vec<Rc<str>>), Rc<str>>,
}
/// For each name: at which version what is known changes.
type Runs = BTreeMap<Rc<str>, Vec<(u32, Code)>>;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Code {
    Gone,
    NameOnly,
    Unsure,
    Shape(u32),
}
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum RawType {
    Any,
    Text,
    Number,
    Bool,
    Of(u8, u32),
    Object(Vec<(Rc<str>, u32)>),
    Tuple(Vec<u32>),
}
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Default, Debug)]
struct RawShape {
    old: bool,
    args: BTreeMap<Rc<str>, (u8, u32)>,
    blocks: BTreeMap<Rc<str>, (u8, u32, u32, u32)>,
}

impl Maker {
    /// Starts the next version. `complete`: a type that is not added does not exist.
    pub fn version(&mut self, v: Version, complete: bool) {
        self.finish_version();
        self.versions.push((v, complete));
    }
    /// Adds one type of the current version. `j` is an object with "block" in it, as `tofu providers schema -json` writes it.
    pub fn add(&mut self, thing: Thing, name: &str, j: &Json) -> Result<(), String> {
        let block = j.get("block").ok_or_else(|| alloc::format!("{name}: no \"block\""))?;
        let n = self.name(name);
        let before = self.before(thing, &n);
        let s = self.shape(block, before);
        self.seen[thing as usize].insert(n, Code::Shape(s));
        Ok(())
    }
    fn before(&self, thing: Thing, n: &Rc<str>) -> Option<u32> {
        self.things[thing as usize].get(n)?.iter().rev().find_map(|x| if let Code::Shape(s) = x.1 { Some(s) } else { None })
    }
    /// Adds a whole version from the output of `tofu providers schema -json`. Says how many types there were.
    pub fn official(&mut self, text: &str, provider: &str) -> Result<usize, String> {
        let j = json::read(text.as_bytes()).map_err(|at| alloc::format!("not JSON, byte {at}"))?;
        let all = j.get("provider_schemas").ok_or("no \"provider_schemas\" in it")?;
        let (key, _, own) = all.members().iter().find(|m| m.0.ends_with(provider)).ok_or("this provider is not in it")?;
        let mut n = 0;
        for (thing, key) in [(Thing::Resource, "resource_schemas"), (Thing::Data, "data_source_schemas"), (Thing::Ephemeral, "ephemeral_resource_schemas")] {
            for (name, _, one) in own.get(key).map_or(&[][..], |x| x.members()) {
                self.add(thing, name, one)?;
                n += 1;
            }
        }
        for (name, ..) in own.get("functions").map_or(&[][..], |x| x.members()) {
            self.name_only(Thing::Function, name);
        }
        if let Some(p) = own.get("provider") {
            self.add(Thing::Provider, key.rsplit('/').next().unwrap_or(""), p)?;
        }
        Ok(n)
    }
    /// Adds all versions from the store of the lists (`facts/lists/lists.py`): the texts of its three files.
    /// `complete`: does a version with this many resources and data sources have all types?
    pub fn store(&mut self, bodies: &str, versions: &str, advice: &str, complete: impl Fn(usize, usize) -> bool) -> Result<(), String> {
        let mut done: Vec<Rebuilt> = vec![];
        for (i, l) in bodies.lines().enumerate() {
            let j = json::read(l.as_bytes()).map_err(|_| alloc::format!("bodies.txt, line {}: not JSON", i + 1))?;
            let b = self.stored(&j, &done).ok_or_else(|| alloc::format!("bodies.txt, line {}: cannot be used", i + 1))?;
            done.push(b);
        }
        let mut now: BTreeMap<(Thing, String), usize> = BTreeMap::new();
        for step in versions.split("\n= ") {
            let mut lines = step.lines();
            let v = lines.next().unwrap_or("").trim_start_matches("= ");
            for l in lines {
                let p: Vec<&str> = l.split(' ').collect();
                let bad = || alloc::format!("versions.txt, {v}: {l}");
                let thing = Thing::from_word(p.get(1).ok_or_else(bad)?).ok_or_else(bad)?;
                match p[..] {
                    ["+", _, name, n] => now.insert((thing, name.to_string()), n.parse().map_err(|_| bad())?),
                    ["-", _, name] => now.remove(&(thing, name.to_string())),
                    _ => return Err(bad()),
                };
            }
            let count = |t: Thing| now.keys().filter(|k| k.0 == t).count();
            self.version(
                Version::read(v).ok_or_else(|| alloc::format!("versions.txt: {v} is no version"))?,
                complete(count(Thing::Resource), count(Thing::Data)),
            );
            for ((thing, name), n) in &now {
                if *thing == Thing::Function {
                    self.name_only(*thing, name);
                    continue;
                }
                let n = done.get(*n).ok_or_else(|| alloc::format!("versions.txt, {v}: body {n} is missing"))?;
                let s = self.put_shape(n.0.clone(), n.1);
                let name = self.name(name);
                self.seen[*thing as usize].insert(name, Code::Shape(s));
            }
        }
        for l in advice.lines().filter(|l| l.starts_with("+ ")) {
            let Some((path, words)) = l[2..].split_once('\t') else { continue };
            let Ok(words) = json::read(words.as_bytes()) else { continue };
            let mut parts = path.split('.');
            if let (Some(t), Some(w)) = (parts.next().and_then(Thing::from_word), words.text()) {
                let names: Vec<Rc<str>> = parts.map(|p| self.name(p)).collect();
                // The words of the newest version stay.
                self.advice.insert((t as u32, names), w.into());
            }
        }
        Ok(())
    }
    /// One line of bodies.txt: a whole body or the difference to an earlier one.
    fn stored(&mut self, j: &Json, done: &[Rebuilt]) -> Option<Rebuilt> {
        let base = match j.get("like") {
            Some(_) => Some(done.get(j.number_at("like") as usize)?),
            None => None,
        };
        let mut s = base.map_or(RawShape::default(), |b| b.0.clone());
        s.old = j.number_at("d") == 1.0;
        for (part, gone) in [("a", "gone_a"), ("b", "gone_b")] {
            for g in j.get(gone).map_or(&[][..], |g| g.items()) {
                let g = g.text()?;
                if part == "a" { s.args.remove(g).is_some() } else { s.blocks.remove(g).is_some() }.then_some(())?;
            }
        }
        for (n, _, a) in j.get("a").map_or(&[][..], |a| a.members()) {
            let (flags, t) = (a.items().first()?.text()?, a.items().get(1)?);
            let bits = "rocd".chars().enumerate().map(|(i, c)| (flags.contains(c) as u8) << i).sum();
            let t = match t.items() {
                [w, nesting, Json { value: Value::Number(n), .. }] if w.text() == Some("body") => {
                    let inner = done.get(*n as usize)?;
                    let s = self.put_shape(inner.0.clone(), inner.1);
                    self.nested(nesting.text()?, s)
                }
                _ => self.ty(t),
            };
            let name = self.name(n);
            s.args.insert(name, (bits, t));
        }
        for (n, _, b) in j.get("b").map_or(&[][..], |b| b.members()) {
            let [nesting, Json { value: Value::Number(min), .. }, Json { value: Value::Number(max), .. }, Json { value: Value::Number(body), .. }] = b.items()
            else {
                return None;
            };
            let inner = done.get(*body as usize)?;
            let inner = self.put_shape(inner.0.clone(), inner.1);
            let name = self.name(n);
            s.blocks.insert(name, (nesting_number(nesting.text()?), *min as u32, *max as u32, inner));
        }
        let from = match base {
            Some(b) => self.shape_index.get(&b.0).copied(),
            None => None,
        };
        self.put_shape(s.clone(), from);
        Some((s, from))
    }
    fn nested(&mut self, nesting: &str, shape: u32) -> u32 {
        let one = self.put_type(RawType::Of(9, shape));
        match nesting {
            "list" => self.put_type(RawType::Of(4, one)),
            "set" => self.put_type(RawType::Of(5, one)),
            "map" => self.put_type(RawType::Of(6, one)),
            _ => one,
        }
    }
    /// The type exists in the current version, but its content is not at hand.
    pub fn name_only(&mut self, thing: Thing, name: &str) {
        let n = self.name(name);
        self.seen[thing as usize].entry(n).or_insert(Code::NameOnly);
    }
    fn finish_version(&mut self) {
        let Some((_, complete)) = self.versions.last().copied() else { return };
        let at = self.versions.len() as u32 - 1;
        // Only the official lists have a part about the provider itself, and only they know its functions.
        let official = !self.seen[3].is_empty();
        for k in 0..5 {
            let seen = core::mem::take(&mut self.seen[k]);
            let missing = if complete && (k < 3 || official) { Code::Gone } else { Code::Unsure };
            for (n, l) in self.things[k].iter_mut() {
                if !seen.contains_key(n) && l.last().is_some_and(|x| x.1 != missing) {
                    l.push((at, missing));
                }
            }
            for (n, code) in seen {
                let l = self.things[k].entry(n).or_insert_with(|| {
                    // Before its first appearance: not there in complete lists, otherwise not known.
                    let mut l: Vec<(u32, Code)> = vec![];
                    for (i, v) in self.versions[..at as usize].iter().enumerate() {
                        let c = if v.1 && (k < 3 || official) { Code::Gone } else { Code::Unsure };
                        if l.last().is_none_or(|x| x.1 != c) {
                            l.push((i as u32, c));
                        }
                    }
                    l
                });
                if l.last().is_none_or(|x| x.1 != code) {
                    l.push((at, code));
                }
            }
        }
    }
    fn name(&mut self, n: &str) -> Rc<str> {
        if let Some((k, _)) = self.names.get_key_value(n) {
            return k.clone();
        }
        let r: Rc<str> = n.into();
        self.names.insert(r.clone(), 0);
        r
    }
    fn put_type(&mut self, t: RawType) -> u32 {
        if let Some(i) = self.type_index.get(&t) {
            return *i;
        }
        self.types.push(t.clone());
        self.type_index.insert(t, self.types.len() as u32 - 1);
        self.types.len() as u32 - 1
    }
    fn put_shape(&mut self, s: RawShape, base: Option<u32>) -> u32 {
        if let Some(i) = self.shape_index.get(&s) {
            return *i;
        }
        self.shapes.push(s.clone());
        self.base.push(base);
        self.shape_index.insert(s, self.shapes.len() as u32 - 1);
        self.shapes.len() as u32 - 1
    }
    fn ty(&mut self, j: &Json) -> u32 {
        let t = match &j.value {
            Value::Text(t) => match &**t {
                "string" => RawType::Text,
                "number" => RawType::Number,
                "bool" => RawType::Bool,
                _ => RawType::Any,
            },
            Value::List(l) if l.len() == 2 => match l[0].text().unwrap_or("") {
                "list" => RawType::Of(4, self.ty(&l[1])),
                "set" => RawType::Of(5, self.ty(&l[1])),
                "map" => RawType::Of(6, self.ty(&l[1])),
                "object" => {
                    let mut o: Vec<_> = l[1].members().iter().map(|(n, _, t)| (self.name(n), self.ty(t))).collect();
                    o.sort();
                    RawType::Object(o)
                }
                "tuple" => RawType::Tuple(l[1].items().iter().map(|t| self.ty(t)).collect()),
                _ => RawType::Any,
            },
            _ => RawType::Any,
        };
        self.put_type(t)
    }
    /// `before`: what this block was in the version before, so that only the difference is written.
    fn shape(&mut self, j: &Json, before: Option<u32>) -> u32 {
        let mut s = RawShape { old: j.yes("deprecated"), ..RawShape::default() };
        for (n, _, a) in j.get("attributes").map_or(&[][..], |x| x.members()) {
            let bits = a.yes("required") as u8 | (a.yes("optional") as u8) << 1 | (a.yes("computed") as u8) << 2 | (a.yes("deprecated") as u8) << 3;
            let name = self.name(n);
            let t = match a.get("nested_type") {
                Some(inner) => {
                    let old = before.and_then(|b| self.shapes[b as usize].args.get(&name).copied()).and_then(|a| self.inner_shape(a.1));
                    let s = self.shape(inner, old);
                    self.nested(inner.text_at("nesting_mode"), s)
                }
                None => match a.get("type") {
                    Some(t) => self.ty(t),
                    None => self.put_type(RawType::Any),
                },
            };
            s.args.insert(name, (bits, t));
        }
        for (n, _, b) in j.get("block_types").map_or(&[][..], |x| x.members()) {
            let name = self.name(n);
            let nesting = nesting_number(b.text_at("nesting_mode"));
            let old = before.and_then(|x| self.shapes[x as usize].blocks.get(&name).map(|b| b.3));
            let empty = Json { value: Value::Null, start: 0, end: 0 };
            let inner = self.shape(b.get("block").unwrap_or(&empty), old);
            s.blocks.insert(name, (nesting, b.number_at("min_items") as u32, b.number_at("max_items") as u32, inner));
        }
        self.put_shape(s, before)
    }
    fn inner_shape(&self, t: u32) -> Option<u32> {
        match self.types[t as usize] {
            RawType::Of(9, s) => Some(s),
            RawType::Of(_, t) => self.inner_shape(t),
            _ => None,
        }
    }

    /// The finished file.
    pub fn finish(mut self, provider: &str, source: &str, date: &str) -> Vec<u8> {
        self.finish_version();
        let mut o = Out(b"TFBL\x03".to_vec());
        for t in [provider, source, date] {
            o.n(t.len() as u32);
            o.0.extend_from_slice(t.as_bytes());
        }
        // Names: sorted, so that neighbours share their first letters.
        o.n(self.names.len() as u32);
        let mut last = String::new();
        for (i, (n, at)) in self.names.iter_mut().enumerate() {
            *at = i as u32;
            let same = n.bytes().zip(last.bytes()).take_while(|(a, b)| a == b).count();
            o.n(same as u32);
            o.n((n.len() - same) as u32);
            o.0.extend_from_slice(&n.as_bytes()[same..]);
            last = n.to_string();
        }
        o.n(self.versions.len() as u32);
        for (v, complete) in &self.versions {
            for n in [v.0, v.1, v.2, *complete as u32] {
                o.n(n);
            }
        }
        o.n(self.types.len() as u32);
        for t in &self.types {
            match t {
                RawType::Any => o.n(0),
                RawType::Text => o.n(1),
                RawType::Number => o.n(2),
                RawType::Bool => o.n(3),
                RawType::Of(k, t) => {
                    o.n(*k as u32);
                    o.n(*t);
                }
                RawType::Object(l) => {
                    o.n(7);
                    o.n(l.len() as u32);
                    let mut last = 0;
                    for (n, t) in l {
                        o.gap(self.names[n], &mut last);
                        o.n(*t);
                    }
                }
                RawType::Tuple(l) => {
                    o.n(8);
                    o.n(l.len() as u32);
                    l.iter().for_each(|t| o.n(*t));
                }
            }
        }
        let shapes: Vec<Vec<u8>> = (0..self.shapes.len()).map(|i| self.shape_bytes(i)).collect();
        o.n(shapes.len() as u32);
        shapes.iter().for_each(|s| o.n(s.len() as u32));
        shapes.iter().for_each(|s| o.0.extend_from_slice(s));
        for l in &self.things {
            o.n(l.len() as u32);
            let mut last = 0;
            for (n, runs) in l {
                o.gap(self.names[n], &mut last);
                o.n(runs.len() as u32);
                let mut before = 0;
                for (at, code) in runs {
                    o.n(at - before);
                    before = *at;
                    o.n(match code {
                        Code::Gone => 0,
                        Code::NameOnly => 1,
                        Code::Unsure => 2,
                        Code::Shape(s) => 3 + s,
                    });
                }
            }
        }
        let texts: alloc::collections::BTreeSet<&Rc<str>> = self.advice.values().collect();
        let texts: BTreeMap<&Rc<str>, u32> = texts.into_iter().enumerate().map(|(i, t)| (t, i as u32)).collect();
        o.n(texts.len() as u32);
        for t in texts.keys() {
            o.n(t.len() as u32);
            o.0.extend_from_slice(t.as_bytes());
        }
        o.n(self.advice.len() as u32);
        for ((thing, path), t) in &self.advice {
            o.n(*thing);
            o.n(path.len() as u32);
            path.iter().for_each(|p| o.n(self.names[p]));
            o.n(texts[t]);
        }
        o.0
    }
    fn shape_bytes(&self, i: usize) -> Vec<u8> {
        let s = &self.shapes[i];
        let whole = self.shape_like(s, None);
        match self.base[i] {
            Some(b) if (b as usize) < i => {
                let part = self.shape_like(s, Some(b));
                if part.len() < whole.len() {
                    part
                } else {
                    whole
                }
            }
            _ => whole,
        }
    }
    fn shape_like(&self, s: &RawShape, base: Option<u32>) -> Vec<u8> {
        let none = RawShape::default();
        let b = base.map_or(&none, |b| &self.shapes[b as usize]);
        let mut o = Out(vec![]);
        o.n(s.old as u32 | (base.is_some() as u32) << 1);
        if let Some(at) = base {
            o.n(at);
            for gone in
                [b.args.keys().filter(|k| !s.args.contains_key(*k)).collect::<Vec<_>>(), b.blocks.keys().filter(|k| !s.blocks.contains_key(*k)).collect()]
            {
                o.n(gone.len() as u32);
                let mut last = 0;
                gone.iter().for_each(|k| o.gap(self.names[*k], &mut last));
            }
        }
        let args: Vec<_> = s.args.iter().filter(|(k, v)| b.args.get(*k) != Some(v)).collect();
        o.n(args.len() as u32);
        let mut last = 0;
        for (n, (bits, t)) in args {
            o.gap(self.names[n], &mut last);
            o.n(*bits as u32);
            o.n(*t);
        }
        let blocks: Vec<_> = s.blocks.iter().filter(|(k, v)| b.blocks.get(*k) != Some(v)).collect();
        o.n(blocks.len() as u32);
        let mut last = 0;
        for (n, (nesting, min, max, shape)) in blocks {
            o.gap(self.names[n], &mut last);
            let limits = *min > 0 || *max > 0;
            o.n(*nesting as u32 | (limits as u32) << 3);
            if limits {
                o.n(*min);
                o.n(*max);
            }
            o.n(*shape);
        }
        o.0
    }
}
/// A body of the store, and the number of the shape that it was made from.
type Rebuilt = (RawShape, Option<u32>);
fn nesting_number(w: &str) -> u8 {
    match w {
        "single" => 0,
        "set" => 2,
        "map" => 3,
        "group" => 4,
        _ => 1,
    }
}
struct Out(Vec<u8>);
impl Out {
    fn n(&mut self, mut n: u32) {
        while n > 127 {
            self.0.push(n as u8 | 128);
            n >>= 7;
        }
        self.0.push(n as u8);
    }
    fn gap(&mut self, n: u32, last: &mut u32) {
        self.n(n - *last);
        *last = n;
    }
}
