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
/// The most similar name, if one is similar enough: a slip of the finger.
pub fn slip<'a>(name: &str, all: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let most = match name.len() {
        0..=2 => 0,
        3..=4 => 1,
        5..=8 => 2,
        n => 3.max(n / 6),
    };
    all.filter(|x| *x != name && x.len().abs_diff(name.len()) <= most).map(|x| (distance(name, x), x)).filter(|x| x.0 <= most).min().map(|x| x.1)
}
/// The name that differs only in one or two whole words: `security_group_ids` and `vpc_security_group_ids`, `aws_ec2_instance` and
/// `aws_instance`. The last word says what a thing is, so a name that keeps it comes first; then the longer one.
fn by_words<'a>(name: &str, all: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let words = |x: &str| x.split('_').filter(|w| *w != "aws").count();
    let inside = |a: &str, b: &str| a.split('_').all(|w| b.split('_').any(|x| x == w));
    let (last, n) = (name.rsplit('_').next(), words(name));
    all.filter(|x| *x != name && n > 0 && words(x) > 0)
        .filter_map(|x| {
            let (longer, m) = (inside(name, x), words(x));
            let far = m.abs_diff(n);
            let near = (longer || inside(x, name)) && far > 0 && far <= if n > 1 { 2 } else { 1 };
            near.then_some((far, x.rsplit('_').next() != last, !longer, x.len(), x))
        })
        .min()
        .map(|x| x.4)
}
/// "Did you mean ...?" One or two wrong letters first, then whole words, then more letters.
pub fn nearest<'a>(name: &str, all: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let all: alloc::vec::Vec<&str> = all.collect();
    // The one short form that everybody writes out: `aws_load_balancer_listener` is `aws_lb_listener`.
    let short = name.replace("load_balancer", "lb");
    if let (true, Some(x)) = (short != name, all.iter().find(|x| **x == short)) {
        return Some(x);
    }
    let slip = slip(name, all.iter().copied());
    match slip {
        Some(x) if distance(name, x) <= 2 => slip,
        _ => by_words(name, all.into_iter()).or(slip),
    }
}
