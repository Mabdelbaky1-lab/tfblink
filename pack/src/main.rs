//! Makes lists.bin from what the providers say about themselves.
//!
//!   tfblink-pack OUT --store FOLDER             all versions from the store of the lists (bodies.txt, versions.txt, advice.txt)
//!   tfblink-pack OUT 6.0.0=FILE.json ...        from `tofu providers schema -json`, one file for each version, the oldest first
//!   tfblink-pack OUT 6.0.0=FOLDER ...           from a folder with files of github.com/lonegunmanb/terraform-aws-schema (MIT),
//!                                               named resource.aws_eip.go or .json; several folders: 6.0.0=A,B
//!   options: --date 2026-12-28   --source TEXT
//!            --names 6.0.0=FILE   all types of this version, one in a line (resource aws_eip); those without a list are kept as names
use std::{collections::BTreeMap, error::Error, fs, path::Path};
use tfblink_core::{
    json,
    lists::{Lists, Maker, Thing},
    version::Version,
};

const PROVIDER: &str = "hashicorp/aws";

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let out = args.next().ok_or("use: tfblink-pack OUT --store FOLDER | VERSION=FILE ...")?;
    let (mut maker, mut date, mut source) = (Maker::default(), String::new(), String::new());
    let mut versions: BTreeMap<Version, Vec<String>> = BTreeMap::new();
    let mut names: BTreeMap<Version, String> = BTreeMap::new();
    let version = |v: &str| Version::read(v).ok_or(format!("{v} is not a version"));
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--date" => date = value()?,
            "--source" => source = value()?,
            "--store" => {
                let folder = value()?;
                let read = |name: &str| fs::read_to_string(Path::new(&folder).join(name));
                // An official list has far more than 1,000 resources and 400 data sources; a smaller one is only a part.
                maker.store(&read("bodies.txt")?, &read("versions.txt")?, &read("advice.txt")?, |r, d| r >= 1000 && d >= 400)?;
            }
            "--names" => {
                let x = value()?;
                let (v, file) = x.split_once('=').ok_or("--names VERSION=FILE is expected")?;
                names.insert(version(v)?, fs::read_to_string(file)?);
            }
            _ => {
                let (v, files) = a.split_once('=').ok_or(format!("{a}: VERSION=FILE is expected"))?;
                versions.insert(version(v)?, files.split(',').map(String::from).collect());
            }
        }
    }
    for (v, files) in versions {
        let official = files.iter().all(|f| f.ends_with(".json"));
        maker.version(v, official || names.contains_key(&v));
        // A list that calls itself complete makes every other type "not there". A cut off file must not do that.
        let all = names.get(&v).map_or("", |n| n);
        if names.contains_key(&v) && all.lines().filter(|l| l.starts_with("resource ")).count() < 1000 {
            return Err(format!("--names for {v}: fewer than 1,000 resources, this file is not complete").into());
        }
        for l in all.lines() {
            let (kind, name) = l.split_once(' ').ok_or("--names: resource aws_eip is expected in each line")?;
            maker.name_only(Thing::from_word(kind).ok_or(format!("{kind} is not known"))?, name);
        }
        for f in files {
            if official {
                let n = maker.official(&fs::read_to_string(&f)?, PROVIDER)?;
                if n < 1400 {
                    return Err(format!("{f}: only {n} types, this file is not complete").into());
                }
                println!("{v}: {n} types from {f}");
                continue;
            }
            for e in fs::read_dir(&f)? {
                let p = e?.path();
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
                let Some((kind, name)) = name.strip_suffix(".go").or(name.strip_suffix(".json")).and_then(|n| n.split_once('.')) else { continue };
                let all = fs::read_to_string(&p)?.replace("` + \"`\" + `", "'");
                let text = if all.starts_with('{') {
                    &all
                } else {
                    all.split('`').nth(1).ok_or(format!("{}: no list in it", p.display()))?
                };
                let j = json::read(text.as_bytes()).map_err(|at| format!("{}: byte {at}", p.display()))?;
                maker.add(Thing::from_word(kind).ok_or("resource. or data. is expected")?, name, &j)?;
            }
        }
    }
    let bytes = maker.finish(PROVIDER, &source, &date);
    // Read it again at once: what is written must be readable.
    let l = Lists::open(&bytes)?;
    fs::write(&out, &bytes)?;
    println!("{} versions, {} types in the newest one, {} bytes", l.versions().len(), l.count(l.versions().len() - 1), bytes.len());
    Ok(())
}
