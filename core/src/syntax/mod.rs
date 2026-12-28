//! The language of `.tf` and `.tofu` files as a tree. Every part knows its place, so that a message can point at it.
//! Written from the public description of the language and from the behaviour of OpenTofu (MPL-2.0).
mod json_file;
mod native;

pub use json_file::{body_from_json, read_json};
pub use native::{read_expr, read_native};

use alloc::{boxed::Box, vec::Vec};

/// A piece of a file: the number of the file, first byte, byte after the last one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span {
    pub file: u32,
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Debug)]
pub struct Name {
    pub text: Box<str>,
    pub span: Span,
}

#[derive(Clone, Debug, Default)]
pub struct Body {
    pub attrs: Vec<Attr>,
    pub blocks: Vec<Block>,
    /// Read from JSON: there only the list can say whether a name is an argument or a block.
    pub json: bool,
}
#[derive(Clone, Debug)]
pub struct Attr {
    pub name: Name,
    pub value: Expr,
}
#[derive(Clone, Debug)]
pub struct Block {
    pub kind: Name,
    pub labels: Vec<Name>,
    pub body: Body,
    /// From the first letter to the closing bracket.
    pub span: Span,
}
impl Body {
    pub fn attr(&self, name: &str) -> Option<&Attr> {
        self.attrs.iter().find(|a| &*a.name.text == name)
    }
    pub fn block(&self, kind: &str) -> Option<&Block> {
        self.blocks.iter().find(|b| &*b.kind.text == kind)
    }
}
impl Block {
    pub fn label(&self, i: usize) -> &str {
        self.labels.get(i).map_or("", |l| &l.text)
    }
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: Kind,
    pub span: Span,
}
#[derive(Clone, Debug)]
pub enum Kind {
    Null,
    Bool(bool),
    Number(f64),
    /// Text without anything inserted.
    Text(Box<str>),
    Template(Vec<Part>),
    List(Vec<Expr>),
    Object(Vec<(Key, Expr)>),
    For(Box<For>),
    If(Box<[Expr; 3]>),
    /// Something calculated: the result is a number, or yes/no.
    Math(Vec<Expr>),
    Logic(Vec<Expr>),
    Call(Box<Call>),
    /// `aws_vpc.main[0].id`: a name and the steps after it.
    Path(Box<Path>),
    /// Steps after anything that is not a plain name: `f(x)[0].id`.
    Steps(Box<(Expr, Vec<Step>)>),
}
#[derive(Clone, Debug)]
pub enum Key {
    Name(Name),
    /// `(var.x) = ...` and texts with something inserted.
    Computed(Expr),
}
#[derive(Clone, Debug)]
pub struct For {
    pub key: Option<Name>,
    pub value: Name,
    pub over: Expr,
    /// One result for a list, two for an object.
    pub result: Vec<Expr>,
    pub filter: Option<Expr>,
    pub object: bool,
}
#[derive(Clone, Debug)]
pub struct Call {
    pub name: Name,
    pub args: Vec<Expr>,
}
#[derive(Clone, Debug)]
pub struct Path {
    pub root: Name,
    pub steps: Vec<Step>,
}
#[derive(Clone, Debug)]
pub struct Step {
    pub kind: StepKind,
    pub span: Span,
}
#[derive(Clone, Debug)]
pub enum StepKind {
    Name(Box<str>),
    Index(Box<Expr>),
    /// `.0`, the old way to write `[0]`. After `.*` it goes into each member, `[0]` does not.
    DotIndex(Box<Expr>),
    /// `.*`: the names and the numbers after a dot go into each member.
    DotStar,
    /// `[*]`: everything that follows goes into each member.
    Star,
}
#[derive(Clone, Debug)]
pub enum Part {
    Text,
    Value(Expr),
    If(Expr, Vec<Part>, Vec<Part>),
    For(Box<PartFor>),
}
#[derive(Clone, Debug)]
pub struct PartFor {
    pub key: Option<Name>,
    pub value: Name,
    pub over: Expr,
    pub body: Vec<Part>,
}

/// Why a file cannot be read any further.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    TextWithoutEnd,
    LineBreakInText,
    HeredocWithoutEnd,
    BracketWithoutEnd(u8),
    WrongBracket,
    ValueExpected,
    NameExpected,
    EqualsOrBlockExpected,
    NewLineExpected,
    CommaExpected,
    BadDirective,
    TooDeep,
    NotUtf8,
    BadJson,
}
impl Fault {
    /// Key of the sentence in `words`.
    pub fn code(self) -> &'static str {
        match self {
            Fault::TextWithoutEnd => "text_without_end",
            Fault::LineBreakInText => "line_break_in_text",
            Fault::HeredocWithoutEnd => "heredoc_without_end",
            Fault::BracketWithoutEnd(b'{') => "brace_without_end",
            Fault::BracketWithoutEnd(b'[') => "square_without_end",
            Fault::BracketWithoutEnd(_) => "round_without_end",
            Fault::WrongBracket => "wrong_bracket",
            Fault::ValueExpected => "value_expected",
            Fault::NameExpected => "name_expected",
            Fault::EqualsOrBlockExpected => "equals_or_block_expected",
            Fault::NewLineExpected => "new_line_expected",
            Fault::CommaExpected => "comma_expected",
            Fault::BadDirective => "bad_directive",
            Fault::TooDeep => "too_deep",
            Fault::NotUtf8 => "not_utf8",
            Fault::BadJson => "bad_json",
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Broken {
    pub at: u32,
    pub fault: Fault,
}

/// How many brackets may stand inside each other. A damaged file must not be able to fill the memory for calls.
pub const DEEPEST: u32 = 120;
