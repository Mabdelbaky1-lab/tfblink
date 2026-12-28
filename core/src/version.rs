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
pub fn find(wish: &str, known: &[Version]) -> Option<Version> {
    if matches!(wish.trim(), "latest" | "newest") {
        return known.last().copied();
    }
    let (v, count) = parts(wish)?;
    let fits = |k: &&Version| k.0 == v.0 && (count < 2 || k.1 == v.1) && (count < 3 || k.2 == v.2);
    // Only somebody who writes all three numbers gets a version that was taken back.
    known.iter().rev().filter(fits).find(|k| count == 3 || withdrawn(**k).is_none()).copied()
}
/// `5.0.0 to 6.75.0`, or `6.75.0`.
pub fn span_text(a: Version, b: Version) -> String {
    if a == b {
        format!("{a}")
    } else {
        format!("{a} to {b}")
    }
}

/// Versions that their makers took back, and the one to take instead.
/// Source: CHANGELOG.md of github.com/hashicorp/terraform-provider-aws, read on 28 December 2026.
pub const WITHDRAWN: [(Version, Version); 2] = [(Version(6, 1, 0), Version(6, 2, 0)), (Version(6, 57, 0), Version(6, 57, 1))];
pub fn withdrawn(v: Version) -> Option<Version> {
    WITHDRAWN.iter().find(|w| w.0 == v).map(|w| w.1)
}
