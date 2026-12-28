//! Versions of a provider and the rules about them (`>= 5.0, < 7.0`).
use alloc::{format, string::String, vec::Vec};
use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Version(pub u32, pub u32, pub u32);
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}
impl Version {
    /// `6.75.0` or `v6.75.0`; missing parts are 0. Versions such as `6.0.0-beta1` are not read.
    pub fn read(t: &str) -> Option<Version> {
        Some(parts(t)?.0)
    }
}
/// The version and how many parts were written.
fn parts(t: &str) -> Option<(Version, usize)> {
    let t = t.trim();
    let t = t.strip_prefix('v').unwrap_or(t);
    let mut n = [0u32; 3];
    let mut count = 0;
    for p in t.split('.') {
        if count == 3 || p.is_empty() || !p.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        n[count] = p.parse().ok()?;
        count += 1;
    }
    Some((Version(n[0], n[1], n[2]), count))
}

#[derive(Clone, Debug, PartialEq)]
enum Sign {
    Equal,
    Not,
    More,
    MoreOrEqual,
    Less,
    LessOrEqual,
    /// `~>`: the last written part may grow.
    About(usize),
}
/// All parts must hold.
#[derive(Clone, Debug, Default)]
pub struct Rule {
    parts: Vec<(Sign, Version)>,
}
impl Rule {
    /// None: the rule cannot be understood, so nothing may be concluded from it.
    pub fn read(t: &str) -> Option<Rule> {
        let mut r = Rule::default();
        for p in t.split(',') {
            let p = p.trim();
            let end = p.find(|c: char| c.is_ascii_digit() || c == 'v').unwrap_or(p.len());
            let (v, count) = parts(&p[end..])?;
            r.parts.push((
                match p[..end].trim() {
                    "" | "=" => Sign::Equal,
                    "!=" => Sign::Not,
                    ">" => Sign::More,
                    ">=" => Sign::MoreOrEqual,
                    "<" => Sign::Less,
                    "<=" => Sign::LessOrEqual,
                    "~>" => Sign::About(count),
                    _ => return None,
                },
                v,
            ));
        }
        Some(r)
    }
    /// `5.99.1` or `= 5.99.1`: the one version that is meant.
    pub fn only(&self) -> Option<Version> {
        self.parts.iter().find(|p| p.0 == Sign::Equal).map(|p| p.1)
    }
    pub fn allows(&self, v: Version) -> bool {
        self.parts.iter().all(|(s, r)| match s {
            Sign::Equal => v == *r,
            Sign::Not => v != *r,
            Sign::More => v > *r,
            Sign::MoreOrEqual => v >= *r,
            Sign::Less => v < *r,
            Sign::LessOrEqual => v <= *r,
            Sign::About(3) => v >= *r && (v.0, v.1) == (r.0, r.1),
            Sign::About(_) => v >= *r && v.0 == r.0,
        })
    }
}

/// `6`, `6.20`, `6.20.0`, `latest` or `newest`: the newest known version that fits.
/// `withdrawn`: versions that were taken back, each with the one to take instead.
pub fn find(wish: &str, known: &[Version], withdrawn: &[(Version, Version)]) -> Option<Version> {
    if matches!(wish.trim(), "latest" | "newest") {
        return known.last().copied();
    }
    let (v, count) = parts(wish)?;
    let fits = |k: &&Version| k.0 == v.0 && (count < 2 || k.1 == v.1) && (count < 3 || k.2 == v.2);
    // Only somebody who writes all three numbers gets a version that was taken back.
    known.iter().rev().filter(fits).find(|k| count == 3 || instead_of(**k, withdrawn).is_none()).copied()
}
/// `5.0.0 to 6.75.0`, or `6.75.0`.
pub fn span_text(a: Version, b: Version) -> String {
    if a == b {
        format!("{a}")
    } else {
        format!("{a} to {b}")
    }
}

/// The version to take instead of one that was taken back.
pub fn instead_of(v: Version, withdrawn: &[(Version, Version)]) -> Option<Version> {
    withdrawn.iter().find(|w| w.0 == v).map(|w| w.1)
}

/// The same rule, opened for the step to `to`: `~> 5.80` becomes `~> 6.0`, `>= 5.0, < 6.0` becomes `>= 5.0, < 7.0`.
/// `floor`: the code needs at least this version from now on, so the lower end goes up to it. Spaces and the number of parts stay as they
/// are written. None for every other form: there a person has to say what is meant.
pub fn opened(rule: &str, to: Version, floor: Option<Version>) -> Option<String> {
    let l: Vec<(&str, &str)> = rule.split(',').map(|p| p.split_at(p.find(|c: char| c.is_ascii_digit()).unwrap_or(p.len()))).collect();
    let short = |v: Version| if v.2 == 0 { format!("{}.{}", v.0, v.1) } else { format!("{v}") };
    let new = match l.as_slice() {
        [(sign, n)] if sign.trim() == "~>" => {
            let (old, count) = parts(n)?;
            let low = floor.unwrap_or_default().max(Version(to.0, 0, 0));
            if old.0 >= to.0 || count > 2 || low.2 > 0 {
                return None;
            }
            let low = if count == 1 && low.1 == 0 { format!("{}", low.0) } else { short(low) };
            format!("{sign}{}", n.replacen(n.trim(), &low, 1))
        }
        [a, b] => {
            let ends = |x: &(&str, &str), sign: &str| x.0.trim() == sign;
            let upper = if ends(a, ">=") && ends(b, "<") {
                1
            } else if ends(a, "<") && ends(b, ">=") {
                0
            } else {
                return None;
            };
            let (end, count) = parts(l[upper].1)?;
            let (low, _) = parts(l[1 - upper].1)?;
            if end.0 > to.0 || end.1 > 0 || end.2 > 0 || low >= end {
                return None;
            }
            let write = |i: usize| {
                let (sign, n) = l[i];
                let new = if i == upper {
                    format!("{}{}", to.0 + 1, ".0".repeat(count - 1))
                } else {
                    floor.filter(|f| *f > low).map_or(n.trim().into(), short)
                };
                format!("{sign}{}", n.replacen(n.trim(), &new, 1))
            };
            format!("{},{}", write(0), write(1))
        }
        _ => return None,
    };
    Rule::read(&new)?.allows(to).then_some(new)
}
