//! `range` asks only at versions where it thinks that something can change. Here every version at which a type changes is really asked, for every type
//! in the lists of this project: once with an empty resource, once for each form that the type ever had, with all its names in it.
use std::{collections::BTreeSet, fmt::Write, fs, path::Path};
use tfblink_core::{
    check::Level,
    facts::Facts,
    lists::{Known, Lists, Thing},
    project::{File, Project},
    upgrade::Room,
    version::Version,
};

/// The versions from which on and up to which nothing new breaks, asked the long way.
fn long_way(r: &Room, points: &BTreeSet<usize>, start: usize) -> (Version, Version) {
    let known = r.lists.versions();
    let breaks =
        |v: usize| -> BTreeSet<_> { r.check(Some(known[v])).findings.into_iter().filter(|f| f.level == Level::Breaks).map(|f| (f.span, f.what)).collect() };
    let now = breaks(start);
    let good = |v: usize| breaks(v).is_subset(&now);
    let high = points.iter().find(|p| **p > start && !good(**p)).map_or(known.len() - 1, |p| p - 1);
    // Every point covers the versions from itself to the next one.
    let low = points.iter().rev().find(|p| **p < start && !good(**p)).map_or(0, |p| points.iter().find(|n| *n > p).map_or(start, |n| (*n).min(start)));
    (known[low], known[high])
}

#[test]
fn the_short_way_and_the_long_way_say_the_same() {
    let lists = Lists::open(&fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/lists.bin.gz")).unwrap()).unwrap();
    let (known, facts) = (lists.versions().to_vec(), Facts::default());
    let (mut asked, mut bad) = (0, vec![]);
    for thing in [Thing::Resource, Thing::Data] {
        let names: BTreeSet<String> = (0..known.len()).flat_map(|v| lists.names(thing, v).map(String::from).collect::<Vec<_>>()).collect();
        for name in names {
            let changes = lists.changes(thing, &name);
            let mut codes = BTreeSet::from([String::new()]);
            for (_, k) in &changes {
                let Known::Shape(s) = k else { continue };
                let (shape, mut t) = (lists.shape(*s), String::new());
                shape.args.iter().filter(|a| a.1.can_be_set()).for_each(|a| writeln!(t, "  {} = var.x", a.0).unwrap());
                shape.blocks.iter().for_each(|b| writeln!(t, "  {} {{}}", b.0).unwrap());
                codes.insert(t);
            }
            let mut points: BTreeSet<usize> = changes.iter().map(|c| c.0).chain([0]).collect();
            points.extend((1..known.len()).filter(|v| lists.is_complete(*v) != lists.is_complete(v - 1)));
            for body in codes {
                let code = format!("variable \"x\" {{}}\n{} \"{name}\" \"a\" {{\n{body}}}\n", thing.word());
                let project = Project::new(vec![File::new("main.tf", code.clone().into_bytes())]);
                let r = Room { project: &project, lists: &lists, facts: &facts };
                for start in [known.len() - 1, known.len() / 2] {
                    let short = r.range(Some(known[start]));
                    asked += 1;
                    if (short.lowest, short.highest) != long_way(&r, &points, start) {
                        bad.push(format!(
                            "from {}: {} to {}, but the long way says {:?}\n{code}",
                            known[start],
                            short.lowest,
                            short.highest,
                            long_way(&r, &points, start)
                        ));
                    }
                }
            }
        }
    }
    assert!(asked > 100, "only {asked}");
    assert!(bad.is_empty(), "{} of {asked}, for example:\n{}", bad.len(), bad[..bad.len().min(3)].join("\n"));
}
