//! "Did you mean ...?"

/// How many slips of the finger lie between two names: a letter more, less, another one, or two changed round.
pub fn distance(a: &str, b: &str) -> usize {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut before: alloc::vec::Vec<usize> = alloc::vec![];
    let mut last: alloc::vec::Vec<usize> = (0..=b.len()).collect();
    for i in 0..a.len() {
        let mut row = alloc::vec![i + 1];
        for j in 0..b.len() {
            let mut d = (last[j] + (a[i] != b[j]) as usize).min(last[j + 1] + 1).min(row[j] + 1);
            if i > 0 && j > 0 && a[i] == b[j - 1] && a[i - 1] == b[j] {
                d = d.min(before[j - 1] + 1);
            }
            row.push(d);
        }
        before = core::mem::replace(&mut last, row);
    }
    last[b.len()]
}
/// The most similar name, if one is similar enough.
pub fn nearest<'a>(name: &str, all: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let most = match name.len() {
        0..=2 => 0,
        3..=4 => 1,
        5..=8 => 2,
        n => 3.max(n / 6),
    };
    all.filter(|x| *x != name && x.len().abs_diff(name.len()) <= most).map(|x| (distance(name, x), x)).filter(|x| x.0 <= most).min().map(|x| x.1)
}
