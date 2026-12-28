//! JSON: a reader that knows the place of every value, and a small writer.
use crate::syntax::DEEPEST;
use alloc::{boxed::Box, format, string::String, vec::Vec};

#[derive(Clone, Debug)]
pub struct Json {
    pub value: Value,
    pub start: u32,
    pub end: u32,
}
#[derive(Clone, Debug)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    Text(Box<str>),
    List(Vec<Json>),
    /// Name, first and last byte of the name (with the quotes), value.
    Object(Vec<(Box<str>, (u32, u32), Json)>),
}
impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        self.members().iter().find(|m| &*m.0 == key).map(|m| &m.2)
    }
    pub fn members(&self) -> &[(Box<str>, (u32, u32), Json)] {
        match &self.value {
            Value::Object(o) => o,
            _ => &[],
        }
    }
    pub fn items(&self) -> &[Json] {
        match &self.value {
            Value::List(l) => l,
            _ => &[],
        }
    }
    pub fn text(&self) -> Option<&str> {
        match &self.value {
            Value::Text(t) => Some(t),
            _ => None,
        }
    }
    /// The text under this name, or "".
    pub fn text_at(&self, key: &str) -> &str {
        self.get(key).and_then(Json::text).unwrap_or("")
    }
    pub fn yes(&self, key: &str) -> bool {
        matches!(self.get(key), Some(Json { value: Value::Bool(true), .. }))
    }
    pub fn number_at(&self, key: &str) -> f64 {
        match self.get(key) {
            Some(Json { value: Value::Number(n), .. }) => *n,
            _ => 0.0,
        }
    }
}

/// Reads one JSON value. The error is the place where it stopped making sense.
pub fn read(text: &[u8]) -> Result<Json, u32> {
    let mut r = Reader { b: text, i: if text.starts_with(&[0xEF, 0xBB, 0xBF]) { 3 } else { 0 } };
    let v = r.value(0)?;
    r.space();
    if r.i < text.len() {
        return Err(r.i as u32);
    }
    Ok(v)
}
struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}
impl Reader<'_> {
    fn c(&self) -> u8 {
        self.b.get(self.i).copied().unwrap_or(0)
    }
    fn space(&mut self) {
        while matches!(self.c(), b' ' | b'\n' | b'\r' | b'\t') {
            self.i += 1;
        }
    }
    fn fail<T>(&self) -> Result<T, u32> {
        Err(self.i.min(self.b.len()) as u32)
    }
    fn value(&mut self, deep: u32) -> Result<Json, u32> {
        self.space();
        let start = self.i as u32;
        if deep > DEEPEST {
            return self.fail();
        }
        let value = match self.c() {
            b'{' => {
                self.i += 1;
                let mut l = Vec::new();
                self.space();
                if self.c() == b'}' {
                    self.i += 1;
                } else {
                    loop {
                        self.space();
                        let from = self.i as u32;
                        if self.c() != b'"' {
                            return self.fail();
                        }
                        let name = self.text()?;
                        let to = self.i as u32;
                        self.space();
                        if self.c() != b':' {
                            return self.fail();
                        }
                        self.i += 1;
                        l.push((name, (from, to), self.value(deep + 1)?));
                        if !self.next(b'}')? {
                            break;
                        }
                    }
                }
                Value::Object(l)
            }
            b'[' => {
                self.i += 1;
                let mut l = Vec::new();
                self.space();
                if self.c() == b']' {
                    self.i += 1;
                } else {
                    loop {
                        l.push(self.value(deep + 1)?);
                        if !self.next(b']')? {
                            break;
                        }
                    }
                }
                Value::List(l)
            }
            b'"' => Value::Text(self.text()?),
            b't' => self.word("true", Value::Bool(true))?,
            b'f' => self.word("false", Value::Bool(false))?,
            b'n' => self.word("null", Value::Null)?,
            b'-' | b'0'..=b'9' => {
                let from = self.i;
                while matches!(self.c(), b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E') {
                    self.i += 1;
                }
                match core::str::from_utf8(&self.b[from..self.i]).ok().and_then(|t| t.parse().ok()) {
                    Some(n) => Value::Number(n),
                    None => return Err(from as u32),
                }
            }
            _ => return self.fail(),
        };
        Ok(Json { value, start, end: self.i as u32 })
    }
    /// After a member: true for a comma, false for the closing bracket.
    fn next(&mut self, close: u8) -> Result<bool, u32> {
        self.space();
        let c = self.c();
        if c != b',' && c != close {
            return self.fail();
        }
        self.i += 1;
        Ok(c == b',')
    }
    fn word(&mut self, w: &str, v: Value) -> Result<Value, u32> {
        if !self.b[self.i..].starts_with(w.as_bytes()) {
            return self.fail();
        }
        self.i += w.len();
        Ok(v)
    }
    fn hex(&mut self) -> Result<u32, u32> {
        let h = self.b.get(self.i..self.i + 4).and_then(|h| core::str::from_utf8(h).ok());
        match h.and_then(|h| u32::from_str_radix(h, 16).ok()) {
            Some(n) => {
                self.i += 4;
                Ok(n)
            }
            None => self.fail(),
        }
    }
    fn text(&mut self) -> Result<Box<str>, u32> {
        self.i += 1;
        let mut out: Vec<u8> = Vec::new();
        loop {
            let from = self.i;
            while self.i < self.b.len() && !matches!(self.c(), b'"' | b'\\' | b'\n') {
                self.i += 1;
            }
            out.extend_from_slice(&self.b[from..self.i]);
            match self.c() {
                b'"' if self.i < self.b.len() => {
                    self.i += 1;
                    return Ok(String::from_utf8_lossy(&out).into_owned().into_boxed_str());
                }
                b'\\' => {
                    self.i += 1;
                    let c = self.c();
                    self.i += 1;
                    out.push(match c {
                        b'n' => b'\n',
                        b't' => b'\t',
                        b'r' => b'\r',
                        b'b' => 8,
                        b'f' => 12,
                        b'"' | b'\\' | b'/' => c,
                        b'u' => {
                            let mut n = self.hex()?;
                            if (0xD800..0xDC00).contains(&n) && self.b[self.i..].starts_with(b"\\u") {
                                self.i += 2;
                                n = 0x10000 + ((n - 0xD800) << 10) + (self.hex()?.wrapping_sub(0xDC00) & 0x3FF);
                            }
                            let sign = char::from_u32(n).unwrap_or('\u{FFFD}');
                            out.extend_from_slice(sign.encode_utf8(&mut [0; 4]).as_bytes());
                            continue;
                        }
                        _ => return self.fail(),
                    });
                }
                _ => return self.fail(),
            }
        }
    }
}

/// Writes JSON piece by piece: `w.open('{').key("a").text("b").close('}')`.
#[derive(Default)]
pub struct Writer {
    pub out: String,
    comma: bool,
}
impl Writer {
    fn before(&mut self) {
        if self.comma {
            self.out.push(',');
        }
        self.comma = true;
    }
    pub fn open(&mut self, bracket: char) -> &mut Self {
        self.before();
        self.out.push(bracket);
        self.comma = false;
        self
    }
    pub fn close(&mut self, bracket: char) -> &mut Self {
        self.out.push(bracket);
        self.comma = true;
        self
    }
    pub fn key(&mut self, k: &str) -> &mut Self {
        self.before();
        quote(k, &mut self.out);
        self.out.push(':');
        self.comma = false;
        self
    }
    pub fn text(&mut self, t: &str) -> &mut Self {
        self.before();
        quote(t, &mut self.out);
        self
    }
    pub fn number(&mut self, n: usize) -> &mut Self {
        self.before();
        self.out.push_str(&format!("{n}"));
        self
    }
    pub fn yes(&mut self, b: bool) -> &mut Self {
        self.before();
        self.out.push_str(if b { "true" } else { "false" });
        self
    }
    pub fn null(&mut self) -> &mut Self {
        self.before();
        self.out.push_str("null");
        self
    }
    pub fn texts<'a>(&mut self, l: impl IntoIterator<Item = &'a str>) -> &mut Self {
        self.open('[');
        for t in l {
            self.text(t);
        }
        self.close(']')
    }
}
/// A text in quotes. The signs `<`, U+2028 and U+2029 are written as numbers, so that the result may also stand in a page.
pub fn quote(t: &str, out: &mut String) {
    out.push('"');
    for c in t.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' || matches!(c, '<' | '\u{2028}' | '\u{2029}' | '\u{7f}') => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}
