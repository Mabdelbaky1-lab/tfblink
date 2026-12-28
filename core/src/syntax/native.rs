//! Reads `.tf` and `.tofu` text.
use super::*;
use alloc::{boxed::Box, string::String, vec, vec::Vec};

type Read<T> = Result<T, Broken>;

/// Reads a whole file. What stood before a fault is kept.
pub fn read_native(text: &[u8], file: u32) -> (Body, Option<Broken>) {
    let mut p = Reader::new(text, file);
    if text.starts_with(&[0xEF, 0xBB, 0xBF]) {
        p.i = 3;
    } else if text.starts_with(&[0xFF, 0xFE]) || text.starts_with(&[0xFE, 0xFF]) {
        return (Body::default(), Some(Broken { at: 0, fault: Fault::NotUtf8 }));
    }
    let mut body = Body::default();
    let broken = p.body(&mut body, None).err();
    (body, broken)
}

/// Reads one expression that stands alone, for example inside a JSON text. All places are given as `place`.
pub fn read_expr(text: &[u8], place: Span) -> Option<Expr> {
    let mut p = Reader::new(text, place.file);
    p.place = Some(place);
    let e = p.expr(true).ok()?;
    p.space(true);
    (p.i == text.len()).then_some(e)
}
/// Reads a text with inserted parts that was unpacked from JSON.
pub(super) fn read_template(text: &[u8], place: Span) -> Option<Vec<Part>> {
    let mut p = Reader::new(text, place.file);
    p.place = Some(place);
    let (parts, end) = p.template(&End::File).ok()?;
    (end.is_empty() && p.i == text.len()).then_some(parts)
}

/// Where a text with inserted parts ends.
enum End {
    Quote,
    /// A line with this word.
    Word(Vec<u8>),
    File,
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
    file: u32,
    deep: u32,
    place: Option<Span>,
}

fn name_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c >= 0x80
}
fn name_more(c: u8) -> bool {
    name_start(c) || c.is_ascii_digit() || c == b'-'
}
fn text_of(b: &[u8]) -> Box<str> {
    String::from_utf8_lossy(b).into_owned().into_boxed_str()
}

impl<'a> Reader<'a> {
    fn new(b: &'a [u8], file: u32) -> Self {
        Reader { b, i: 0, file, deep: 0, place: None }
    }
    fn c(&self) -> u8 {
        self.peek(0)
    }
    /// The byte `k` places further on; 0 after the end.
    fn peek(&self, k: usize) -> u8 {
        self.b.get(self.i + k).copied().unwrap_or(0)
    }
    fn over(&self) -> bool {
        self.i >= self.b.len()
    }
    fn span(&self, start: usize) -> Span {
        self.place.unwrap_or(Span { file: self.file, start: start as u32, end: self.i.min(self.b.len()) as u32 })
    }
    fn fail<T>(&self, fault: Fault) -> Read<T> {
        self.fail_at(self.i, fault)
    }
    fn fail_at<T>(&self, at: usize, fault: Fault) -> Read<T> {
        Err(Broken { at: at.min(self.b.len()) as u32, fault })
    }
    fn enter(&mut self) -> Read<()> {
        self.deep += 1;
        if self.deep > DEEPEST {
            return self.fail(Fault::TooDeep);
        }
        Ok(())
    }

    /// Skips spaces and comments, and line breaks where they have no meaning.
    fn space(&mut self, lines: bool) {
        loop {
            match self.c() {
                b' ' | b'\t' | b'\r' => self.i += 1,
                b'\n' if lines => self.i += 1,
                b'#' => self.skip_line(),
                b'/' if self.peek(1) == b'/' => self.skip_line(),
                b'/' if self.peek(1) == b'*' => {
                    let end = self.b[self.i + 2..].windows(2).position(|w| w == b"*/");
                    self.i = end.map_or(self.b.len(), |n| self.i + 2 + n + 2);
                }
                _ => return,
            }
        }
    }
    fn skip_line(&mut self) {
        while !self.over() && self.c() != b'\n' {
            self.i += 1;
        }
    }
    fn name(&mut self) -> Read<Name> {
        let start = self.i;
        if !name_start(self.c()) {
            return self.fail(Fault::NameExpected);
        }
        while name_more(self.c()) {
            self.i += 1;
        }
        Ok(Name { text: text_of(&self.b[start..self.i]), span: self.span(start) })
    }

    /// Arguments and blocks up to the closing bracket (`open`: where the bracket was opened) or to the end of the file.
    fn body(&mut self, out: &mut Body, open: Option<usize>) -> Read<()> {
        self.enter()?;
        loop {
            self.space(true);
            if self.over() {
                return match open {
                    None => Ok(()),
                    Some(at) => self.fail_at(at, Fault::BracketWithoutEnd(b'{')),
                };
            }
            if self.c() == b'}' {
                if open.is_none() {
                    return self.fail(Fault::WrongBracket);
                }
                self.i += 1;
                self.deep -= 1;
                return Ok(());
            }
            let start = self.i;
            let name = if self.c() == b'"' { self.quoted_name()? } else { self.name()? };
            self.space(false);
            if self.c() == b'=' && self.peek(1) != b'=' {
                self.i += 1;
                self.space(false);
                let value = self.expr(false)?;
                out.attrs.push(Attr { name, value });
            } else {
                let mut labels = Vec::new();
                while self.c() == b'"' || name_start(self.c()) {
                    labels.push(if self.c() == b'"' { self.quoted_name()? } else { self.name()? });
                    self.space(false);
                }
                if self.c() != b'{' {
                    return self.fail(Fault::EqualsOrBlockExpected);
                }
                let open = self.i;
                self.i += 1;
                let mut body = Body::default();
                let read = self.body(&mut body, Some(open));
                read?;
                out.blocks.push(Block { kind: name, labels, body, span: self.span(start) });
            }
            // Only the closing bracket or a new line may follow.
            self.space(false);
            if !self.over() && !matches!(self.c(), b'\n' | b'}') {
                return self.fail(Fault::NewLineExpected);
            }
        }
    }
    /// A label or a name in quotes. The place is the part between the quotes.
    fn quoted_name(&mut self) -> Read<Name> {
        let start = self.i;
        let e = self.quoted()?;
        let mut span = self.span(start);
        if self.place.is_none() {
            span.start += 1;
            span.end -= 1;
        }
        match e.kind {
            Kind::Text(text) => Ok(Name { text, span }),
            _ => self.fail_at(start, Fault::NameExpected),
        }
    }

    // ---- values ----

    /// `lines`: line breaks have no meaning here, because a bracket is open.
    fn expr(&mut self, lines: bool) -> Read<Expr> {
        self.enter()?;
        let start = self.i;
        let mut e = self.binary(0, lines)?;
        self.space(lines);
        if self.c() == b'?' {
            self.i += 1;
            self.space(true);
            let yes = self.expr(lines)?;
            self.space(true);
            if self.c() != b':' {
                return self.fail(Fault::ValueExpected);
            }
            self.i += 1;
            self.space(true);
            let no = self.expr(lines)?;
            e = Expr { kind: Kind::If(Box::new([e, yes, no])), span: self.span(start) };
        }
        self.deep -= 1;
        Ok(e)
    }
    /// The sign that stands here, its rank, and whether the result is yes/no.
    fn sign(&self) -> Option<(usize, u8, bool)> {
        Some(match (self.c(), self.peek(1)) {
            (b'|', b'|') => (2, 1, true),
            (b'&', b'&') => (2, 2, true),
            (b'=', b'=') | (b'!', b'=') => (2, 3, true),
            (b'<', b'=') | (b'>', b'=') => (2, 4, true),
            (b'<', b'<') => return None,
            (b'<' | b'>', _) => (1, 4, true),
            (b'+' | b'-', _) => (1, 5, false),
            (b'*' | b'/' | b'%', _) => (1, 6, false),
            _ => return None,
        })
    }
    fn binary(&mut self, rank: u8, lines: bool) -> Read<Expr> {
        let start = self.i;
        let mut left = self.unary(lines)?;
        loop {
            self.space(lines);
            let Some((length, own, logic)) = self.sign() else { return Ok(left) };
            if own <= rank {
                return Ok(left);
            }
            self.i += length;
            self.space(true);
            let right = self.binary(own, lines)?;
            let both = vec![left, right];
            left = Expr { kind: if logic { Kind::Logic(both) } else { Kind::Math(both) }, span: self.span(start) };
        }
    }
    fn unary(&mut self, lines: bool) -> Read<Expr> {
        let start = self.i;
        let c = self.c();
        if c == b'!' || c == b'-' {
            self.enter()?;
            self.i += 1;
            self.space(lines);
            let e = self.unary(lines)?;
            self.deep -= 1;
            let kind = match e.kind {
                Kind::Number(n) if c == b'-' => Kind::Number(-n),
                _ if c == b'-' => Kind::Math(vec![e]),
                _ => Kind::Logic(vec![e]),
            };
            return Ok(Expr { kind, span: self.span(start) });
        }
        let e = self.single(lines)?;
        let steps = self.steps(lines)?;
        if steps.is_empty() {
            return Ok(e);
        }
        Ok(Expr { kind: Kind::Steps(Box::new((e, steps))), span: self.span(start) })
    }
    fn single(&mut self, lines: bool) -> Read<Expr> {
        let start = self.i;
        let kind = match self.c() {
            b'"' => return self.quoted(),
            b'<' if self.peek(1) == b'<' => return self.heredoc(),
            b'0'..=b'9' => self.number()?,
            b'(' => {
                self.i += 1;
                self.space(true);
                let e = self.expr(true)?;
                self.space(true);
                self.close(b')', start)?;
                return Ok(Expr { kind: e.kind, span: self.span(start) });
            }
            b'[' => self.list()?,
            b'{' => self.object()?,
            c if name_start(c) => self.named(lines)?,
            _ => return self.fail(Fault::ValueExpected),
        };
        Ok(Expr { kind, span: self.span(start) })
    }
    fn close(&mut self, bracket: u8, open: usize) -> Read<()> {
        if self.over() {
            return self.fail_at(open, Fault::BracketWithoutEnd(self.b[open]));
        }
        if self.c() != bracket {
            return self.fail(if matches!(self.c(), b')' | b']' | b'}') { Fault::WrongBracket } else { Fault::CommaExpected });
        }
        self.i += 1;
        Ok(())
    }
    fn number(&mut self) -> Read<Kind> {
        let start = self.i;
        let digits = |p: &mut Self| {
            while p.c().is_ascii_digit() {
                p.i += 1;
            }
        };
        digits(self);
        if self.c() == b'.' && self.peek(1).is_ascii_digit() {
            self.i += 1;
            digits(self);
        }
        let sign = matches!(self.peek(1), b'+' | b'-') as usize;
        if matches!(self.c(), b'e' | b'E') && self.peek(1 + sign).is_ascii_digit() {
            self.i += 1 + sign;
            digits(self);
        }
        if name_start(self.c()) {
            return self.fail(Fault::ValueExpected);
        }
        let text = core::str::from_utf8(&self.b[start..self.i]).unwrap_or("0");
        Ok(Kind::Number(text.parse().unwrap_or(0.0)))
    }
    /// Is this word here, with a space after it? `for` can also be a name.
    fn word(&self, w: &str) -> bool {
        self.b[self.i.min(self.b.len())..].starts_with(w.as_bytes()) && !name_more(self.peek(w.len()))
    }
    fn starts_for(&self) -> bool {
        self.word("for") && {
            let mut k = 3;
            while matches!(self.peek(k), b' ' | b'\t' | b'\n' | b'\r') {
                k += 1;
            }
            name_start(self.peek(k))
        }
    }
    fn list(&mut self) -> Read<Kind> {
        let open = self.i;
        self.i += 1;
        self.space(true);
        if self.starts_for() {
            return self.for_expr(open, false);
        }
        let mut l = Vec::new();
        loop {
            self.space(true);
            if self.c() == b']' {
                self.i += 1;
                return Ok(Kind::List(l));
            }
            if self.over() {
                return self.fail_at(open, Fault::BracketWithoutEnd(b'['));
            }
            l.push(self.expr(true)?);
            self.space(true);
            if self.c() == b',' {
                self.i += 1;
            } else if self.c() != b']' {
                self.close(b']', open)?;
            }
        }
    }
    fn object(&mut self) -> Read<Kind> {
        let open = self.i;
        self.i += 1;
        self.space(true);
        if self.starts_for() {
            return self.for_expr(open, true);
        }
        let mut l = Vec::new();
        loop {
            self.space(true);
            if self.c() == b'}' {
                self.i += 1;
                return Ok(Kind::Object(l));
            }
            if self.over() {
                return self.fail_at(open, Fault::BracketWithoutEnd(b'{'));
            }
            let key = self.key()?;
            self.space(false);
            if !matches!(self.c(), b'=' | b':') {
                return self.fail(if self.over() { Fault::BracketWithoutEnd(b'{') } else { Fault::ValueExpected });
            }
            self.i += 1;
            self.space(false);
            let value = self.expr(false)?;
            l.push((key, value));
            self.space(false);
            match self.c() {
                b',' => self.i += 1,
                b'\n' | b'}' => {}
                _ => self.close(b'}', open)?,
            }
        }
    }
    fn key(&mut self) -> Read<Key> {
        let e = self.unary(false)?;
        Ok(match e.kind {
            Kind::Path(p) if p.steps.is_empty() => Key::Name(p.root),
            Kind::Text(text) => {
                // The place of a name in quotes is the part between them.
                let mut span = e.span;
                if self.place.is_none() && self.b.get(span.start as usize) == Some(&b'"') {
                    span.start += 1;
                    span.end -= 1;
                }
                Key::Name(Name { text, span })
            }
            Kind::Null => Key::Name(Name { text: "null".into(), span: e.span }),
            Kind::Bool(b) => Key::Name(Name { text: if b { "true" } else { "false" }.into(), span: e.span }),
            kind => Key::Computed(Expr { kind, span: e.span }),
        })
    }
    fn for_names(&mut self) -> Read<(Option<Name>, Name)> {
        self.i += 3;
        self.space(true);
        let first = self.name()?;
        self.space(true);
        let names = if self.c() == b',' {
            self.i += 1;
            self.space(true);
            let second = self.name()?;
            self.space(true);
            (Some(first), second)
        } else {
            (None, first)
        };
        if !self.word("in") {
            return self.fail(Fault::ValueExpected);
        }
        self.i += 2;
        self.space(true);
        Ok(names)
    }
    fn for_expr(&mut self, open: usize, object: bool) -> Read<Kind> {
        let (key, value) = self.for_names()?;
        let over = self.expr(true)?;
        self.space(true);
        if self.c() != b':' {
            return self.fail(Fault::ValueExpected);
        }
        self.i += 1;
        self.space(true);
        let mut result = vec![self.expr(true)?];
        self.space(true);
        if object {
            if (self.c(), self.peek(1)) != (b'=', b'>') {
                return self.fail(Fault::ValueExpected);
            }
            self.i += 2;
            self.space(true);
            result.push(self.expr(true)?);
            self.space(true);
            if self.b[self.i.min(self.b.len())..].starts_with(b"...") {
                self.i += 3;
                self.space(true);
            }
        }
        let filter = if self.word("if") {
            self.i += 2;
            self.space(true);
            Some(self.expr(true)?)
        } else {
            None
        };
        self.space(true);
        self.close(if object { b'}' } else { b']' }, open)?;
        Ok(Kind::For(Box::new(For { key, value, over, result, filter, object })))
    }
    /// `true`, `null`, a call, or a name with steps.
    fn named(&mut self, lines: bool) -> Read<Kind> {
        let start = self.i;
        let mut root = self.name()?;
        match &*root.text {
            "true" => return Ok(Kind::Bool(true)),
            "false" => return Ok(Kind::Bool(false)),
            "null" => return Ok(Kind::Null),
            _ => {}
        }
        while self.after_space(lines, |p| p.c() == b':' && p.peek(1) == b':') {
            self.i += 2;
            self.space(lines);
            let next = self.name()?;
            root = Name { text: [&*root.text, "::", &*next.text].concat().into(), span: self.span(start) };
        }
        if !self.after_space(lines, |p| p.c() == b'(') {
            return Ok(Kind::Path(Box::new(Path { root, steps: self.steps(lines)? })));
        }
        let open = self.i;
        self.i += 1;
        let mut args = Vec::new();
        loop {
            self.space(true);
            if self.c() == b')' {
                self.i += 1;
                return Ok(Kind::Call(Box::new(Call { name: root, args })));
            }
            if self.over() {
                return self.fail_at(open, Fault::BracketWithoutEnd(b'('));
            }
            args.push(self.expr(true)?);
            self.space(true);
            if self.b[self.i.min(self.b.len())..].starts_with(b"...") {
                self.i += 3;
                self.space(true);
                if self.c() != b')' {
                    self.close(b')', open)?;
                }
            } else if self.c() == b',' {
                self.i += 1;
            } else if self.c() != b')' {
                self.close(b')', open)?;
            }
        }
    }
    /// Spaces and comments never count between a name and what follows it, and line breaks do not count while a bracket is open
    /// (HCL, parser.go: it only asks for the next token). When something else follows, nothing is skipped.
    fn after_space(&mut self, lines: bool, follows: impl Fn(&Self) -> bool) -> bool {
        let start = self.i;
        self.space(lines);
        let yes = follows(self);
        if !yes {
            self.i = start;
        }
        yes
    }
    /// Does a step begin here? `...` is none.
    fn at_step(&self) -> bool {
        self.c() == b'[' || self.c() == b'.' && self.peek(1) != b'.'
    }
    fn steps(&mut self, lines: bool) -> Read<Vec<Step>> {
        let mut l = Vec::new();
        loop {
            if !self.after_space(lines, Self::at_step) {
                return Ok(l);
            }
            let start = self.i;
            self.i += 1;
            let kind = if self.b[start] == b'[' {
                self.space(true);
                let star = self.c() == b'*';
                let kind = if star {
                    self.i += 1;
                    StepKind::Star
                } else {
                    StepKind::Index(Box::new(self.expr(true)?))
                };
                self.space(true);
                self.close(b']', start)?;
                kind
            } else {
                // `x . name` is allowed too.
                self.space(lines);
                let first = self.i;
                match self.c() {
                    b'*' => {
                        self.i += 1;
                        StepKind::DotStar
                    }
                    c if c.is_ascii_digit() => {
                        while self.c().is_ascii_digit() {
                            self.i += 1;
                        }
                        let n = core::str::from_utf8(&self.b[first..self.i]).unwrap_or("0").parse().unwrap_or(0.0);
                        StepKind::DotIndex(Box::new(Expr { kind: Kind::Number(n), span: self.span(first) }))
                    }
                    c if name_start(c) => {
                        let n = self.name()?;
                        l.push(Step { kind: StepKind::Name(n.text), span: n.span });
                        continue;
                    }
                    _ => return self.fail(Fault::NameExpected),
                }
            };
            l.push(Step { kind, span: self.span(start) });
        }
    }

    // ---- texts ----

    fn quoted(&mut self) -> Read<Expr> {
        let start = self.i;
        self.i += 1;
        // The usual case first: nothing special before the closing quote.
        let mut k = self.i;
        while let Some(c) = self.b.get(k) {
            match c {
                b'"' => {
                    let text = text_of(&self.b[self.i..k]);
                    self.i = k + 1;
                    return Ok(Expr { kind: Kind::Text(text), span: self.span(start) });
                }
                b'\\' | b'$' | b'%' | b'\n' => break,
                _ => k += 1,
            }
        }
        let (parts, word) = self.template(&End::Quote).map_err(|e| match e.fault {
            Fault::TextWithoutEnd => Broken { at: start as u32, ..e },
            _ => e,
        })?;
        if !word.is_empty() {
            return self.fail(Fault::BadDirective);
        }
        let end = self.i;
        self.i += 1;
        let kind = if parts.iter().all(|p| matches!(p, Part::Text)) {
            Kind::Text(unescape(&self.b[start + 1..end]))
        } else {
            Kind::Template(parts)
        };
        Ok(Expr { kind, span: self.span(start) })
    }
    fn heredoc(&mut self) -> Read<Expr> {
        let start = self.i;
        self.i += 2;
        if self.c() == b'-' {
            self.i += 1;
        }
        let word = self.name()?;
        self.skip_line();
        let (parts, left) = self.template(&End::Word(word.text.as_bytes().to_vec())).map_err(|e| match e.fault {
            Fault::TextWithoutEnd => Broken { at: start as u32, fault: Fault::HeredocWithoutEnd },
            _ => e,
        })?;
        if !left.is_empty() {
            return self.fail(Fault::BadDirective);
        }
        Ok(Expr { kind: Kind::Template(parts), span: self.span(start) })
    }
    /// Text with `${...}` and `%{...}`. Gives back the word of the `%{...}` that ended it (`else`, `endif`, `endfor`), if there was one.
    fn template(&mut self, end: &End) -> Read<(Vec<Part>, &'static str)> {
        self.enter()?;
        let mut parts = Vec::new();
        let mut text = false;
        loop {
            if self.over() {
                if matches!(end, End::File) {
                    break;
                }
                return self.fail(Fault::TextWithoutEnd);
            }
            let c = self.c();
            match end {
                End::Quote if c == b'"' => break,
                End::Quote if c == b'\n' => return self.fail(Fault::LineBreakInText),
                End::Quote if c == b'\\' => {
                    self.i += 2;
                    text = true;
                    continue;
                }
                End::Word(w) if c == b'\n' => {
                    self.i += 1;
                    let line_end = self.b[self.i..].iter().position(|c| *c == b'\n').map_or(self.b.len(), |n| self.i + n);
                    let line = &self.b[self.i..line_end];
                    if line.trim_ascii() == &w[..] {
                        self.i += line.len() - line.trim_ascii_start().len() + w.len();
                        break;
                    }
                    text = true;
                    continue;
                }
                _ => {}
            }
            if (c == b'$' || c == b'%') && self.peek(1) == c && self.peek(2) == b'{' {
                self.i += 3;
                text = true;
            } else if (c == b'$' || c == b'%') && self.peek(1) == b'{' {
                if core::mem::take(&mut text) {
                    parts.push(Part::Text);
                }
                let open = self.i + 1;
                self.i += 2;
                if self.c() == b'~' {
                    self.i += 1;
                }
                self.space(true);
                if c == b'$' {
                    let e = self.expr(true)?;
                    self.part_end(open)?;
                    parts.push(Part::Value(e));
                } else if let Some(word) = self.directive(&mut parts, end, open)? {
                    self.deep -= 1;
                    return Ok((parts, word));
                }
            } else {
                self.i += 1;
                text = true;
            }
        }
        if text {
            parts.push(Part::Text);
        }
        self.deep -= 1;
        Ok((parts, ""))
    }
    fn part_end(&mut self, open: usize) -> Read<()> {
        self.space(true);
        if self.c() == b'~' {
            self.i += 1;
        }
        self.close(b'}', open)
    }
    fn directive(&mut self, parts: &mut Vec<Part>, end: &End, open: usize) -> Read<Option<&'static str>> {
        for w in ["else", "endif", "endfor"] {
            if self.word(w) {
                self.i += w.len();
                self.part_end(open)?;
                return Ok(Some(w));
            }
        }
        if self.word("if") {
            self.i += 2;
            self.space(true);
            let e = self.expr(true)?;
            self.part_end(open)?;
            let (yes, word) = self.template(end)?;
            let (no, word) = if word == "else" { self.template(end)? } else { (Vec::new(), word) };
            if word != "endif" {
                return self.fail_at(open, Fault::BadDirective);
            }
            parts.push(Part::If(e, yes, no));
        } else if self.word("for") {
            let (key, value) = self.for_names()?;
            let over = self.expr(true)?;
            self.part_end(open)?;
            let (body, word) = self.template(end)?;
            if word != "endfor" {
                return self.fail_at(open, Fault::BadDirective);
            }
            parts.push(Part::For(Box::new(PartFor { key, value, over, body })));
        } else {
            return self.fail(Fault::BadDirective);
        }
        Ok(None)
    }
}

fn unescape(b: &[u8]) -> Box<str> {
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let next = b.get(i + 1).copied().unwrap_or(0);
        if c == b'\\' {
            i += 2;
            let long = match next {
                b'u' => 4,
                b'U' => 8,
                _ => 0,
            };
            if long > 0 {
                let hex = b.get(i..i + long).and_then(|h| core::str::from_utf8(h).ok());
                let sign = hex.and_then(|h| u32::from_str_radix(h, 16).ok()).and_then(char::from_u32).unwrap_or('\u{FFFD}');
                out.extend_from_slice(sign.encode_utf8(&mut [0; 4]).as_bytes());
                i += long;
            } else {
                out.push(match next {
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    c => c,
                });
            }
        } else if (c == b'$' || c == b'%') && next == c && b.get(i + 2) == Some(&b'{') {
            out.extend_from_slice(&[c, b'{']);
            i += 3;
        } else {
            out.push(c);
            i += 1;
        }
    }
    text_of(&out)
}
