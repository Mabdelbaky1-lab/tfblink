//! `.tf.json` and `.tofu.json`: the same things written as JSON.
//! What is an argument and what is a block follows from the place, and inside a resource from the list of the provider.
use super::native::read_template;
use super::*;
use crate::json::{self, Json, Value};
use alloc::{vec, vec::Vec};

/// Blocks that belong to the language, with the number of their labels.
const BLOCKS: &[(&str, usize)] = &[
    ("resource", 2),
    ("data", 2),
    ("ephemeral", 2),
    ("module", 1),
    ("variable", 1),
    ("output", 1),
    ("provider", 1),
    ("check", 1),
    ("locals", 0),
    ("terraform", 0),
    ("moved", 0),
    ("removed", 0),
    ("import", 0),
    ("action", 2),
    ("list", 2),
];
const INNER: &[(&str, usize)] = &[
    ("lifecycle", 0),
    ("connection", 0),
    ("provisioner", 1),
    ("dynamic", 1),
    ("content", 0),
    ("validation", 0),
    ("precondition", 0),
    ("postcondition", 0),
    ("required_providers", 0),
    ("backend", 1),
    ("cloud", 0),
    ("provider_meta", 1),
    ("encryption", 0),
    ("assert", 0),
    ("action_trigger", 0),
];

pub fn read_json(text: &[u8], file: u32) -> (Body, Option<Broken>) {
    if core::str::from_utf8(text).is_err() {
        return (Body::default(), Some(Broken { at: 0, fault: Fault::NotUtf8 }));
    }
    let j = match json::read(text) {
        Ok(j) => j,
        Err(at) => return (Body::default(), Some(Broken { at, fault: Fault::BadJson })),
    };
    let mut body = Body { json: true, ..Body::default() };
    // A file may also be a list of such objects.
    for one in one_or_many(&j) {
        for (name, at, value) in one.members() {
            let kind = Name { text: name.clone(), span: inside(file, *at) };
            match BLOCKS.iter().find(|b| b.0 == &**name) {
                Some((_, labels)) => blocks(&kind, *labels, vec![], value, file, &mut body.blocks),
                None if &**name == "//" => {}
                None => body.blocks.push(Block { span: kind.span, kind, labels: vec![], body: Body { json: true, ..Body::default() } }),
            }
        }
    }
    (body, None)
}
fn one_or_many(j: &Json) -> &[Json] {
    match &j.value {
        Value::List(l) => l,
        _ => core::slice::from_ref(j),
    }
}
/// The part between the quotes.
fn inside(file: u32, at: (u32, u32)) -> Span {
    Span { file, start: at.0 + 1, end: at.1 - 1 }
}
fn blocks(kind: &Name, labels: usize, have: Vec<Name>, j: &Json, file: u32, out: &mut Vec<Block>) {
    for one in one_or_many(j) {
        if labels > 0 {
            for (name, at, value) in one.members() {
                let mut have = have.clone();
                have.push(Name { text: name.clone(), span: inside(file, *at) });
                blocks(kind, labels - 1, have, value, file, out);
            }
        } else if let Value::Object(_) = one.value {
            let place = have.last().map_or(kind.span, |n| n.span);
            out.push(Block { kind: kind.clone(), labels: have.clone(), body: body(one, file), span: Span { end: one.end, ..place } });
        }
    }
}
fn body(j: &Json, file: u32) -> Body {
    let mut b = Body { json: true, ..Body::default() };
    for (name, at, value) in j.members() {
        let kind = Name { text: name.clone(), span: inside(file, *at) };
        match INNER.iter().find(|x| x.0 == &**name) {
            _ if &**name == "//" => {}
            Some((_, labels)) if !matches!(value.value, Value::Text(_)) => blocks(&kind, *labels, vec![], value, file, &mut b.blocks),
            _ => b.attrs.push(Attr { name: kind, value: expr(value, file) }),
        }
    }
    b
}
fn expr(j: &Json, file: u32) -> Expr {
    let span = Span { file, start: j.start, end: j.end };
    let kind = match &j.value {
        Value::Null => Kind::Null,
        Value::Bool(b) => Kind::Bool(*b),
        Value::Number(n) => Kind::Number(*n),
        Value::List(l) => Kind::List(l.iter().map(|x| expr(x, file)).collect()),
        Value::Object(l) => Kind::Object(
            l.iter()
                .map(|(name, at, v)| {
                    let place = inside(file, *at);
                    let key = match text(name, place) {
                        Kind::Text(text) => Key::Name(Name { text, span: place }),
                        kind => Key::Computed(Expr { kind, span: place }),
                    };
                    (key, expr(v, file))
                })
                .collect(),
        ),
        Value::Text(t) => text(t, span),
    };
    Expr { kind, span }
}
fn text(t: &str, place: Span) -> Kind {
    if !t.contains("${") && !t.contains("%{") {
        return Kind::Text(t.into());
    }
    match read_template(t.as_bytes(), place) {
        Some(parts) => Kind::Template(parts),
        // Not readable as a text with inserted parts: nothing is said about it.
        None => Kind::Template(vec![Part::Text]),
    }
}

/// An argument read from JSON as the blocks that the list says it is. None: a part of it is calculated.
pub fn body_from_json(name: &Name, value: &Expr) -> Option<Vec<Block>> {
    let make = |e: &Expr| {
        let Kind::Object(l) = &e.kind else { return None };
        let mut b = Body { json: true, ..Body::default() };
        for (k, v) in l {
            match k {
                Key::Name(n) if &*n.text == "//" => {}
                Key::Name(n) if &*n.text != "dynamic" => b.attrs.push(Attr { name: n.clone(), value: v.clone() }),
                _ => return None,
            }
        }
        Some(Block { kind: name.clone(), labels: vec![], body: b, span: name.span })
    };
    match &value.kind {
        Kind::List(l) => l.iter().map(make).collect(),
        Kind::Null => Some(vec![]),
        _ => make(value).map(|b| vec![b]),
    }
}
