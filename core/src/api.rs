//! One question as JSON, one answer as JSON. The command line and the page both go through here, so both give the same answers.
//! The questions stand in ENGINE.md.
use crate::{
    facts::Facts,
    json::{self, Json, Writer},
    lists::{Known, Lists, Thing, THINGS},
    near::nearest,
    project::{role, File, Project, Target},
    report::*,
    unzip::{self, Entry},
    upgrade::*,
    version::{self, Version},
    words::Lang,
};
use alloc::{
    collections::BTreeSet,
    format,
    string::{String, ToString},
    vec::Vec,
};

/// Larger files are not read. The largest file with code in the public modules of the tests has 0.2 MB.
pub const LARGEST_FILE: usize = 4 << 20;
pub const LARGEST_SUM: usize = 256 << 20;

/// Everything that stays between two questions.
#[derive(Default)]
pub struct Session {
    lists: Option<Lists>,
    facts: Facts,
    waiting: Vec<File>,
    project: Project,
    /// Files that somebody gave us and that were not read, with the reason (a key of `words`).
    refused: Vec<(String, &'static str)>,
    /// Folders that were read only because another one calls them.
    added: BTreeSet<String>,
    bytes: usize,
    /// Something came that needs the project to be put together again.
    changed: bool,
}
type Said<T> = Result<T, (&'static str, String)>;

impl Session {
    pub fn set_lists(&mut self, bytes: &[u8]) -> Result<(), &'static str> {
        self.lists = Some(Lists::open(bytes)?);
        Ok(())
    }
    pub fn add_facts(&mut self, text: &[u8]) -> Result<(), String> {
        self.facts.add(text)
    }
    pub fn facts(&self) -> &Facts {
        &self.facts
    }
    pub fn lists(&self) -> Option<&Lists> {
        self.lists.as_ref()
    }
    pub fn project(&self) -> &Project {
        &self.project
    }
    pub fn clear(&mut self) {
        (self.waiting, self.project, self.refused, self.bytes) = (Vec::new(), Project::default(), Vec::new(), 0);
        self.added.clear();
    }
    /// A file or folder that could not be read. `why`: `large`, `closed` (cannot be opened), `link` (was not followed), `many`
    /// (too many files). It is named in every answer, and nothing is called missing in its folder.
    pub fn not_read(&mut self, path: &str, why: &str) {
        let why = match why {
            "closed" => "skip_closed",
            "link" => "skip_link",
            "many" => "skip_many",
            _ => "skip_file",
        };
        self.refused.push((path.replace('\\', "/"), why));
        self.changed = true;
    }
    /// Folders in the project that some module calls and that are not among the files.
    pub fn called_folders(&mut self) -> Vec<String> {
        self.read();
        let calls = self.project.modules.iter().flat_map(|m| m.calls.values());
        let l: BTreeSet<String> = calls.filter_map(|c| if let Target::Missing(d) = &c.1 { Some(d.clone()) } else { None }).collect();
        l.into_iter().collect()
    }
    /// The files of this folder come only because another one calls it. The patch does not change them.
    pub fn add_called(&mut self, folder: &str) {
        self.added.insert(folder.to_string());
        self.changed = true;
    }
    /// Takes a file when it is one that we read. Says whether it was taken.
    pub fn add_file(&mut self, path: &str, text: Vec<u8>) -> bool {
        if role(path).is_none() {
            return false;
        }
        if text.len() > LARGEST_FILE || self.bytes + text.len() > LARGEST_SUM {
            self.not_read(path, "large");
            return false;
        }
        self.bytes += text.len();
        self.waiting.push(File::new(path, text));
        true
    }
    /// Takes all files with code out of a .zip. None: this is not a .zip.
    pub fn add_zip(&mut self, bytes: &[u8]) -> Option<usize> {
        let l = unzip::unzip(bytes, LARGEST_SUM - self.bytes.min(LARGEST_SUM), &|p| role(p).is_some())?;
        // A .zip often holds one folder around everything. It is no part of the project, and a patch must not name it.
        let first = l.first().and_then(|x| x.0.split_once('/')).map(|x| format!("{}/", x.0));
        let around = first.filter(|f| l.iter().all(|x| x.0.starts_with(f.as_str()))).map_or(0, |f| f.len());
        let mut n = 0;
        for (path, e) in l {
            let path = path[around..].to_string();
            match e {
                Entry::File(text) => n += self.add_file(&path, text) as usize,
                Entry::NotRead => self.not_read(&path, "large"),
            }
        }
        Some(n)
    }
    /// Reads everything that was added since the last time.
    fn read(&mut self) {
        if !self.waiting.is_empty() || self.changed {
            self.changed = false;
            let mut all = core::mem::take(&mut self.project.files);
            // A file that comes again replaces the old one.
            all.retain(|f| !self.waiting.iter().any(|w| w.path == f.path));
            all.append(&mut self.waiting);
            let unread: Vec<&str> = self.refused.iter().map(|r| r.0.as_str()).collect();
            self.project = Project::with(all, &unread, &self.added);
        }
    }

    pub fn ask(&mut self, question: &str) -> String {
        self.read();
        let q = match json::read(question.as_bytes()) {
            Ok(q) => q,
            Err(_) => return error("question", "the question is not JSON"),
        };
        match self.answer(&q) {
            Ok(a) => a,
            Err((code, what)) => error(code, &what),
        }
    }
    fn answer(&self, q: &Json) -> Said<String> {
        let lists = self.lists.as_ref().ok_or(("no_lists", "the lists are missing".to_string()))?;
        let room = Room { project: &self.project, lists, facts: &self.facts };
        let lang = if q.text_at("lang") == "ar" { Lang::Ar } else { Lang::En };
        let strict = q.yes("strict");
        let form = q.text_at("form");
        let given = |key: &str| -> Said<Option<Version>> {
            match q.text_at(key) {
                "" => Ok(None),
                t => match version::find(t, lists.versions(), &self.facts.withdrawn).or_else(|| Version::read(t)) {
                    Some(v) => Ok(Some(v)),
                    None => Err(("version", format!("{t} is not a version"))),
                },
            }
        };
        let to = || -> Said<Version> {
            match q.text_at("to") {
                "" => Err(("version", "to which version?".to_string())),
                t => version::find(t, lists.versions(), &self.facts.withdrawn).ok_or_else(|| {
                    (
                        "version",
                        format!("version {t} is not in the lists ({})", version::span_text(lists.versions()[0], lists.versions()[lists.versions().len() - 1])),
                    )
                }),
            }
        };
        let with_code = || {
            if self.project.modules.is_empty() && !self.refused.is_empty() {
                let l: Vec<&str> = self.refused.iter().take(6).map(|r| r.0.as_str()).collect();
                Err(("not_read", format!("the files with code could not be read: {}", l.join(", "))))
            } else if self.project.modules.is_empty() {
                Err(("no_files", "no .tf or .tofu file was found".to_string()))
            } else {
                Ok(())
            }
        };
        let written = |a: &mut Answer, what: &str| -> Said<String> {
            a.added = self.added.iter().cloned().collect();
            a.skips.extend(self.refused.iter().map(|(p, why)| crate::check::Skip {
                why,
                args: Vec::new(),
                item: format!("`{}`", crate::words::clean(p)),
                span: None,
                names: 0,
            }));
            Ok(match form {
                "" | "json" => answer_json(&room, a, what, strict, lang),
                "text" => as_text(answer_text(&room, a, q.yes("all"), q.text_at("call")), a.exit(strict)),
                "github" => as_text(answer_github(&room, a), a.exit(strict)),
                "markdown" => as_text(answer_markdown(&room, a), a.exit(strict)),
                "sarif" => as_text(answer_sarif(&room, a), a.exit(strict)),
                x => return Err(("form", format!("the form {x} is not known"))),
            })
        };
        match q.text_at("do") {
            "check" => {
                with_code()?;
                written(&mut room.check(given("version")?), "check")
            }
            "upgrade" => {
                with_code()?;
                written(&mut room.upgrade(given("from")?, to()?), "upgrade")
            }
            "range" => {
                with_code()?;
                let r = room.range(given("version")?);
                Ok(if form == "text" { as_text(range_text(&room, &r), 0) } else { range_json(&room, &r, lang) })
            }
            "patch" => {
                with_code()?;
                let to = to()?;
                Ok(patch_json(&room, &room.patch(given("from")?, to, q.yes("with_update")), to, lang))
            }
            "history" => {
                let name = q.text_at("name");
                let (word, name) = name.split_once('.').filter(|x| Thing::from_word(x.0).is_some()).unwrap_or((q.text_at("in"), name));
                let has = |t: &Thing| !lists.changes(*t, name).is_empty();
                let thing = Thing::from_word(word).or_else(|| THINGS.into_iter().find(|t| has(t))).filter(has);
                let Some(thing) = thing else {
                    let v = lists.versions().len() - 1;
                    let near = nearest(name, THINGS.iter().flat_map(|t| lists.names(*t, v)));
                    return Err(("no_type", format!("{name} is not in the lists.{}", near.map_or(String::new(), |n| format!(" Did you mean {n}?")))));
                };
                let l = history(lists, thing, name);
                Ok(if form == "text" {
                    as_text(
                        history_text(thing.word(), name, &l, lists.versions().windows(2).any(|v| !crate::check::follows(v[0], v[1]) && v[1].0 == v[0].0)),
                        0,
                    )
                } else {
                    history_json(&room, thing.word(), name, &l, lang)
                })
            }
            "versions" => {
                let mut w = Writer::default();
                w.open('{').key("do").text("versions").key("tool").text(TOOL);
                lists_json(&room, &mut w);
                w.key("versions").open('[');
                for (i, v) in lists.versions().iter().enumerate() {
                    w.open('{').key("version").text(&v.to_string()).key("complete").yes(lists.is_complete(i)).key("types").number(lists.count(i)).close('}');
                }
                w.close(']').key("replacements").number(self.facts.replacements.len()).key("hints").number(self.facts.hints.len()).close('}');
                Ok(w.out)
            }
            // Which types the lists know in one version: with their whole content, and only by name.
            "types" => {
                let v = match given("version")? {
                    Some(v) => lists.number(v).ok_or(("version", format!("version {v} is not in the lists")))?,
                    None => lists.versions().len() - 1,
                };
                let (mut whole, mut named) = (Vec::new(), Vec::new());
                for t in [Thing::Resource, Thing::Data, Thing::Ephemeral] {
                    let before = if t == Thing::Resource { String::new() } else { format!("{}.", t.word()) };
                    for n in lists.names(t, v) {
                        let l = if matches!(lists.known(t, n, v), Known::Shape(_)) { &mut whole } else { &mut named };
                        l.push(format!("{before}{n}"));
                    }
                }
                let mut w = Writer::default();
                w.open('{').key("do").text("types").key("version").text(&lists.versions()[v].to_string()).key("complete").yes(lists.is_complete(v));
                w.key("whole").texts(whole.iter().map(|n| n.as_str())).key("named").texts(named.iter().map(|n| n.as_str())).close('}');
                Ok(w.out)
            }
            // What was read: before a question, so that the page can show it.
            "files" => {
                let mut w = Writer::default();
                w.open('{')
                    .key("do")
                    .text("files")
                    .key("files")
                    .number(self.project.files.len())
                    .key("folders")
                    .number(self.project.modules.iter().filter(|m| !m.foreign).count());
                // The files with code of our own, in the order of their names: the picture on the page shows one line for each.
                let own = self.project.modules.iter().filter(|m| !m.foreign).flat_map(|m| &m.files);
                let mut paths: Vec<&str> = own.map(|f| self.project.files[*f].path.as_str()).collect();
                paths.sort_unstable();
                w.key("paths").texts(paths);
                w.key("not_read").texts(self.refused.iter().map(|p| p.0.as_str())).key("roots").open('[');
                for r in room.check_roots() {
                    let (v, how) = how_text(&r.from, lang);
                    w.open('{')
                        .key("folder")
                        .text(&self.project.modules[r.module].dir)
                        .key("version")
                        .text(&v.map_or(String::new(), |v| v.to_string()))
                        .key("how")
                        .text(&how)
                        .close('}');
                }
                w.close(']').close('}');
                Ok(w.out)
            }
            x => Err(("question", format!("the question {x} is not known"))),
        }
    }
}
fn error(code: &str, what: &str) -> String {
    let mut w = Writer::default();
    w.open('{').key("error").open('{').key("code").text(code).key("text").text(what).close('}').key("exit").number(2).close('}');
    w.out
}
fn as_text(t: String, exit: i32) -> String {
    let mut w = Writer::default();
    w.open('{').key("text").text(&t).key("exit").number(exit as usize).close('}');
    w.out
}
