//! Writes answers: as JSON for programs and the page, as text for people, as notes beside the lines of a pull request
//! (GitHub), and as SARIF. All of them take their sentences from `words`.
use crate::{
    check::*,
    facts::{Do, How as Way},
    json::Writer,
    lists::Known,
    patch::{self, Patch},
    project::{Choice, How},
    syntax::Span,
    upgrade::*,
    version::Version,
    words::{self, Lang, Say},
};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    format,
    string::{String, ToString},
    vec::Vec,
};

pub const TOOL: &str = env!("CARGO_PKG_VERSION");

fn level_word(l: Level) -> &'static str {
    match l {
        Level::Breaks => "breaks",
        Level::Rule => "rule",
        Level::Old => "old",
        Level::Look => "look",
    }
}
/// The whole sentence of a finding, with everything that follows.
pub fn sentence(f: &Finding, lang: Lang) -> String {
    let mut t = words::say(&f.what, lang);
    for m in &f.more {
        t.push(' ');
        t.push_str(&words::say(m, lang));
    }
    t
}
/// `foo` and 1 more
fn members(l: &[String], most: usize, lang: Lang) -> String {
    let comma = if lang == Lang::Ar { "، " } else { ", " };
    let mut t = l.iter().take(most).cloned().collect::<Vec<_>>().join(comma);
    if l.len() > most {
        t.push_str(&match lang {
            Lang::En => format!(" and {} more", l.len() - most),
            Lang::Ar => format!(" و{} أخرى", l.len() - most),
        });
    }
    t
}
pub fn how_text(c: &Choice, lang: Lang) -> (Option<Version>, String) {
    let how = |h: &How| match h {
        How::Given => words::text("how_given", &[], lang),
        How::Lock(_) => words::text("how_lock", &[], lang),
        How::Rules(r) => words::text("how_rules", core::slice::from_ref(r), lang),
        How::Before(r) if r.is_empty() => words::text("how_before_any", &[], lang),
        How::Before(r) => words::text("how_before", core::slice::from_ref(r), lang),
        How::Newest => words::text("how_newest", &[], lang),
    };
    match c {
        Choice::Known(v, h) | Choice::NoList(v, h) => (Some(*v), how(h)),
        _ => (None, words::text("how_none", &[], lang)),
    }
}
/// The same for a step: where the code has arrived already, this has to be said.
fn root_text(r: &Root, lang: Lang) -> (Option<Version>, String) {
    let (v, how) = how_text(&r.from, lang);
    match r.to {
        Some(to) if r.arrived() && !matches!(r.from, Choice::Known(_, How::Given)) => {
            (v, words::text("how_arrived", &[to.0.to_string(), to.0.saturating_sub(1).to_string()], lang))
        }
        _ => (v, how),
    }
}
fn how_code(c: &Choice) -> &'static str {
    match c {
        Choice::Known(_, h) | Choice::NoList(_, h) => match h {
            How::Given => "given",
            How::Lock(_) => "lock",
            How::Rules(_) => "rules",
            How::Before(_) => "before",
            How::Newest => "newest",
        },
        _ => "none",
    }
}
/// One reason with everything that belongs to it.
struct Reason {
    code: &'static str,
    text: String,
    items: Vec<String>,
    names: usize,
    places: Vec<Span>,
}
fn reasons(skips: &[Skip], lang: Lang) -> Vec<Reason> {
    let mut l: BTreeMap<(&'static str, Vec<String>), Vec<&Skip>> = BTreeMap::new();
    for s in skips {
        l.entry((s.why, s.args.clone())).or_default().push(s);
    }
    let mut out: Vec<Reason> = l
        .into_iter()
        .map(|((code, args), l)| {
            let items: Vec<String> = l.iter().map(|s| s.item.clone()).filter(|i| !i.is_empty()).collect::<BTreeSet<_>>().into_iter().collect();
            // The members come first in the sentence, unless the reason is a fact about a version.
            let mut all = args;
            if !items.is_empty() {
                all.insert(0, members(&items, 6, lang));
            }
            let places = l.iter().filter_map(|s| s.span).collect::<BTreeSet<_>>().into_iter().collect();
            Reason { code, text: words::text(code, &all, lang), items, names: l.iter().map(|s| s.names).sum(), places }
        })
        .collect();
    out.sort_by(|a, b| b.names.cmp(&a.names).then(a.code.cmp(b.code)));
    out
}
/// The last sentence. It never says more than what was checked.
pub fn verdict(a: &Answer) -> Say {
    match (a.exit(false), a.names_skipped, a.skips.is_empty()) {
        (1, ..) if a.count(Level::Breaks) == 0 => Say::new("only_before", &[&a.before.len().to_string()]),
        (1, ..) => Say::new("breaks", &[&a.count(Level::Breaks).to_string()]),
        (2, ..) => Say::new("nothing", &[]),
        _ if a.unknown_names() > 0 => Say::new("unknown_names", &[&a.unknown_names().to_string()]),
        (_, 0, true) => Say::new("fine_all", &[]),
        _ => Say::new("fine", &[]),
    }
}
fn percent(a: &Answer) -> usize {
    let all = a.names + a.names_skipped;
    // Rounded down, so that 100 % means all of them.
    (a.names * 100).checked_div(all).unwrap_or(0)
}
fn checked_text(a: &Answer, lang: Lang) -> String {
    let n = thousands;
    words::text(
        if a.skips.iter().any(|s| matches!(s.why, "skip_broken" | "skip_file" | "skip_closed" | "skip_link" | "skip_many")) {
            "checked_part"
        } else {
            "checked"
        },
        &[n(a.names), n(a.names + a.names_skipped), n(percent(a)), n(a.files), n(a.lines)],
        lang,
    )
}

// ---- JSON ----

pub fn lists_json(room: &Room, w: &mut Writer) {
    let l = room.lists;
    let v = l.versions();
    w.key("lists").open('{');
    w.key("provider").text(&l.provider).key("count").number(v.len());
    w.key("oldest").text(&v.first().map_or(String::new(), |v| v.to_string())).key("newest").text(&v.last().map_or(String::new(), |v| v.to_string()));
    w.key("date").text(&l.date).key("source").text(&l.source).close('}');
}
fn place_json(room: &Room, s: Span, w: &mut Writer) {
    let f = &room.project.files[s.file as usize];
    let (a, b) = (f.place(s.start), f.place(s.end));
    w.key("file").text(&f.path).key("line").number(a.0).key("column").number(a.1).key("end_line").number(b.0).key("end_column").number(b.1);
}
/// The address of the block around a place: `aws_eip.nat`, `data.aws_region.here`, `module.net`.
fn block_around(room: &Room, s: Span) -> Option<String> {
    let modules = room.project.modules.iter().filter(|m| m.files.contains(&(s.file as usize)));
    let b = modules.flat_map(|m| &m.blocks).find(|b| b.span.file == s.file && b.span.start <= s.start && s.start < b.span.end)?;
    let mut l: Vec<&str> = b.labels.iter().map(|l| &*l.text).collect();
    if &*b.kind.text != "resource" {
        l.insert(0, &b.kind.text);
    }
    Some(words::clean(&l.join(".")))
}
/// Since when this is so. From the facts when they know it, because the lists may have gaps between two versions; else from the lists.
fn since(room: &Room, f: &Finding) -> Option<String> {
    let known = f.about.as_ref().and_then(|a| {
        if f.what.code.starts_with("hint") {
            return room.facts.hints.iter().find(|h| h.text[0] == f.what.args[0]).map(|h| h.since);
        }
        let r = room.facts.replacement(a.thing, &a.name, &a.path, if a.read { Way::Read } else { Way::Set })?;
        if f.level == Level::Breaks {
            r.gone_since
        } else {
            r.old_since
        }
    });
    let listed = || {
        // Only when no version is missing between the two lists; else it can have been earlier.
        f.more.iter().find_map(|m| match m.code {
            "gone_since" => m.args.get(1).cloned(),
            "gone_in" => m.args.first().cloned(),
            "required_since" if follows(Version::read(&m.args[0])?, Version::read(&m.args[1])?) => m.args.get(1).cloned(),
            _ => None,
        })
    };
    known.map(|v| v.to_string()).or_else(listed)
}
pub fn finding_json(room: &Room, f: &Finding, to: Option<(Version, &[Root])>, lang: Lang, w: &mut Writer) {
    w.open('{').key("level").text(level_word(f.level)).key("code").text(f.what.code);
    place_json(room, f.span, w);
    w.key("text").text(&words::say(&f.what, lang));
    w.key("more").open('[');
    f.more.iter().for_each(|m| {
        w.text(&words::say(m, lang));
    });
    // Which kind of sentence each one is: the page puts them in different places.
    w.close(']').key("more_codes").texts(f.more.iter().map(|m| m.code));
    let file = &room.project.files[f.span.file as usize];
    w.key("source_line").text(&file.line(file.place(f.span.start).0));
    if let Some(b) = block_around(room, f.span) {
        w.key("block").text(&b);
    }
    if let Some(v) = since(room, f) {
        w.key("since").text(&v);
    }
    if let Some(a) = &f.about {
        let dot = if a.path.is_empty() { "" } else { "." };
        w.key("name").text(&format!("{}{dot}{}", a.name, a.path)).key("in").text(a.thing.word());
        let way = if a.read { Way::Read } else { Way::Set };
        if let Some(r) = room.facts.replacement(a.thing, &a.name, &a.path, way) {
            w.key("read_more").text(&r.source);
            // What takes over, so that the page can write "vpc -> domain" without reading our sentences.
            let (way, to) = match &r.todo {
                Do::Rename(t) => ("rename", t.as_str()),
                Do::Value(t, _) => ("value", t.as_str()),
                Do::Into(t) => ("into", t.as_str()),
                Do::Move(t) => ("move", t.as_str()),
                Do::Remove => ("remove", ""),
                Do::Say => ("say", ""),
            };
            w.key("do").text(way).key("to").text(to);
            if let Some((v, _)) = r.planned.filter(|_| f.level == Level::Old) {
                w.key("planned").text(&v.to_string());
            }
        } else if let Some(h) = room.facts.hints.iter().find(|h| f.what.code.starts_with("hint") && h.text[0] == f.what.args[0]) {
            w.key("read_more").text(&h.source);
        }
    }
    if let (Some((to, roots)), true) = (to, f.about.is_some() || f.level == Level::Rule) {
        let can = patch::can_change(room, f, to);
        w.key("patch").yes(can);
        if can {
            w.key("patch_when").text(if patch::works_today(room, f, roots) { "now" } else { "update" });
        }
    }
    w.close('}');
}
pub fn answer_json(room: &Room, a: &Answer, what: &str, strict: bool, lang: Lang) -> String {
    let mut w = Writer::default();
    w.open('{').key("do").text(what).key("tool").text(TOOL);
    lists_json(room, &mut w);
    w.key("roots").open('[');
    for (r, t) in a.roots.iter().zip(room.tally(a)) {
        let (from, how) = root_text(r, lang);
        w.open('{').key("folder").text(&room.project.modules[r.module].dir);
        match from {
            Some(v) => w.key("version").text(&v.to_string()),
            None => w.key("version").null(),
        };
        w.key("how").text(&how).key("how_code").text(if r.arrived() { "arrived" } else { how_code(&r.from) });
        if let Some(to) = r.to {
            w.key("to").text(&to.to_string());
        }
        w.key("counts").open('{');
        for (n, c) in [
            ("breaks", t.breaks),
            ("rule", t.rule),
            ("old", t.old),
            ("look", t.look),
            ("wrong_before", t.before),
            ("names", t.names + t.skipped),
            ("names_checked", t.names),
        ] {
            w.key(n).number(c);
        }
        w.close('}');
        w.close('}');
    }
    w.close(']').key("added").texts(a.added.iter().map(|d| d.as_str()));
    let to = a.roots.first().and_then(|r| r.to);
    let patches = patches(room, a);
    let to = to.map(|to| (to, &a.roots[..]));
    w.key("counts").open('{');
    for (n, c) in [
        ("breaks", a.count(Level::Breaks)),
        ("rule", a.count(Level::Rule)),
        ("old", a.count(Level::Old)),
        ("look", a.count(Level::Look)),
        ("wrong_before", a.before.len()),
        ("patch", patches.0),
        ("patch_now", patches.1),
        ("patch_rules", patches.2),
        ("files", a.files),
        ("lines", a.lines),
        ("names", a.names + a.names_skipped),
        ("names_checked", a.names),
        ("percent", percent(a)),
    ] {
        w.key(n).number(c);
    }
    w.close('}');
    for (key, l) in [("places", &a.findings), ("wrong_before", &a.before)] {
        w.key(key).open('[');
        l.iter().for_each(|f| finding_json(room, f, to, lang, &mut w));
        w.close(']');
    }
    w.key("general").open('[');
    for g in &a.general {
        w.open('{').key("text").text(general_text(g, lang)).key("since").text(&g.since.to_string()).key("read_more").text(&g.source).close('}');
    }
    w.close(']').key("not_checked").open('[');
    for r in reasons(&a.skips, lang) {
        w.open('{').key("code").text(r.code).key("text").text(&r.text).key("names").number(r.names);
        w.key("items").texts(r.items.iter().map(|i| i.as_str())).key("places").open('[');
        for p in r.places.iter().take(50) {
            w.open('{');
            place_json(room, *p, &mut w);
            w.close('}');
        }
        w.close(']').close('}');
    }
    w.close(']');
    let v = verdict(a);
    w.key("verdict")
        .open('{')
        .key("code")
        .text(v.code)
        .key("text")
        .text(&words::say(&v, lang))
        .key("checked")
        .text(&checked_text(a, lang))
        .key("never")
        .text(&words::text("never", &[], lang))
        .close('}');
    w.key("exit").number(a.exit(strict) as usize).close('}');
    w.out
}
/// How many places the patch can change, how many of them already work with the version of today, and how many version rules it can open.
fn patches(room: &Room, a: &Answer) -> (usize, usize, usize) {
    let Some(to) = a.roots.first().and_then(|r| r.to) else { return (0, 0, 0) };
    let (rules, can): (Vec<&Finding>, Vec<_>) = a.findings.iter().filter(|f| patch::can_change(room, f, to)).partition(|f| f.level == Level::Rule);
    (can.len(), can.iter().filter(|f| patch::works_today(room, f, &a.roots)).count(), rules.len())
}
fn general_text(g: &General, lang: Lang) -> &str {
    let (en, ar) = g.text.split_once('\n').unwrap_or((&g.text, &g.text));
    if lang == Lang::Ar {
        ar
    } else {
        en
    }
}

// ---- text for people ----

fn title(l: Level) -> &'static str {
    match l {
        Level::Breaks => "BREAKS",
        Level::Rule => "RULE  ",
        Level::Old => "old   ",
        Level::Look => "look  ",
    }
}
fn many(n: usize, one: &str, more: &str) -> String {
    format!("{} {}", thousands(n), if n == 1 { one } else { more })
}
pub fn thousands(n: usize) -> String {
    let t = n.to_string();
    let mut out = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}
/// English only: for the command line, and for copying from the page. `all`: do not put equal places together. `call`: folders and options
/// that belong behind a command which this text proposes.
///
/// A terminal shows the end first, so the end is the answer: how many places break, and what to do next. Above it stand the places, the
/// broken ones last, and above these the rest.
pub fn answer_text(room: &Room, a: &Answer, all: bool, call: &str) -> String {
    let mut o = String::new();
    let up = a.roots.first().and_then(|r| r.to);
    let mut versions: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let given = a.roots.iter().any(|r| matches!(r.from, Choice::Known(_, How::Given) | Choice::NoList(_, How::Given)));
    for r in &a.roots {
        let (v, how) = root_text(r, Lang::En);
        let same = v.is_some() && v == up;
        let v = v.map_or("a version that is not known".to_string(), |v| v.to_string());
        let line = match up {
            _ if same => format!("AWS provider {v} ({how})"),
            Some(to) => format!("AWS provider {v} to {to} ({how})"),
            None => format!("AWS provider {v} ({how})"),
        };
        let dir = &room.project.modules[r.module].dir;
        versions.entry(line).or_default().push(if dir.is_empty() { ".".into() } else { dir.clone() });
    }
    o.push_str(&format!("{}, {}.\n", many(a.files, "file", "files"), many(a.lines, "line", "lines")));
    if versions.len() > 3 {
        // Many folders with rules of their own: only the versions count here.
        let mut short: BTreeMap<String, usize> = BTreeMap::new();
        for (v, dirs) in &versions {
            *short.entry(v.split(" (").next().unwrap_or(v).to_string()).or_default() += dirs.len();
        }
        short.iter().for_each(|(v, n)| o.push_str(&format!("{v}: {}\n", many(*n, "folder", "folders"))));
        if !given {
            o.push_str("The versions follow from the rules in the code; --version or --from sets another one.\n");
        }
    } else {
        let one = versions.len() == 1;
        for (v, dirs) in &versions {
            o.push_str(&if one { format!("{v}\n") } else { format!("{v}: {}\n", members(dirs, 4, Lang::En)) });
        }
    }
    if !a.added.is_empty() {
        o.push_str(&format!(
            "Read too, because this code calls them: {}\n",
            members(&a.added.iter().map(|d| words::clean(d)).collect::<Vec<_>>(), 8, Lang::En)
        ));
    }
    o.push('\n');
    let place = |s: Span| {
        let f = &room.project.files[s.file as usize];
        let (l, c) = f.place(s.start);
        format!("{}:{l}:{c}", words::clean(&f.path))
    };
    // What was not checked. What no list can show is always the last entry.
    o.push_str("Not checked:\n");
    for r in reasons(&a.skips, Lang::En) {
        o.push_str(&if r.names > 0 {
            format!("  - {} ({})\n", r.text, many(r.names, "name", "names"))
        } else {
            format!("  - {}\n", r.text)
        });
    }
    o.push_str(&format!("  - {}\n\n", words::text("never", &[], Lang::En)));

    for g in &a.general {
        o.push_str(&format!("note    {}\n", general_text(g, Lang::En)));
    }
    // The same sentence at several places: once, with the places below. Of the broken ones none is left out.
    let list = |o: &mut String, level: Level| {
        let mut groups: Vec<(String, Vec<Span>)> = Vec::new();
        for f in a.findings.iter().filter(|f| f.level == level) {
            let t = sentence(f, Lang::En);
            match groups.iter_mut().find(|g| !all && g.0 == t) {
                Some(g) => g.1.push(f.span),
                None => groups.push((t, alloc::vec![f.span])),
            }
        }
        let most = if level == Level::Breaks { usize::MAX } else { 4 };
        for (t, l) in groups {
            if l.len() == 1 {
                o.push_str(&format!("{}  {}\n        {t}\n", title(level), place(l[0])));
            } else {
                o.push_str(&format!("{}  {}: {t}\n", title(level), many(l.len(), "place", "places")));
                l.iter().take(most).for_each(|s| o.push_str(&format!("        {}\n", place(*s))));
                if l.len() > most {
                    o.push_str(&format!("        and {} more (--all shows them)\n", l.len() - most));
                }
            }
        }
    };
    [Level::Look, Level::Old, Level::Rule].into_iter().for_each(|l| list(&mut o, l));
    if !a.before.is_empty() {
        o.push_str(&format!("{} wrong before this step and after it:\n", many(a.before.len(), "place is", "places are")));
        a.before.iter().take(if all { usize::MAX } else { 5 }).for_each(|f| o.push_str(&format!("        {}  {}\n", place(f.span), sentence(f, Lang::En))));
        if !all && a.before.len() > 5 {
            o.push_str(&format!("        and {} more (--all shows them)\n", a.before.len() - 5));
        }
    }
    list(&mut o, Level::Breaks);
    if !a.findings.is_empty() || !a.before.is_empty() || !a.general.is_empty() {
        o.push('\n');
    }
    if a.roots.len() > 1 {
        o.push_str(&folders_text(room, a));
    }
    o.push_str(&crossing(room, a));
    o.push_str(&checked_text(a, Lang::En));
    o.push_str("\n\n");
    let extra: Vec<String> = [
        (Level::Rule, "version rule to change", "version rules to change"),
        (Level::Old, "old name", "old names"),
        (Level::Look, "place to look at", "places to look at"),
    ]
    .iter()
    .filter(|x| a.count(x.0) > 0)
    .map(|x| many(a.count(x.0), x.1, x.2))
    .collect();
    o.push_str(&match (a.count(Level::Breaks), up) {
        (0, _) => words::say(&verdict(a), Lang::En),
        (n, Some(to)) => format!("{} in {to}.", many(n, "place breaks", "places break")),
        (n, None) => format!("{} wrong.", many(n, "place is", "places are")),
    });
    if !extra.is_empty() {
        o.push_str(&format!(" Also: {}.", extra.join(", ")));
    }
    o.push('\n');
    if let Some(to) = up {
        o.push_str(&next_steps(room, a, to, call));
    }
    o
}
/// What to do now, with the commands as they have to be typed.
fn next_steps(room: &Room, a: &Answer, to: Version, call: &str) -> String {
    let (n, now, rules) = patches(room, a);
    let files = |f: &Finding| &room.project.files[f.span.file as usize];
    let by_hand: Vec<&Finding> = [Level::Breaks, Level::Old, Level::Rule]
        .iter()
        .flat_map(|l| a.findings.iter().filter(move |f| f.level == *l))
        .chain(&a.before)
        .filter(|f| !patch::can_change(room, f, to) || a.before.contains(f))
        .collect();
    let mut rows: Vec<(String, String)> = Vec::new();
    let patch = format!("tfblink patch {to}{call}");
    if now > 0 {
        let today = if a.roots.windows(2).all(|r| how_text(&r[0].from, Lang::En).0 == how_text(&r[1].from, Lang::En).0) {
            a.roots.first().and_then(|r| how_text(&r.from, Lang::En).0).map_or("today".into(), |v| format!("with {v}"))
        } else {
            "today".into()
        };
        rows.push((patch.clone(), format!("{}, before the update: they work {today} too", many(now, "place", "places"))));
        if now == 1 {
            rows[0].1 = format!("1 place, before the update: it works {today} too");
        }
    }
    if n > now || rules > 0 {
        let rule = match rules {
            0 => String::new(),
            1 => "the version rule".into(),
            _ => format!("{rules} version rules"),
        };
        let names = if now > 0 && n > now { format!("all {n} places") } else { many(n, "place", "places") };
        let what = match (n > now, rules > 0) {
            (true, true) => format!("{names} and {rule}"),
            (true, false) => names,
            _ if now > 0 => format!("the same and {rule}"),
            _ => rule,
        };
        rows.push((format!("{patch} --with-update"), format!("{what}, together with the update")));
    }
    let shown = !rows.is_empty();
    if let Some(first) = by_hand.first() {
        let more = if by_hand.len() > 1 { format!(" and {} more", by_hand.len() - 1) } else { String::new() };
        let at = format!("{}:{}", words::clean(&files(first).path), files(first).place(first.span.start).0);
        rows.push(("by hand".into(), format!("{at}{more}")));
    }
    if rows.is_empty() {
        // Nothing to write. What no list can show is still open.
        let open = a.names > 0 && a.count(Level::Breaks) + a.before.len() == 0;
        return if open {
            format!("Next: update to {to}, then `tofu plan`. It shows what no list can.\n")
        } else {
            String::new()
        };
    }
    let width = rows.iter().map(|r| r.0.chars().count()).max().unwrap_or(0);
    let mut o = "Next:\n".to_string();
    if width <= 60 {
        rows.iter().for_each(|(what, why)| o.push_str(&format!("  {what}{}   {why}\n", " ".repeat(width - what.chars().count()))));
    } else {
        rows.iter().for_each(|(what, why)| o.push_str(&format!("  {what}\n      {why}\n")));
    }
    if shown {
        o.push_str("The patch is only shown; --write changes the files.\n");
    }
    o
}
/// All files in one line, as on the page: one sign for each, or for each folder when there are many files.
fn crossing(room: &Room, a: &Answer) -> String {
    let path = |f: u32| room.project.files[f as usize].path.as_str();
    let folder = |p: &str| p.rsplit_once('/').map_or("", |x| x.0).to_string();
    let files = room.own_files(a);
    // The worst sign wins. A line without a gap only where everything was checked.
    let all_open = a.skips.iter().any(|s| s.span.is_none() && s.names > 0);
    let mut worst: BTreeMap<u32, usize> = files.iter().map(|f| (*f, if all_open { 1 } else { 0 })).collect();
    let mut raise = |s: Span, n: usize| {
        if let Some(w) = worst.get_mut(&s.file) {
            *w = n.max(*w);
        }
    };
    a.skips.iter().filter_map(|s| s.span).for_each(|s| raise(s, 1));
    for f in a.findings.iter().chain(&a.before) {
        raise(f.span, [Level::Look, Level::Old, Level::Rule, Level::Breaks].iter().position(|l| *l == f.level).unwrap_or(0) + 2);
    }
    let (signs, what): (Vec<usize>, String) = if files.len() <= 60 {
        (files.iter().map(|f| worst[f]).collect(), many(files.len(), "file", "files"))
    } else {
        let mut folders: BTreeMap<String, usize> = BTreeMap::new();
        for f in &files {
            let w = folders.entry(folder(path(*f))).or_default();
            *w = worst[f].max(*w);
        }
        (folders.values().copied().collect(), many(folders.len(), "folder", "folders"))
    };
    if signs.len() < 2 || signs.len() > 60 {
        return String::new();
    }
    let key: Vec<String> = [(5, "breaks"), (4, "rule"), (3, "old"), (2, "look"), (1, "not checked")]
        .iter()
        .filter(|k| signs.contains(&k.0))
        .map(|k| format!("{} {}", SIGNS[k.0], k.1))
        .collect();
    let line: String = signs.iter().map(|s| SIGNS[*s]).collect();
    format!("{}\n", format!("{what}  {line}   {}", key.join("  ")).trim_end())
}
/// Nothing found, not checked, look, old, version rule, breaks: a wire that runs through, or what stops it.
pub const SIGNS: [&str; 6] = ["\u{2500}", "\u{b7}", "\u{25cb}", "\u{25c6}", "\u{253c}", "\u{256e}"];

/// One line for each folder: which of them can go today?
fn folders_text(room: &Room, a: &Answer) -> String {
    let rows: Vec<(String, String, Tally)> = a
        .roots
        .iter()
        .zip(room.tally(a))
        .map(|(r, t)| {
            let dir = &room.project.modules[r.module].dir;
            (if dir.is_empty() { ".".into() } else { words::clean(dir) }, how_text(&r.from, Lang::En).0.map_or("?".into(), |v| v.to_string()), t)
        })
        .collect();
    let width = rows.iter().map(|r| r.0.chars().count()).max().unwrap_or(0).max(6);
    let before = rows.iter().any(|r| r.2.before > 0);
    let line = |name: &str, version: &str, n: [&str; 6]| {
        let wrong = if before { format!("{:>7}", n[1]) } else { String::new() };
        format!(
            "{name}{}  {version:<8}{:>7}{wrong}{:>6}{:>6}{:>6}{:>13}\n",
            " ".repeat(width.saturating_sub(name.chars().count())),
            n[0],
            n[2],
            n[3],
            n[4],
            n[5]
        )
    };
    let mut o = line("Folder", "today", ["breaks", "wrong", "rule", "old", "look", "not checked"]);
    for (dir, v, t) in &rows {
        let n = [t.breaks, t.before, t.rule, t.old, t.look, t.skipped].map(thousands);
        o.push_str(&line(dir, v, [&n[0], &n[1], &n[2], &n[3], &n[4], &n[5]]));
    }
    let free = rows.iter().filter(|r| r.2.breaks + r.2.before == 0 && r.2.names > 0).count();
    o.push_str(&format!("In {free} of {} nothing was found that breaks.\n\n", many(rows.len(), "folder", "folders")));
    o
}

// ---- GitHub ----

fn plain(t: &str) -> String {
    t.replace('%', "%25").replace('\r', "%0D").replace('\n', "%0A")
}
/// Workflow commands: GitHub shows them beside the lines of the pull request. It takes only 10 errors and 10 warnings of one
/// step, so the most important ones come first and the last line says how many there are.
pub fn answer_github(room: &Room, a: &Answer) -> String {
    let mut o = String::new();
    let (breaks, rest): (Vec<Finding>, Vec<Finding>) = a.findings_by_weight().into_iter().partition(|f| f.level == Level::Breaks);
    // Places that were wrong before make the run red too, so they have to be seen beside their lines.
    let all = breaks.iter().map(|f| (f, false)).chain(a.before.iter().map(|f| (f, true))).chain(rest.iter().map(|f| (f, false)));
    for (f, before) in all {
        let word = match f.level {
            Level::Breaks => "error",
            Level::Rule | Level::Old => "warning",
            Level::Look => "notice",
        };
        let file = &room.project.files[f.span.file as usize];
        let ((l, c), (el, ec)) = (file.place(f.span.start), file.place(f.span.end));
        let path = plain(&file.path).replace(':', "%3A").replace(',', "%2C");
        let columns = if el == l { format!(",col={c},endColumn={ec}") } else { String::new() };
        let head = match f.level {
            _ if before => "Wrong already",
            Level::Breaks => "Breaks",
            Level::Rule => "Version rule",
            Level::Old => "Deprecated",
            Level::Look => "Please look",
        };
        o.push_str(&format!("::{word} file={path},line={l},endLine={el}{columns},title={head}::{}\n", plain(&sentence(f, Lang::En))));
    }
    let text = format!("{} {}", words::say(&verdict(a), Lang::En), checked_text(a, Lang::En));
    o.push_str(&format!("::notice title=tfblink::{}\n", plain(&text)));
    o
}
/// A short report for the comment under a pull request or for the summary of a run: Markdown.
pub fn answer_markdown(room: &Room, a: &Answer) -> String {
    let to = a.roots.iter().find_map(|r| r.to);
    let mut from: Vec<String> = a.roots.iter().filter_map(|r| how_text(&r.from, Lang::En).0).collect::<BTreeSet<_>>().iter().map(|v| v.to_string()).collect();
    if from.len() > 3 {
        from = alloc::vec![from[0].clone(), "...".into(), from[from.len() - 1].clone()];
    }
    let step = match to {
        Some(to) if from.len() != 1 || from[0] != to.to_string() => format!("AWS provider {} to {to}", from.join(", ")),
        _ => format!("AWS provider {}", from.join(", ")),
    };
    // The same words as on the page: never "yes", "good" or "safe", and how much was checked stands directly below.
    let at = to.map_or(String::new(), |to| format!(" in {to}"));
    let head = match (a.exit(false), a.count(Level::Breaks)) {
        (2, _) => "Nothing could be checked".to_string(),
        (_, 0) if !a.before.is_empty() => format!("Wrong already today. Nothing else we could check breaks{at}"),
        (_, 0) => format!("Nothing we could check breaks{at}"),
        (_, n) => format!("{}{at}", many(n, "place breaks", "places break")),
    };
    let mut o = format!("### {head}\n\n{step}. {}\n", checked_text(a, Lang::En));
    let unknown = a.unknown_names();
    if unknown > 0 {
        // Never "nothing breaks" below a heading that says how many places break.
        let code = if a.exit(false) == 1 { "unknown_also" } else { "unknown_names" };
        o.push_str(&format!("\n{}\n", words::text(code, &[unknown.to_string()], Lang::En)));
    }
    // Names from the code could hold signs that Markdown understands; between backticks they do not.
    let safe = |t: &str| {
        let sign = |(i, part): (usize, &str)| if i % 2 == 0 { part.replace('<', "&lt;").replace('@', "&#64;") } else { format!("`{part}`") };
        t.split('`').enumerate().map(sign).collect::<String>().replace('|', "\\|").replace('\n', " ")
    };
    let mut left = 40;
    let wrong: Vec<String> = a
        .before
        .iter()
        .take(10)
        .map(|f| {
            let file = &room.project.files[f.span.file as usize];
            format!("| `{}:{}` | {} |\n", words::clean(&file.path).replace('|', "\\|"), file.place(f.span.start).0, safe(&sentence(f, Lang::En)))
        })
        .collect();
    if !wrong.is_empty() {
        o.push_str(&format!("\n#### Wrong before and after: {}\n\n| Place | What |\n|---|---|\n{}", a.before.len(), wrong.concat()));
    }
    for (level, title) in [(Level::Breaks, "Breaks"), (Level::Rule, "Version rules to change"), (Level::Look, "Please look"), (Level::Old, "Deprecated")] {
        let l: Vec<&Finding> = a.findings.iter().filter(|f| f.level == level).collect();
        if l.is_empty() {
            continue;
        }
        let fold = level == Level::Old;
        o.push_str(&if fold {
            format!("\n<details><summary>{title}: {}</summary>\n\n", l.len())
        } else {
            format!("\n#### {title}: {}\n\n", l.len())
        });
        o.push_str("| Place | What |\n|---|---|\n");
        let show = l.len().min(left);
        for f in &l[..show] {
            let file = &room.project.files[f.span.file as usize];
            o.push_str(&format!("| `{}:{}` | {} |\n", words::clean(&file.path).replace('|', "\\|"), file.place(f.span.start).0, safe(&sentence(f, Lang::En))));
        }
        left -= show;
        if show < l.len() {
            o.push_str(&format!("\n... and {} more.\n", l.len() - show));
        }
        if fold {
            o.push_str("\n</details>\n");
        }
    }
    for g in &a.general {
        o.push_str(&format!("\n{}\n", safe(general_text(g, Lang::En))));
    }
    let l = reasons(&a.skips, Lang::En);
    if !l.is_empty() {
        o.push_str("\n<details><summary>What was not checked</summary>\n\n");
        l.iter().for_each(|r| o.push_str(&format!("- {}\n", safe(&r.text))));
        o.push_str(&format!("- {}\n\n</details>\n", safe(&words::text("never", &[], Lang::En))));
    }
    o
}
impl Answer {
    fn findings_by_weight(&self) -> Vec<Finding> {
        let mut l = self.findings.clone();
        l.sort_by_key(|f| f.level);
        l
    }
}
/// SARIF 2.1.0, for the page "Security" of a project and for editors.
pub fn answer_sarif(room: &Room, a: &Answer) -> String {
    let mut w = Writer::default();
    w.open('{').key("version").text("2.1.0").key("$schema").text("https://json.schemastore.org/sarif-2.1.0.json").key("runs").open('[').open('{');
    w.key("tool").open('{').key("driver").open('{').key("name").text("tfblink").key("version").text(TOOL).key("rules").open('[');
    let codes: BTreeSet<&str> = a.findings.iter().map(|f| f.what.code).collect();
    for c in codes {
        w.open('{').key("id").text(c).close('}');
    }
    w.close(']').close('}').close('}').key("columnKind").text("unicodeCodePoints").key("results").open('[');
    for f in &a.findings {
        let file = &room.project.files[f.span.file as usize];
        let ((l, c), (el, ec)) = (file.place(f.span.start), file.place(f.span.end));
        let level = match f.level {
            Level::Breaks => "error",
            Level::Rule | Level::Old => "warning",
            Level::Look => "note",
        };
        w.open('{').key("ruleId").text(f.what.code).key("level").text(level).key("message").open('{').key("text").text(&sentence(f, Lang::En)).close('}');
        w.key("locations")
            .open('[')
            .open('{')
            .key("physicalLocation")
            .open('{')
            .key("artifactLocation")
            .open('{')
            .key("uri")
            .text(&address(&file.path))
            .close('}');
        w.key("region").open('{').key("startLine").number(l).key("startColumn").number(c).key("endLine").number(el).key("endColumn").number(ec);
        w.close('}').close('}').close('}').close(']').close('}');
    }
    w.close(']').close('}').close(']').close('}');
    w.out
}
/// A path as part of an address.
fn address(p: &str) -> String {
    let mut o = String::new();
    for b in p.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-' | b'~') {
            o.push(b as char)
        } else {
            o.push_str(&format!("%{b:02X}"))
        }
    }
    o
}

// ---- the other questions ----

pub fn range_json(room: &Room, r: &Range, lang: Lang) -> String {
    let mut w = Writer::default();
    w.open('{').key("do").text("range").key("tool").text(TOOL);
    lists_json(room, &mut w);
    w.key("start").text(&r.start.to_string());
    w.key("how").text(&r.roots.first().map_or(String::new(), |x| how_text(&x.from, lang).1));
    w.key("highest").text(&r.highest.to_string()).key("highest_is_newest").yes(r.highest == r.newest);
    w.key("lowest").text(&r.lowest.to_string()).key("lowest_is_oldest").yes(r.lowest == r.oldest);
    w.key("wrong_now")
        .number(r.now.count(Level::Breaks))
        .key("sure")
        .yes(r.unsure.is_empty())
        .key("unsure")
        .texts(r.unsure.iter().map(|t| t.trim_matches('`')));
    if !r.unsure.is_empty() {
        w.key("unsure_text").text(&words::text("range_unsure", &[members(&r.unsure, 6, lang)], lang));
    }
    for (key, x) in [("next", &r.next), ("before", &r.before)] {
        w.key(key);
        match x {
            None => {
                w.null();
            }
            Some((v, a)) => {
                w.open('{').key("version").text(&v.to_string()).key("places").open('[');
                a.findings.iter().for_each(|f| finding_json(room, f, None, lang, &mut w));
                w.close(']').close('}');
            }
        }
    }
    w.key("open_rules").open('[');
    r.open_rules.iter().for_each(|f| finding_json(room, f, None, lang, &mut w));
    w.close(']').key("not_checked").open('[');
    for x in reasons(&r.now.skips, lang) {
        w.open('{').key("code").text(x.code).key("text").text(&x.text).key("names").number(x.names).close('}');
    }
    w.close(']')
        .key("names")
        .number(r.now.names + r.now.names_skipped)
        .key("names_checked")
        .number(r.now.names)
        .key("percent")
        .number(percent(&r.now))
        .close('}');
    w.out
}
/// As above: the answer stands at the end.
pub fn range_text(room: &Room, r: &Range) -> String {
    let mut o = String::from("Not checked:\n");
    let place = |f: &Finding| {
        let file = &room.project.files[f.span.file as usize];
        format!("        {}:{}  {}\n", words::clean(&file.path), file.place(f.span.start).0, sentence(f, Lang::En))
    };
    for x in reasons(&r.now.skips, Lang::En) {
        o.push_str(&format!("  - {}\n", x.text));
    }
    o.push_str("  - New default values and new meanings are not in the lists. For these, see: tfblink upgrade\n");
    if let Some((v, a)) = &r.before {
        o.push_str(&format!("\nUp to {v}, {}:\n", many(a.findings.len(), "place does not fit", "places do not fit")));
        a.findings.iter().take(10).for_each(|f| o.push_str(&place(f)));
    }
    if let Some((v, a)) = &r.next {
        o.push_str(&format!("\nFrom {v} on, {}:\n", many(a.findings.len(), "place breaks", "places break")));
        a.findings.iter().take(10).for_each(|f| o.push_str(&place(f)));
    }
    if !r.unsure.is_empty() {
        o.push_str(&format!("\n{}\n", words::text("range_unsure", &[members(&r.unsure, 6, Lang::En)], Lang::En)));
    }
    let wrong = r.now.count(Level::Breaks);
    if wrong > 0 {
        o.push_str(&format!("\nNot counted: {} already wrong with {}. See: tfblink check\n", many(wrong, "place is", "places are"), r.start));
    }
    if !r.open_rules.is_empty() {
        o.push('\n');
        r.open_rules.iter().take(10).for_each(|f| o.push_str(place(f).trim_start()));
    }
    o.push_str(&format!("\n{}\n\n", checked_text(&r.now, Lang::En)));
    let ends = match (&r.before, &r.next) {
        (None, None) => " These are the oldest and the newest version in the lists.",
        (None, _) => " Nothing older is in the lists.",
        (_, None) => " Nothing newer is in the lists.",
        _ => "",
    };
    o.push_str(&if r.unsure.is_empty() {
        format!("This code fits the AWS provider {} to {} without a change.{ends}\n", r.lowest, r.highest)
    } else {
        format!("Nothing was found that breaks from {} to {}, but this is not sure.{ends}\n", r.lowest, r.highest)
    });
    o
}

pub fn history_json(room: &Room, thing: &str, name: &str, l: &[Event], lang: Lang) -> String {
    let mut w = Writer::default();
    w.open('{').key("do").text("history").key("tool").text(TOOL);
    lists_json(room, &mut w);
    w.key("in").text(thing).key("name").text(name).key("events").open('[');
    for e in l {
        w.open('{').key("version").text(&e.version.to_string()).key("what").text(e.what).key("path").text(&e.path).key("kind").text(&e.kind);
        w.key("text").text(&words::text(&format!("event_{}", e.what), &[], lang)).close('}');
    }
    // What the lists know in each version, so that nobody takes a gap for "nothing changed".
    w.close(']').key("versions").open('[');
    let t = crate::lists::Thing::from_word(thing).unwrap_or(crate::lists::Thing::Resource);
    for (i, v) in room.lists.versions().iter().enumerate() {
        let known = match room.lists.known(t, name, i) {
            Known::Shape(_) => "whole",
            Known::NameOnly => "name",
            Known::No => "no",
            Known::Unsure => "unsure",
        };
        w.open('{').key("version").text(&v.to_string()).key("known").text(known).close('}');
    }
    w.close(']').key("names").number(size(room.lists, t, name)).close('}');
    w.out
}
pub fn history_text(thing: &str, name: &str, l: &[Event], gaps: bool) -> String {
    let mut o = format!("{thing} {name}\n");
    let mut last = None;
    // Some types hold the same block in hundreds of places (`aws_wafv2_web_acl`). The same change of the same name stands there once, with its shortest path.
    let end = |e: &Event| e.path.rsplit('.').next().unwrap_or("").to_string();
    let mut same: BTreeMap<_, Vec<&Event>> = BTreeMap::new();
    for e in l {
        same.entry((e.version, e.what, &e.kind, end(e))).or_default().push(e);
    }
    for e in l {
        let all = &same[&(e.version, e.what, &e.kind, end(e))];
        let many = all.len() > 3;
        if many && all.iter().min_by_key(|x| x.path.len()).is_some_and(|x| x.path != e.path) {
            continue;
        }
        let v = if last == Some(e.version) { String::new() } else { e.version.to_string() };
        last = Some(e.version);
        let kind = if e.kind.is_empty() { String::new() } else { format!("  ({})", short(&e.kind)) };
        let path = if e.path.is_empty() { name } else { &e.path };
        let more = if many { format!("  and in {} more blocks", all.len() - 1) } else { String::new() };
        o.push_str(&format!("{v:<10}{path} {}{kind}{more}\n", words::text(&format!("event_{}", e.what), &[], Lang::En)));
    }
    if gaps {
        o.push_str("\nSome versions are missing in these lists. A change stands at the next version that they have, so it can really be earlier.\n");
    }
    o
}
fn short(t: &str) -> String {
    if t.chars().count() > 70 {
        format!("{} ...", t.chars().take(66).collect::<String>())
    } else {
        t.to_string()
    }
}

pub fn patch_json(room: &Room, p: &Patch, to: Version, lang: Lang) -> String {
    let mut w = Writer::default();
    let from = p.from.map_or(String::new(), |v| v.to_string());
    w.open('{').key("do").text("patch").key("tool").text(TOOL).key("from").text(&from).key("to").text(&to.to_string());
    // Names and rules are counted apart: "6 of 8 places" means names.
    let (names, now) = (p.done.len() - p.rules, p.now.min(p.done.len() - p.rules));
    w.key("changed").number(names).key("changed_now").number(now).key("changed_rules").number(p.rules).key("files").open('[');
    for f in &p.files {
        w.open('{').key("file").text(&f.path).key("text").text(&String::from_utf8_lossy(&f.new)).close('}');
    }
    w.close(']');
    // Lines before the first `---` are read by nobody but people: Git and `patch` skip them.
    let late = names - now;
    let rules = if p.rules == 1 { "the version rule".to_string() } else { format!("{} version rules", p.rules) };
    let mut diff = String::new();
    if late > 0 {
        let today = if from.is_empty() { "the version of today".to_string() } else { from };
        let (of, verb) = match (names, p.rules) {
            (1, 0) => ("The change in this patch".to_string(), "works"),
            (1, _) => (format!("The change in this patch and {rules}"), "work"),
            (_, 0) => (format!("{late} of the {names} changes in this patch"), "work"),
            _ => (format!("{late} of the {names} changes in this patch and {rules}"), "work"),
        };
        diff = format!("# {of} {verb} only together with version {to} of the AWS provider, not with {today}.\n");
    } else if p.rules > 0 {
        let rules = rules.replacen("the ", "", 1);
        let (rules, verb) = if p.rules == 1 { (format!("The {rules}"), "belongs") } else { (format!("The {rules}"), "belong") };
        diff = format!("# {rules} in this patch {verb} to the update to version {to} of the AWS provider.\n");
    }
    w.key("diff").text(&(diff + &patch::diff(&p.files)));
    for (key, l) in [("done", &p.done), ("later", &p.later), ("left", &p.left)] {
        w.key(key).open('[');
        l.iter().for_each(|f| finding_json(room, f, None, lang, &mut w));
        w.close(']');
    }
    w.key("exit").number(p.later.iter().chain(&p.left).any(|f| f.level == Level::Breaks) as usize).close('}');
    w.out
}
