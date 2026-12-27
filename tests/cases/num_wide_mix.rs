use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, VecDeque};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Unit {
    Kg(usize),
    G(usize),
}
impl Unit {
    fn grams(self) -> usize {
        match self {
            Unit::Kg(k) => k * 1_000_000,
            Unit::G(g) => g,
        }
    }
}
struct Graph {
    adj: Vec<Vec<(usize, usize)>>,
}
impl Graph {
    fn dijkstra(&self, s: usize) -> Vec<usize> {
        let mut dist = vec![usize::MAX; self.adj.len()];
        let mut h = BinaryHeap::new();
        dist[s] = 0;
        h.push(Reverse((0, s)));
        while let Some(Reverse((d, u))) = h.pop() {
            if d > dist[u] {
                continue;
            }
            for &(v, w) in &self.adj[u] {
                let nd = d + w;
                if nd < dist[v] {
                    dist[v] = nd;
                    h.push(Reverse((nd, v)));
                }
            }
        }
        dist
    }
}
struct Fib {
    a: usize,
    b: usize,
}
impl Iterator for Fib {
    type Item = usize;
    fn next(&mut self) -> Option<usize> {
        let r = self.a;
        self.a = self.b;
        self.b += r;
        Some(r)
    }
}
fn largest<T: PartialOrd + Copy>(xs: &[T]) -> T {
    let mut m = xs[0];
    for &x in xs {
        if x > m {
            m = x;
        }
    }
    m
}
struct Stack<T> {
    items: Vec<T>,
}
impl<T: Clone> Stack<T> {
    fn new() -> Self {
        Stack { items: Vec::new() }
    }
    fn push(&mut self, t: T) {
        self.items.push(t);
    }
    fn peek(&self) -> Option<&T> {
        self.items.last()
    }
}
fn collatz(n: usize, memo: &mut HashMap<usize, u32>) -> u32 {
    if n == 1 {
        return 0;
    }
    if let Some(&c) = memo.get(&n) {
        return c;
    }
    let next = if n % 2 == 0 { n / 2 } else { 3 * n + 1 };
    let c = 1 + collatz(next, memo);
    memo.insert(n, c);
    c
}
fn stats(v: &[usize]) -> Result<(usize, usize), String> {
    if v.is_empty() {
        return Err("empty".into());
    }
    let total: usize = v.iter().map(|x| x * 3).sum();
    Ok((total, total / v.len()))
}
fn apply(f: impl Fn(usize) -> usize, n: usize) -> usize {
    f(n)
}
fn run() -> Result<(), String> {
    let (t, m) = stats(&[1_000_000_000, 2, 3])?;
    println!("{t} {m}");
    println!("{:?}", stats(&[]).map(|(a, b)| a + b));
    Ok(())
}
fn main() {
    let big = 3_000_000_000usize;
    let g = Graph {
        adj: vec![
            vec![(1, big), (2, 5)],
            vec![(3, 1)],
            vec![(1, 4_000_000_000)],
            vec![],
            vec![],
        ],
    };
    let d = g.dijkstra(0);
    println!("{:?} {}", &d[..4], d[4] == usize::MAX);
    println!("{:?}", Fib { a: 0, b: 1 }.take(60).last());
    for x in (Fib { a: 1, b: 2 }).skip(48).take(2) {
        println!("{x}");
    }
    let us = [Unit::Kg(5_000), Unit::G(7)];
    println!("{:?} {}", us, us.iter().map(|u| u.grams()).sum::<usize>());
    println!("{} {}", largest(&[big, 7]), largest(&[1.5, 0.5]));
    let mut s = Stack::new();
    s.push(big * 2);
    s.push(4);
    println!("{:?} {}", s.peek(), s.items[0]);
    let mut memo = HashMap::new();
    println!(
        "{} {}",
        collatz(77_031, &mut memo),
        memo.contains_key(&77_031)
    );
    run().unwrap();
    println!("{}", apply(|n| n * n, 100_000));
    let mut q = VecDeque::from([1usize]);
    while let Some(x) = q.pop_front() {
        if x > 1_000_000_000_000 {
            println!("{x}");
            break;
        }
        q.push_back(x * 10 + 1);
    }
    let mut parts: Vec<(String, usize)> = vec![("a".into(), 2), ("b".into(), 3)];
    for (_, n) in parts.iter_mut() {
        *n *= 2_000_000_000;
    }
    parts.sort_by(|a, b| b.1.cmp(&a.1));
    println!("{parts:?}");
    let m = parts.iter().max_by_key(|p| p.1).unwrap();
    println!("{} {}", m.0, m.1);
    let opt: Option<usize> = parts.first().map(|p| p.1);
    if let Some(v) = opt {
        println!("{}", v + 1);
    }
    assert_eq!(opt, Some(6_000_000_000));
    println!(
        "{}",
        match opt {
            Some(6_000_000_000) => "six",
            Some(_) => "other",
            None => "none",
        }
    );
    let widths = [3usize, 5];
    let w = widths.iter().sum::<usize>();
    println!("[{:>w$}] [{:>1$}]", "x", w * 2);
    let t = widths.iter().fold(0, |a, b| a + b);
    println!("{}", "=".repeat(t));
}
