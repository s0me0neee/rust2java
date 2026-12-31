use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::{Range, RangeInclusive};
const LIMIT: Range<i32> = 2..5;
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Part {
    Lines(Range<usize>),
    All,
}
struct Cursor {
    left: Range<u32>,
    seen: Vec<u32>,
}
impl Cursor {
    fn step(&mut self) -> Option<u32> {
        let n = self.left.next()?;
        self.seen.push(n);
        Some(n)
    }
    fn rest(&self) -> usize {
        self.left.len()
    }
}
fn window(at: usize, len: usize) -> Range<usize> {
    at.saturating_sub(1)..(at + 2).min(len)
}
fn both(rev: bool) -> Box<dyn Iterator<Item = i32>> {
    if rev {
        Box::new((0..3).rev())
    } else {
        Box::new(0..3)
    }
}
fn evens(r: Range<i32>) -> impl Iterator<Item = i32> {
    r.filter(|x| x % 2 == 0)
}
fn sum_all<I: IntoIterator<Item = i32>>(it: I) -> i32 {
    it.into_iter().sum()
}
fn take_two(mut r: Range<i32>) -> i32 {
    let a = r.next().unwrap();
    let b = r.next().unwrap();
    a * 10 + b
}
fn shrink(r: &mut Range<i32>) {
    r.start += 1;
    r.end -= 1;
}
fn show<T: std::fmt::Debug>(t: T) -> String {
    format!("{:?}", t)
}
fn main() {
    println!("{:?} {}", LIMIT, LIMIT.contains(&4));
    let p = Part::Lines(3..7);
    if let Part::Lines(r) = &p {
        println!("{} {}", r.start, r.len());
    }
    println!("{:?} {:?} {}", p, Part::All, p == Part::Lines(3..7));
    let mut c = Cursor {
        left: 5..8,
        seen: vec![],
    };
    while let Some(n) = c.step() {
        print!("{n}/{} ", c.rest());
    }
    println!("{:?} {:?}", c.left, c.seen);
    let v = vec![10, 20, 30, 40, 50];
    for i in 0..v.len() {
        let w = window(i, v.len());
        print!("{:?}{} ", w, v[w.clone()].iter().sum::<i32>());
    }
    println!();
    for i in window(2, 5) {
        print!("{i} ");
    }
    println!(
        "{:?} {:?}",
        both(true).collect::<Vec<_>>(),
        both(false).collect::<Vec<_>>()
    );
    println!(
        "{:?} {} {}",
        evens(0..7).collect::<Vec<_>>(),
        sum_all(1..4),
        sum_all(LIMIT)
    );
    println!("{}", take_two(4..9));
    let mut r = 0..10;
    shrink(&mut r);
    println!(
        "{:?} {}",
        r,
        r.clone()
            .rev()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(",")
    );
    for i in r.clone().rev().step_by(3) {
        print!("{i} ");
    }
    for i in r.clone().step_by(4) {
        print!("{i} ");
    }
    println!();
    let spans = vec![0..2, 5..7];
    println!(
        "{:?}",
        spans.iter().flat_map(|r| r.clone()).collect::<Vec<_>>()
    );
    println!(
        "{:?}",
        spans.iter().cloned().flatten().collect::<Vec<i32>>()
    );
    println!("{:?}", spans.iter().map(|r| r.end - r.start).max());
    let mut m: HashMap<Range<i32>, &str> = HashMap::new();
    m.insert(1..2, "one");
    println!("{:?} {}", m.get(&(1..2)), m.contains_key(&(1..3)));
    let mut set: HashSet<i32> = HashSet::new();
    set.extend(spans[0].clone());
    println!("{}", set.len());
    println!("{} {}", show(1..=3), show((0..2, Some('a'..'c'))));
    println!("{:?} {:?}", 0.5..1.5, "a".."b");
    let q = RangeInclusive::new(1, 4);
    println!("{:?} {} {}", q, q.start(), q.is_empty());
    let Range { start, end } = 3..8;
    println!("{start} {end} {:?}", Range { start: 1, end: 2 });
    let (a, b) = q.into_inner();
    println!("{a} {b}");
    let by_line: BTreeMap<usize, Range<usize>> = [(1, 0..4), (2, 5..9)].into_iter().collect();
    let text = "abcd efgh";
    for (n, r) in &by_line {
        print!("{n}:{} {:?} ", &text[r.clone()], text.get(r.clone()));
    }
    println!();
    let mut d = vec![1, 2, 3, 4, 5, 6];
    let cut = 1..3;
    let gone: Vec<i32> = d.drain(cut).collect();
    println!("{:?} {:?} {:?}", gone, d, d.get(window(9, 20)));
    let big: Range<u64> = u64::MAX - 2..u64::MAX;
    println!("{:?} {}", big, big.contains(&(u64::MAX - 1)));
    assert_eq!(window(0, 5), 0..2);
    let best = spans
        .iter()
        .min_by_key(|r| (r.end - r.start, -r.start))
        .unwrap();
    println!("{:?}", best);
    let z: Vec<(i32, char)> = LIMIT.zip("xyz".chars()).collect();
    println!("{:?}", z);
}
