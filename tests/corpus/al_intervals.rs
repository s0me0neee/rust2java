use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Interval<T> {
    lo: T,
    hi: T,
}

impl<T: Ord + Copy> Interval<T> {
    fn new(a: T, b: T) -> Self {
        if a <= b { Interval { lo: a, hi: b } } else { Interval { lo: b, hi: a } }
    }

    fn overlaps(&self, other: &Self) -> bool {
        self.lo <= other.hi && other.lo <= self.hi
    }

    fn join(&self, other: &Self) -> Self {
        Interval { lo: self.lo.min(other.lo), hi: self.hi.max(other.hi) }
    }

    fn intersect(&self, other: &Self) -> Option<Self> {
        self.overlaps(other).then(|| Interval { lo: self.lo.max(other.lo), hi: self.hi.min(other.hi) })
    }
}

impl<T: fmt::Display> fmt::Display for Interval<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}, {}]", self.lo, self.hi)
    }
}

impl From<Range<i32>> for Interval<i32> {
    fn from(r: Range<i32>) -> Self {
        Interval::new(r.start, r.end - 1)
    }
}

#[derive(Debug, Clone, Default)]
struct IntervalSet<T> {
    parts: Vec<Interval<T>>,
}

impl<T: Ord + Copy> IntervalSet<T> {
    fn add(&mut self, mut new: Interval<T>) {
        let mut kept = Vec::with_capacity(self.parts.len() + 1);
        for part in self.parts.drain(..) {
            if part.overlaps(&new) {
                new = new.join(&part);
            } else {
                kept.push(part);
            }
        }
        let at = kept.partition_point(|p| p.lo < new.lo);
        kept.insert(at, new);
        self.parts = kept;
    }

    fn contains(&self, x: T) -> bool {
        self.parts
            .binary_search_by(|p| {
                if p.hi < x {
                    std::cmp::Ordering::Less
                } else if p.lo > x {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Equal
                }
            })
            .is_ok()
    }

    fn intersection(&self, other: &Self) -> Self {
        let (mut i, mut j) = (0, 0);
        let mut parts = Vec::new();
        while let (Some(a), Some(b)) = (self.parts.get(i), other.parts.get(j)) {
            parts.extend(a.intersect(b));
            if a.hi < b.hi { i += 1 } else { j += 1 }
        }
        IntervalSet { parts }
    }
}

impl<T: Ord + Copy> FromIterator<Interval<T>> for IntervalSet<T> {
    fn from_iter<I: IntoIterator<Item = Interval<T>>>(iter: I) -> Self {
        let mut set = IntervalSet { parts: vec![] };
        for i in iter {
            set.add(i);
        }
        set
    }
}

fn busiest(meetings: &[(u32, u32)]) -> (usize, Vec<(u32, u32)>) {
    let mut deltas: BTreeMap<u32, i32> = BTreeMap::new();
    for &(from, to) in meetings {
        *deltas.entry(from).or_insert(0) += 1;
        *deltas.entry(to).or_insert(0) -= 1;
    }
    let mut level = 0;
    let mut best = 0;
    let mut spans: Vec<(u32, u32)> = vec![];
    let points: Vec<(u32, i32)> = deltas.into_iter().collect();
    for w in points.windows(2) {
        let [(t, d), (next, _)] = w else { unreachable!() };
        level += d;
        if level > best {
            best = level;
            spans.clear();
        }
        if level == best {
            match spans.last_mut() {
                Some((_, end)) if *end == *t => *end = *next,
                _ => spans.push((*t, *next)),
            }
        }
    }
    (best as usize, spans)
}

fn clock(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

fn main() {
    let set: IntervalSet<i32> = [(5, 8), (1, 3), (20, 15), (7, 10), (3, 3), (11, 12)].iter().map(|&(a, b)| Interval::new(a, b)).collect();
    let text: Vec<String> = set.parts.iter().map(|p| p.to_string()).collect();
    println!("{}", text.join(" "));
    println!("{:?}", (0..22).filter(|&x| set.contains(x)).collect::<Vec<_>>());
    let other = IntervalSet::from_iter([Interval::from(2..7), Interval::from(9..17), (18..40).into()]);
    println!("{:?}", set.intersection(&other).parts.iter().map(|i| (i.lo, i.hi)).collect::<Vec<_>>());
    let words: IntervalSet<&str> = vec![Interval::new("cat", "ant"), Interval::new("bee", "dog"), Interval::new("yak", "zoo")].into_iter().collect();
    println!("{} | {}", words.parts[0], words.parts[1]);
    println!("{}", words.contains("cow"));
    let meetings = [(540, 600), (570, 660), (590, 620), (660, 700), (600, 630), (900, 960)];
    let (n, spans) = busiest(&meetings);
    println!("{n} at once: {}", spans.iter().map(|&(a, b)| format!("{}-{}", clock(a), clock(b))).collect::<Vec<_>>().join(", "));
    println!("{:?}", IntervalSet::<u8>::default());
}
