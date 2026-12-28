//! Unpacks `.zip` and `.gz` in memory. Nothing is written anywhere, and nothing larger than the given limit is unpacked.
use alloc::{string::String, vec, vec::Vec};

struct Bits<'a> {
    b: &'a [u8],
    i: usize,
    have: u32,
    held: u64,
}
impl Bits<'_> {
    fn fill(&mut self) {
        while self.have <= 48 {
            // After the end come zeros; `past` finds out when too many were used.
            self.held |= (self.b.get(self.i).copied().unwrap_or(0) as u64) << self.have;
            self.i += 1;
            self.have += 8;
        }
    }
    fn take(&mut self, n: u32) -> usize {
        self.fill();
        let v = self.held & ((1 << n) - 1);
        self.held >>= n;
        self.have -= n;
        v as usize
    }
    /// Were more bits used than there are?
    fn past(&self) -> bool {
        self.i.saturating_sub(self.have as usize / 8) > self.b.len()
    }
}

/// A Huffman table: how many codes of each length, and the signs in order.
struct Codes {
    count: [u16; 16],
    sign: Vec<u16>,
    /// For codes of up to 9 bits: sign * 16 + length.
    fast: Vec<u16>,
}
impl Codes {
    fn new(lengths: &[u8]) -> Option<Codes> {
        let mut count = [0u16; 16];
        lengths.iter().for_each(|l| count[*l as usize] += 1);
        count[0] = 0;
        let (mut left, mut start, mut code) = (1i32, [0u16; 17], [0u32; 17]);
        for l in 1..16 {
            left = left * 2 - count[l] as i32;
            if left < 0 {
                return None;
            }
            start[l + 1] = start[l] + count[l];
            code[l + 1] = (code[l] + count[l] as u32) << 1;
        }
        let mut sign = vec![0u16; lengths.len()];
        let mut fast = vec![0u16; 512];
        for (s, l) in lengths.iter().enumerate().filter(|x| *x.1 > 0) {
            let l = *l as usize;
            sign[start[l] as usize] = s as u16;
            start[l] += 1;
            let c = code[l];
            code[l] += 1;
            if l <= 9 {
                let first = (c.reverse_bits() >> (32 - l)) as usize;
                for k in (first..512).step_by(1 << l) {
                    fast[k] = (s as u16) << 4 | l as u16;
                }
            }
        }
        Some(Codes { count, sign, fast })
    }
    fn read(&self, b: &mut Bits) -> Option<usize> {
        b.fill();
        let f = self.fast[b.held as usize & 511];
        if f != 0 {
            let l = f as u32 & 15;
            b.held >>= l;
            b.have -= l;
            return Some(f as usize >> 4);
        }
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for l in 1..16 {
            code |= b.take(1) as i32;
            let n = self.count[l] as i32;
            if code - n < first {
                return self.sign.get((index + code - first) as usize).map(|s| *s as usize);
            }
            index += n;
            first = (first + n) << 1;
            code <<= 1;
        }
        None
    }
}

const LENGTH: [(u16, u8); 29] = [
    (3, 0),
    (4, 0),
    (5, 0),
    (6, 0),
    (7, 0),
    (8, 0),
    (9, 0),
    (10, 0),
    (11, 1),
    (13, 1),
    (15, 1),
    (17, 1),
    (19, 2),
    (23, 2),
    (27, 2),
    (31, 2),
    (35, 3),
    (43, 3),
    (51, 3),
    (59, 3),
    (67, 4),
    (83, 4),
    (99, 4),
    (115, 4),
    (131, 5),
    (163, 5),
    (195, 5),
    (227, 5),
    (258, 0),
];
const BACK: [(u16, u8); 30] = [
    (1, 0),
    (2, 0),
    (3, 0),
    (4, 0),
    (5, 1),
    (7, 1),
    (9, 2),
    (13, 2),
    (17, 3),
    (25, 3),
    (33, 4),
    (49, 4),
    (65, 5),
    (97, 5),
    (129, 6),
    (193, 6),
    (257, 7),
    (385, 7),
    (513, 8),
    (769, 8),
    (1025, 9),
    (1537, 9),
    (2049, 10),
    (3073, 10),
    (4097, 11),
    (6145, 11),
    (8193, 12),
    (12289, 12),
    (16385, 13),
    (24577, 13),
];

/// Unpacks "deflate" data. None: damaged, or larger than `most`.
pub fn inflate(data: &[u8], most: usize) -> Option<Vec<u8>> {
    let mut b = Bits { b: data, i: 0, have: 0, held: 0 };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = b.take(1) == 1;
        match b.take(2) {
            0 => {
                let skip = b.have % 8;
                b.take(skip);
                let n = b.take(16);
                if n ^ b.take(16) != 0xFFFF {
                    return None;
                }
                let from = b.i - b.have as usize / 8;
                out.extend_from_slice(data.get(from..from + n)?);
                b = Bits { b: data, i: from + n, have: 0, held: 0 };
            }
            1 => {
                let mut l = vec![8u8; 288];
                l[144..256].fill(9);
                l[256..280].fill(7);
                block(&mut b, &mut out, &Codes::new(&l)?, &Codes::new(&[5; 30])?, most)?;
            }
            2 => {
                let (a, d, c) = (b.take(5) + 257, b.take(5) + 1, b.take(4) + 4);
                let mut l = [0u8; 19];
                for k in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15].into_iter().take(c) {
                    l[k] = b.take(3) as u8;
                }
                let codes = Codes::new(&l)?;
                let mut l: Vec<u8> = Vec::new();
                while l.len() < a + d {
                    match codes.read(&mut b)? {
                        s @ 0..=15 => l.push(s as u8),
                        16 => {
                            let before = *l.last()?;
                            l.resize(l.len() + 3 + b.take(2), before);
                        }
                        17 => l.resize(l.len() + 3 + b.take(3), 0),
                        _ => l.resize(l.len() + 11 + b.take(7), 0),
                    }
                }
                if l.len() != a + d {
                    return None;
                }
                block(&mut b, &mut out, &Codes::new(&l[..a])?, &Codes::new(&l[a..])?, most)?;
            }
            _ => return None,
        }
        if out.len() > most || b.past() {
            return None;
        }
        if last {
            return Some(out);
        }
    }
}
fn block(b: &mut Bits, out: &mut Vec<u8>, signs: &Codes, backs: &Codes, most: usize) -> Option<()> {
    loop {
        match signs.read(b)? {
            s @ 0..=255 => out.push(s as u8),
            256 => return Some(()),
            s => {
                let (n, more) = *LENGTH.get(s - 257)?;
                let n = n as usize + b.take(more as u32);
                let (d, more) = *BACK.get(backs.read(b)?)?;
                let d = d as usize + b.take(more as u32);
                let from = out.len().checked_sub(d)?;
                if d >= n {
                    out.extend_from_within(from..from + n);
                } else {
                    (0..n).for_each(|k| out.push(out[from + k]));
                }
            }
        }
        if out.len() > most || b.past() {
            return None;
        }
    }
}

pub fn gunzip(b: &[u8], most: usize) -> Option<Vec<u8>> {
    let bits = *b.get(3)?;
    let mut i = 10;
    if bits & 4 > 0 {
        i += 2 + (*b.get(i)? as usize | (*b.get(i + 1)? as usize) << 8);
    }
    for bit in [8, 16] {
        if bits & bit > 0 {
            i += b.get(i..)?.iter().position(|c| *c == 0)? + 1;
        }
    }
    if bits & 2 > 0 {
        i += 2;
    }
    inflate(b.get(i..)?, most)
}

/// What became of a file in a .zip.
pub enum Entry {
    File(Vec<u8>),
    /// It is there, but was not read: too large, damaged, or packed in another way.
    NotRead,
}
/// The files of a .zip for which `wanted` says yes. None: this is not a .zip.
pub fn unzip(b: &[u8], most: usize, wanted: &dyn Fn(&str) -> bool) -> Option<Vec<(String, Entry)>> {
    let n2 = |i: usize| Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as usize);
    let n4 = |i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?) as usize);
    // The list of files stands at the end, behind it at most a comment of 65,535 letters.
    let last = b.len().checked_sub(22)?;
    let end = (last.saturating_sub(65535)..=last).rev().find(|i| b[*i..].starts_with(b"PK\x05\x06"))?;
    let mut i = n4(end + 16)?;
    let mut out = Vec::new();
    let mut left = most;
    for _ in 0..n2(end + 10)? {
        if !b.get(i..)?.starts_with(b"PK\x01\x02") {
            return None;
        }
        let (how, packed, size) = (n2(i + 10)?, n4(i + 20)?, n4(i + 24)?);
        let (name, extra, comment, at) = (n2(i + 28)?, n2(i + 30)?, n2(i + 32)?, n4(i + 42)?);
        let path = String::from_utf8_lossy(b.get(i + 46..i + 46 + name)?).replace('\\', "/");
        i += 46 + name + extra + comment;
        if path.ends_with('/') || !wanted(&path) {
            continue;
        }
        let read = || {
            let from = at.checked_add(30 + n2(at.checked_add(26)?)? + n2(at + 28)?)?;
            let data = b.get(from..from.checked_add(packed)?)?;
            match how {
                0 => Some(data.to_vec()),
                8 => inflate(data, size),
                _ => None,
            }
        };
        let file = if size > left { None } else { read() };
        if let Some(f) = &file {
            left = left.saturating_sub(f.len());
        }
        out.push((path, file.map_or(Entry::NotRead, Entry::File)));
    }
    Some(out)
}
