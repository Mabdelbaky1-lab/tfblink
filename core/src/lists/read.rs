//! Reads the file that `write` makes. Only the names are unpacked at the start; a resource is unpacked when somebody asks for it.
//! The file is checked while reading: a damaged one gives an error or "not known", never a crash.
use super::*;
use crate::version::Version;
use alloc::{borrow::Cow, collections::BTreeMap, string::String};
use core::cell::RefCell;

pub struct Lists {
    pub provider: String,
    /// Where the lists come from, with the licence.
    pub source: String,
    pub date: String,
    versions: Vec<Version>,
    complete: Vec<bool>,
    names: Vec<Rc<str>>,
    types: Vec<Ty>,
    /// First and last byte of every shape.
    places: Vec<(usize, usize)>,
    data: Vec<u8>,
    things: [Runs; 5],
    advice: BTreeMap<String, Rc<str>>,
    shapes: RefCell<BTreeMap<u32, Rc<Shape>>>,
}

/// For each name: at which version what is known changes.
type Runs = BTreeMap<Rc<str>, Vec<(u32, u32)>>;
struct In<'a>(&'a [u8], usize);
type Read<T> = Result<T, &'static str>;
const BAD: &str = "the file with the lists is damaged";
impl In<'_> {
    fn n(&mut self) -> Read<u32> {
        let mut n = 0u32;
        for k in 0..5 {
            let c = *self.0.get(self.1).ok_or(BAD)?;
            self.1 += 1;
            n |= ((c & 127) as u32) << (7 * k);
            if c < 128 {
                return Ok(n);
            }
        }
        Err(BAD)
    }
    /// A number of things that follow. Each needs at least one byte, so a larger number is damage.
    fn count(&mut self) -> Read<usize> {
        let n = self.n()? as usize;
        if n > self.0.len() - self.1 {
            Err(BAD)
        } else {
            Ok(n)
        }
    }
    fn bytes(&mut self, n: usize) -> Read<&[u8]> {
        let b = self.0.get(self.1..self.1.checked_add(n).ok_or(BAD)?).ok_or(BAD)?;
        self.1 += n;
        Ok(b)
    }
    fn text(&mut self) -> Read<String> {
        let n = self.count()?;
        Ok(String::from_utf8_lossy(self.bytes(n)?).into_owned())
    }
    fn gap(&mut self, last: &mut u32) -> Read<u32> {
        *last = last.checked_add(self.n()?).ok_or(BAD)?;
        Ok(*last)
    }
}

impl Lists {
    /// Opens the file, also when it was packed with gzip.
    pub fn open(bytes: &[u8]) -> Result<Lists, &'static str> {
        let data: Cow<[u8]> = if bytes.starts_with(&[0x1F, 0x8B]) {
            crate::unzip::gunzip(bytes, 64 << 20).ok_or(BAD)?.into()
        } else {
            bytes.into()
        };
        if !data.starts_with(b"TFBL") {
            return Err("this is not a file with lists");
        }
        if data.get(4) != Some(&3) {
            return Err("these lists have another form; they and the program do not fit together");
        }
        let mut i = In(&data, 5);
        let (provider, source, date) = (i.text()?, i.text()?, i.text()?);
        let mut names: Vec<Rc<str>> = Vec::new();
        let mut last: Vec<u8> = Vec::new();
        for _ in 0..i.count()? {
            let same = i.n()? as usize;
            let more = i.count()?;
            if same > last.len() {
                return Err(BAD);
            }
            last.truncate(same);
            last.extend_from_slice(i.bytes(more)?);
            names.push(core::str::from_utf8(&last).map_err(|_| BAD)?.into());
        }
        let name = |n: u32| names.get(n as usize).cloned().ok_or(BAD);
        let (mut versions, mut complete) = (Vec::new(), Vec::new());
        for _ in 0..i.count()? {
            versions.push(Version(i.n()?, i.n()?, i.n()?));
            complete.push(i.n()? == 1);
        }
        let mut types: Vec<Ty> = Vec::new();
        for _ in 0..i.count()? {
            let kind = i.n()?;
            let earlier = |n: u32| types.get(n as usize).cloned().ok_or(BAD);
            let t = match kind {
                0 => Ty::Any,
                1 => Ty::Text,
                2 => Ty::Number,
                3 => Ty::Bool,
                4 => Ty::List(earlier(i.n()?)?.into()),
                5 => Ty::Set(earlier(i.n()?)?.into()),
                6 => Ty::Map(earlier(i.n()?)?.into()),
                7 => {
                    let (mut l, mut last) = (Vec::new(), 0);
                    for _ in 0..i.count()? {
                        l.push(Field { name: (*name(i.gap(&mut last)?)?).into(), ty: earlier(i.n()?)?, optional: false });
                    }
                    Ty::Object(l.into())
                }
                8 => {
                    let mut l = Vec::new();
                    for _ in 0..i.count()? {
                        l.push(earlier(i.n()?)?);
                    }
                    Ty::Tuple(l.into())
                }
                9 => Ty::Shape(i.n()?),
                _ => return Err(BAD),
            };
            types.push(t);
        }
        let count = i.count()?;
        let mut lengths = Vec::with_capacity(count);
        for _ in 0..count {
            lengths.push(i.n()? as usize);
        }
        let mut places = Vec::with_capacity(count);
        for l in lengths {
            let from = i.1;
            i.bytes(l)?;
            places.push((from, i.1));
        }
        let mut things: [Runs; 5] = Default::default();
        for all in &mut things {
            let mut last = 0;
            for _ in 0..i.count()? {
                let n = name(i.gap(&mut last)?)?;
                let (mut runs, mut at) = (Vec::new(), 0);
                for _ in 0..i.count()? {
                    runs.push((i.gap(&mut at)?, i.n()?));
                }
                all.insert(n, runs);
            }
        }
        let mut texts: Vec<Rc<str>> = Vec::new();
        for _ in 0..i.count()? {
            texts.push(i.text()?.into());
        }
        let mut advice = BTreeMap::new();
        for _ in 0..i.count()? {
            let mut path: String = THINGS.get(i.n()? as usize).ok_or(BAD)?.word().into();
            for _ in 0..i.count()? {
                path.push('.');
                path.push_str(&name(i.n()?)?);
            }
            advice.insert(path, texts.get(i.n()? as usize).cloned().ok_or(BAD)?);
        }
        Ok(Lists { provider, source, date, versions, complete, names, types, places, data: data.into_owned(), things, advice, shapes: RefCell::default() })
    }

    pub fn versions(&self) -> &[Version] {
        &self.versions
    }
    /// The number of a version in these lists.
    pub fn number(&self, v: Version) -> Option<usize> {
        self.versions.binary_search(&v).ok()
    }
    pub fn is_complete(&self, version: usize) -> bool {
        self.complete.get(version).copied().unwrap_or(false)
    }
    pub fn known(&self, thing: Thing, name: &str, version: usize) -> Known {
        match self.things[thing as usize].get(name) {
            Some(runs) => runs.iter().rev().find(|r| r.0 as usize <= version).map_or(Known::Unsure, |r| self.code(r.1)),
            None if !self.is_complete(version) || thing == Thing::Provider => Known::Unsure,
            // Only lists with a part about the provider itself know its functions.
            None if thing == Thing::Function
                && !self.things[Thing::Provider as usize].keys().any(|p| matches!(self.known(Thing::Provider, p, version), Known::Shape(_))) =>
            {
                Known::Unsure
            }
            None => Known::No,
        }
    }
    fn code(&self, c: u32) -> Known {
        match c {
            0 => Known::No,
            1 => Known::NameOnly,
            2 => Known::Unsure,
            c if (c as usize - 3) < self.places.len() => Known::Shape(c - 3),
            _ => Known::Unsure,
        }
    }
    /// The versions at which something changed for this type, with what is known from there on.
    pub fn changes(&self, thing: Thing, name: &str) -> Vec<(usize, Known)> {
        self.things[thing as usize].get(name).map_or(Vec::new(), |l| l.iter().map(|r| (r.0 as usize, self.code(r.1))).collect())
    }
    /// All names of this kind that exist in a version.
    pub fn names(&self, thing: Thing, version: usize) -> impl Iterator<Item = &str> {
        self.things[thing as usize].iter().map(|x| &**x.0).filter(move |n| matches!(self.known(thing, n, version), Known::Shape(_) | Known::NameOnly))
    }
    /// What the provider itself says about a deprecated name.
    pub fn advice(&self, thing: Thing, name: &str, path: &str) -> Option<&str> {
        let dot = if path.is_empty() { "" } else { "." };
        self.advice.get(&alloc::format!("{}.{name}{dot}{path}", thing.word())).map(|t| &**t)
    }
    /// How many types have their whole content in this version.
    pub fn count(&self, version: usize) -> usize {
        THINGS.iter().map(|t| self.things[*t as usize].keys().filter(|n| matches!(self.known(*t, n, version), Known::Shape(_))).count()).sum()
    }
    pub fn shape(&self, n: u32) -> Rc<Shape> {
        if let Some(s) = self.shapes.borrow().get(&n) {
            return s.clone();
        }
        let s: Rc<Shape> = self.unpack(n).unwrap_or_default().into();
        self.shapes.borrow_mut().insert(n, s.clone());
        s
    }
    fn unpack(&self, n: u32) -> Read<Shape> {
        // From this shape back to one that is written completely, then forward again.
        let mut chain = alloc::vec![n];
        loop {
            let (from, to) = *self.places.get(chain[chain.len() - 1] as usize).ok_or(BAD)?;
            let mut i = In(&self.data[..to], from);
            if i.n()? & 2 == 0 {
                break;
            }
            let base = i.n()?;
            if base >= chain[chain.len() - 1] {
                return Err(BAD);
            }
            chain.push(base);
        }
        let (mut args, mut blocks) = (BTreeMap::new(), BTreeMap::new());
        let mut old = false;
        let name = |n: u32| self.names.get(n as usize).cloned().ok_or(BAD);
        for n in chain.into_iter().rev() {
            let (from, to) = self.places[n as usize];
            let mut i = In(&self.data[..to], from);
            let bits = i.n()?;
            old = bits & 1 == 1;
            if bits & 2 > 0 {
                i.n()?;
                let mut last = 0;
                for _ in 0..i.count()? {
                    args.remove(&name(i.gap(&mut last)?)?);
                }
                let mut last = 0;
                for _ in 0..i.count()? {
                    blocks.remove(&name(i.gap(&mut last)?)?);
                }
            }
            let mut last = 0;
            for _ in 0..i.count()? {
                let n = name(i.gap(&mut last)?)?;
                let bits = i.n()?;
                let ty = self.types.get(i.n()? as usize).cloned().ok_or(BAD)?;
                args.insert(n, Arg { required: bits & 1 > 0, optional: bits & 2 > 0, computed: bits & 4 > 0, old: bits & 8 > 0, ty });
            }
            let mut last = 0;
            for _ in 0..i.count()? {
                let n = name(i.gap(&mut last)?)?;
                let bits = i.n()?;
                let nesting = [Nesting::Single, Nesting::List, Nesting::Set, Nesting::Map, Nesting::Group].get(bits as usize & 7).copied().ok_or(BAD)?;
                let (min, max) = if bits & 8 > 0 { (i.n()?, i.n()?) } else { (0, 0) };
                blocks.insert(n, Inner { nesting, min, max, shape: i.n()? });
            }
        }
        Ok(Shape { old, args: args.into_iter().collect(), blocks: blocks.into_iter().collect() })
    }
}
