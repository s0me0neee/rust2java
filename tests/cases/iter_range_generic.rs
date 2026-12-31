use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ops::{Range, RangeInclusive};
#[derive(Debug, Clone, Default)]
struct Task {
    name: String,
    at: Range<u32>,
}
trait Area {
    fn area(&self) -> i64;
}
struct Rect {
    x: Range<i64>,
    y: RangeInclusive<i64>,
}
impl Area for Rect {
    fn area(&self) -> i64 {
        (self.x.end - self.x.start) * (self.y.end() - self.y.start() + 1)
    }
}
fn split(r: Range<usize>, at: usize) -> (Range<usize>, Range<usize>) {
    (r.start..at, at..r.end)
}
fn mid(r: &Range<usize>) -> usize {
    r.start + (r.end - r.start) / 2
}
fn sort(v: &mut Vec<i32>, r: Range<usize>) {
    if r.len() <= 1 {
        return;
    }
    let pivot = v[r.end - 1];
    let mut store = r.start;
    for i in r.start..r.end - 1 {
        if v[i] < pivot {
            v.swap(i, store);
            store += 1;
        }
    }
    v.swap(store, r.end - 1);
    sort(v, r.start..store);
    sort(v, store + 1..r.end);
}
fn parse_range(s: &str) -> Result<RangeInclusive<i32>, String> {
    let (a, b) = s
        .split_once("..=")
        .ok_or_else(|| format!("bad range {s}"))?;
    let a: i32 = a.trim().parse().map_err(|_| format!("bad start {a}"))?;
    let b: i32 = b.trim().parse().map_err(|_| format!("bad end {b}"))?;
    if a > b {
        return Err(format!("{a} > {b}"));
    }
    Ok(a..=b)
}
fn main() {
    let mut s = String::from("hello world");
    let r = 0..6;
    let gone: String = s.drain(r).collect();
    println!("{gone}|{s}");
    let map: BTreeMap<i32, &str> = [(1, "a"), (4, "b"), (9, "c")].into_iter().collect();
    let keys = 2..=9;
    println!(
        "{:?}",
        map.range(keys.clone())
            .map(|(k, v)| format!("{k}{v}"))
            .collect::<Vec<_>>()
    );
    let set: BTreeSet<i32> = (0..20).step_by(3).collect();
    println!(
        "{:?} {}",
        set.range(keys).collect::<Vec<_>>(),
        set.range(5..).count()
    );
    let t = Task {
        name: "t".into(),
        at: 3..9,
    };
    println!(
        "{:?} {:?} {}",
        t,
        Task::default().at,
        t.at.contains(&3) && t.name == "t"
    );
    println!("{}", Rect { x: -2..3, y: 1..=4 }.area());
    let (a, b) = split(0..10, 4);
    println!("{:?} {:?} {}", a, b, mid(&b));
    let mut v = vec![5, 3, 9, 1, 7, 2];
    let n = v.len();
    sort(&mut v, 0..n);
    println!("{:?}", v);
    for s in ["1..=4", "4..=1", "x..=2", "12"] {
        match parse_range(s) {
            Ok(r) => println!("{:?} {}", r, r.clone().sum::<i32>()),
            Err(e) => println!("{e}"),
        }
    }
    let mut queue: VecDeque<Range<i32>> = VecDeque::from([0..8]);
    let mut leaves = vec![];
    while let Some(r) = queue.pop_front() {
        if r.end - r.start <= 2 {
            leaves.push(r);
            continue;
        }
        let m = (r.start + r.end) / 2;
        queue.push_back(r.start..m);
        queue.push_back(m..r.end);
    }
    println!("{:?}", leaves);
    let mut rs: Vec<Range<i32>> = vec![4..9, 1..2, 1..7];
    rs.sort_by(|a, b| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));
    rs[0].end += 10;
    for r in rs.iter_mut() {
        r.start -= 1;
    }
    println!("{:?} {}", rs, rs.iter().any(|r| *r == (0..17)));
    let opt: Option<Range<i32>> = rs.first().cloned();
    if let Some(Range { start, .. }) = opt {
        println!("{start}");
    }
    let limit = if n > 3 { 0..n } else { 0..3 };
    println!(
        "{}",
        limit.map(|i| i * i).filter(|x| x % 2 == 1).sum::<usize>()
    );
    let grid = (0..3, 0..2);
    for y in grid.1.clone() {
        for x in grid.0.clone() {
            print!("{} ", x * 10 + y);
        }
    }
    println!();
    let mut ids = 100..;
    println!("{:?} {:?}", ids.next(), ids.next());
    let mut it = 1..=3;
    while let Some(x) = it.next() {
        print!("{x} ");
    }
    println!("{}", (b'a'..=b'e').map(|b| b as char).collect::<String>());
}
