//! Knowledge written by people: what replaces a name that is gone, and what changes without any trace in the lists.
//! The form of the two files stands in FACTS-FORM.md.
use crate::{
    json::{self, Json, Value},
    lists::Thing,
    version::Version,
    words::Lang,
};
use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    Set,
    Read,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// The same value under a new name.
    Rename(String),
    /// A new name, and for each old value (as it stands in the code) the new one.
    Value(String, Vec<(String, String)>),
    /// The same value as an argument of a block beside it: `cpu_options.core_count`.
    Into(String),
    /// The line has no effect any more.
    Remove,
    /// Another type takes over.
    Move(String),
    Say,
}
#[derive(Clone, Debug)]
pub struct Replacement {
    pub id: String,
    pub thing: Thing,
    pub name: String,
    pub path: String,
    /// None: both.
    pub how: Option<How>,
    pub todo: Do,
    pub to_since: Option<Version>,
    pub old_since: Option<Version>,
    pub gone_since: Option<Version>,
    /// The makers plan it for this version. `true`: the name stays, but means something else.
    pub planned: Option<(Version, bool)>,
    /// The provider takes it and does nothing with it, since this version.
    pub no_effect: Option<Version>,
    /// The lists do not mark this name as old, although it is.
    pub list_is_silent: bool,
    pub safe: bool,
    /// The patch writes this only where that name (the old or the new one) stands beside it, because alone it did nothing.
    pub with: String,
    pub text: [String; 2],
    pub source: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum When {
    Present,
    Missing,
    Equals(String),
    Read,
    Always,
    /// In `import { to = aws_x.y }`.
    Import,
}
#[derive(Clone, Debug)]
pub struct Hint {
    pub id: String,
    /// None: about no block in particular.
    pub thing: Option<Thing>,
    pub name: String,
    pub path: String,
    pub when: When,
    /// Where one of these paths is written, the hint does not count.
    pub unless: Vec<String>,
    /// The provider can refuse the code because of this.
    pub stops: bool,
    pub since: Version,
    pub text: [String; 2],
    pub source: String,
}
#[derive(Default)]
pub struct Facts {
    pub replacements: Vec<Replacement>,
    pub hints: Vec<Hint>,
    /// Versions that their makers took back, and the one to take instead.
    pub withdrawn: Vec<(Version, Version)>,
    /// Records that could not be used, with the reason.
    pub refused: Vec<String>,
}

fn both(j: &Json) -> [String; 2] {
    let en = j.text_at("text").to_string();
    let ar = j.text_at("text_ar");
    [en.clone(), if ar.is_empty() { en } else { ar.to_string() }]
}
pub fn in_lang(t: &[String; 2], lang: Lang) -> &str {
    &t[(lang == Lang::Ar) as usize]
}

impl Facts {
    /// Reads one of the two files, or a file with both parts.
    pub fn add(&mut self, text: &[u8]) -> Result<(), String> {
        let j = json::read(text).map_err(|at| format!("not JSON, byte {at}"))?;
        for (i, r) in j.get("replacements").map_or(&[][..], Json::items).iter().enumerate() {
            match replacement(r) {
                Ok(l) => self.replacements.extend(l),
                Err(why) => self.refused.push(format!("replacement {} ({}): {why}", i + 1, r.text_at("id"))),
            }
        }
        for w in j.get("withdrawn").map_or(&[][..], Json::items) {
            match (Version::read(w.text_at("version")), Version::read(w.text_at("take"))) {
                (Some(v), Some(take)) => self.withdrawn.push((v, take)),
                _ => self.refused.push(format!("withdrawn {}: no version", w.text_at("version"))),
            }
        }
        let hints = [j.get("hints"), j.get("later")];
        for (i, h) in hints.into_iter().flatten().flat_map(Json::items).enumerate() {
            match hint(h) {
                Ok(l) => self.hints.push(l),
                Err(why) => self.refused.push(format!("hint {} ({}): {why}", i + 1, h.text_at("id"))),
            }
        }
        Ok(())
    }
    pub fn replacement(&self, thing: Thing, name: &str, path: &str, how: How) -> Option<&Replacement> {
        self.replacements.iter().find(|r| r.thing == thing && r.name == name && r.path == path && r.how.is_none_or(|h| h == how))
    }
}
fn replacement(j: &Json) -> Result<Vec<Replacement>, String> {
    let thing = Thing::from_word(j.text_at("in")).ok_or("\"in\" is not known")?;
    let to = || match j.text_at("to") {
        "" => Err("\"to\" is missing"),
        t => Ok(t.to_string()),
    };
    let todo = match j.text_at("do") {
        "rename" => Do::Rename(to()?),
        "value" => {
            let l = j.get("values").map_or(&[][..], Json::members);
            Do::Value(to()?, l.iter().map(|(k, _, v)| (k.to_string(), v.text().unwrap_or("").to_string())).collect())
        }
        "into" => match to()? {
            // One block, one argument: deeper ones are not written yet.
            t if t.split('.').filter(|p| !p.is_empty()).count() == 2 && t.matches('.').count() == 1 => Do::Into(t),
            t => return Err(format!("\"to\" is not a block and an argument: {t}")),
        },
        "remove" => Do::Remove,
        "move" => Do::Move(to()?),
        "say" => Do::Say,
        x => return Err(format!("\"do\" is not known: {x}")),
    };
    let text = both(j);
    if text[0].is_empty() && todo == Do::Say {
        return Err("\"text\" is missing".into());
    }
    let how = match j.text_at("where") {
        "set" => Some(How::Set),
        "read" => Some(How::Read),
        "" | "both" => None,
        x => return Err(format!("\"where\" is not known: {x}")),
    };
    Ok(alloc::vec![Replacement {
        id: j.text_at("id").to_string(),
        thing,
        name: j.text_at("type").to_string(),
        path: j.text_at("path").to_string(),
        how,
        todo,
        to_since: Version::read(j.text_at("to_since")),
        old_since: Version::read(j.text_at("old_since")),
        gone_since: Version::read(j.text_at("gone_since")),
        planned: j.get("planned").and_then(|p| Some((Version::read(p.text_at("version"))?, p.text_at("what") == "other meaning"))),
        no_effect: if j.yes("no_effect") { Version::read(j.text_at("gone_since")) } else { None },
        list_is_silent: j.get("list_shows").is_some() && !j.yes("list_shows"),
        safe: j.yes("safe"),
        with: j.text_at("with").to_string(),
        text,
        source: j.text_at("source").to_string(),
    }])
}
fn hint(j: &Json) -> Result<Hint, String> {
    let thing = match j.text_at("in") {
        "all" => None,
        w => Some(Thing::from_word(w).ok_or("\"in\" is not known")?),
    };
    let when = match j.text_at("when") {
        "present" => When::Present,
        "missing" => When::Missing,
        "read" => When::Read,
        "always" | "" => When::Always,
        "import" => When::Import,
        "equals" => When::Equals(match j.get("equals").map(|e| &e.value) {
            Some(Value::Text(t)) => t.to_string(),
            Some(Value::Bool(b)) => b.to_string(),
            Some(Value::Number(n)) => n.to_string(),
            _ => return Err("\"equals\" is missing".into()),
        }),
        x => return Err(format!("\"when\" is not known: {x}")),
    };
    let text = both(j);
    if text[0].is_empty() {
        return Err("\"text\" is missing".into());
    }
    Ok(Hint {
        id: j.text_at("id").to_string(),
        thing,
        name: j.text_at("type").to_string(),
        path: j.text_at("path").to_string(),
        when,
        unless: j.get("unless").map_or(&[][..], Json::items).iter().filter_map(Json::text).map(String::from).collect(),
        stops: j.yes("stops"),
        since: Version::read(j.text_at("since")).ok_or("\"since\" is not a version")?,
        text,
        source: j.text_at("source").to_string(),
    })
}
