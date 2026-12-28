//! The lists: which resources, arguments and blocks a version of the provider knows.
//! One file holds all versions. What stays the same between two versions is stored once (see `write`).
mod read;
mod write;

pub use read::Lists;
pub use write::Maker;

use alloc::{boxed::Box, rc::Rc, string::String, vec::Vec};

/// The kinds of things a provider has. The number is the place in the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Thing {
    Resource = 0,
    Data = 1,
    Ephemeral = 2,
    /// The settings of the provider itself; the name is that of the provider.
    Provider = 3,
    /// `provider::aws::arn_parse`. Only the names.
    Function = 4,
}
pub const THINGS: [Thing; 5] = [Thing::Resource, Thing::Data, Thing::Ephemeral, Thing::Provider, Thing::Function];
impl Thing {
    /// The word that stands in front of the block.
    pub fn word(self) -> &'static str {
        ["resource", "data", "ephemeral", "provider", "function"][self as usize]
    }
    pub fn from_word(w: &str) -> Option<Thing> {
        THINGS.into_iter().find(|t| t.word() == w)
    }
}

/// What kind of value something is. `Any` means "not known", and nothing is ever reported about it.
#[derive(Clone, Debug, PartialEq)]
pub enum Ty {
    Any,
    Text,
    Number,
    Bool,
    List(Rc<Ty>),
    Set(Rc<Ty>),
    Map(Rc<Ty>),
    Object(Rc<Vec<Field>>),
    Tuple(Rc<Vec<Ty>>),
    /// The content of a resource or a block, by its number in the lists.
    Shape(u32),
    /// A value of the provider that has left its place: through a local value, a loop, a function or an output.
    Own(Rc<Own>),
}
/// Where such a value comes from, so that old names and replacements are still found.
#[derive(Clone, Debug, PartialEq)]
pub struct Own {
    pub thing: Thing,
    pub name: Box<str>,
    /// The way from the resource to this value.
    pub path: String,
    pub ty: Ty,
}
impl Ty {
    /// Without the note where it comes from.
    pub fn bare(&self) -> &Ty {
        match self {
            Ty::Own(o) => o.ty.bare(),
            t => t,
        }
    }
    /// Notes where a value comes from: on everything that has names inside.
    pub fn owned(self, thing: Thing, name: &str, path: &str) -> Ty {
        let inner = |t: &Rc<Ty>| Rc::new((**t).clone().owned(thing, name, path));
        match self {
            Ty::Shape(_) | Ty::Object(_) => Ty::Own(Rc::new(Own { thing, name: name.into(), path: path.into(), ty: self })),
            Ty::List(t) => Ty::List(inner(&t)),
            Ty::Set(t) => Ty::Set(inner(&t)),
            Ty::Map(t) => Ty::Map(inner(&t)),
            t => t,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub name: Box<str>,
    pub ty: Ty,
    pub optional: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arg {
    pub required: bool,
    pub optional: bool,
    pub computed: bool,
    pub old: bool,
    pub ty: Ty,
}
impl Arg {
    pub fn can_be_set(&self) -> bool {
        self.required || self.optional
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nesting {
    Single = 0,
    List = 1,
    Set = 2,
    Map = 3,
    Group = 4,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inner {
    pub nesting: Nesting,
    pub min: u32,
    /// 0: no limit.
    pub max: u32,
    pub shape: u32,
}
/// What may stand in a resource or a block. Both lists are sorted by name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    pub old: bool,
    pub args: Vec<(Rc<str>, Arg)>,
    pub blocks: Vec<(Rc<str>, Inner)>,
}
impl Shape {
    pub fn arg(&self, name: &str) -> Option<&Arg> {
        self.args.binary_search_by(|a| (*a.0).cmp(name)).ok().map(|i| &self.args[i].1)
    }
    pub fn block(&self, name: &str) -> Option<&Inner> {
        self.blocks.binary_search_by(|a| (*a.0).cmp(name)).ok().map(|i| &self.blocks[i].1)
    }
    pub fn has(&self, name: &str) -> bool {
        self.arg(name).is_some() || self.block(name).is_some()
    }
}

/// What the lists say about a type in one version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Known {
    /// It does not exist, and that is certain.
    No,
    /// It exists, but its content is not in these lists.
    NameOnly,
    /// These lists do not say anything about it.
    Unsure,
    Shape(u32),
}
