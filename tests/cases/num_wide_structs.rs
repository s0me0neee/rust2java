use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Key {
    a: usize,
    b: String,
}
#[derive(Debug, Default, Clone)]
struct Acc {
    sum: usize,
    n: usize,
    hist: BTreeMap<usize, usize>,
    last: Option<(usize, usize)>,
    tag: Option<String>,
}
impl Acc {
    fn new() -> Self {
        Self::default()
    }
    fn with(mut self, x: usize) -> Self {
        self.push(x);
        self
    }
    fn push(&mut self, x: usize) -> &mut Self {
        self.sum += x;
        self.n += 1;
        *self.hist.entry(x % 3).or_default() += x;
        self.last = Some((x, x * 2));
        self
    }
    fn mean(&self) -> Option<usize> {
        if self.n == 0 {
            None
        } else {
            Some(self.sum / self.n)
        }
    }
    fn merge(&mut self, o: &Acc) {
        self.sum += o.sum;
        self.n += o.n;
        for (k, v) in &o.hist {
            *self.hist.entry(*k).or_insert(0) += v;
        }
        if let Some((a, b)) = o.last {
            self.last = Some((a + 1, b));
        }
    }
}
#[derive(Debug)]
struct Tree {
    v: usize,
    l: Option<Box<Tree>>,
    r: Option<Box<Tree>>,
}
impl Tree {
    fn insert(&mut self, v: usize) {
        let side = if v < self.v { &mut self.l } else { &mut self.r };
        match side {
            Some(t) => t.insert(v),
            None => {
                *side = Some(Box::new(Tree {
                    v,
                    l: None,
                    r: None,
                }))
            }
        }
    }
    fn walk(&self, out: &mut Vec<usize>) {
        if let Some(l) = &self.l {
            l.walk(out);
        }
        out.push(self.v);
        if let Some(r) = &self.r {
            r.walk(out);
        }
    }
}
struct Emp {
    name: String,
    pay: usize,
    boss: Option<Rc<RefCell<Emp>>>,
}
fn chain(e: &Rc<RefCell<Emp>>) -> usize {
    let e = e.borrow();
    e.pay + e.boss.as_ref().map_or(0, |b| chain(b))
}
fn split(v: &[usize]) -> (Vec<usize>, usize) {
    let t = v.iter().map(|x| x * x).fold(0, |a, b| a + b);
    (v.iter().map(|&x| t - x).collect(), t)
}
fn knap(ws: &[usize], vs: &[usize], cap: usize) -> usize {
    let mut dp = vec![0; cap + 1];
    for i in 0..ws.len() {
        for c in (ws[i]..=cap).rev() {
            dp[c] = dp[c].max(dp[c - ws[i]] + vs[i]);
        }
    }
    dp[cap]
}
fn ways(n: usize, coins: &[usize], memo: &mut HashMap<(usize, usize), usize>, i: usize) -> usize {
    if n == 0 {
        return 1;
    }
    if i == coins.len() {
        return 0;
    }
    if let Some(w) = memo.get(&(n, i)) {
        return *w;
    }
    let mut t = ways(n, coins, memo, i + 1);
    if n >= coins[i] {
        t += ways(n - coins[i], coins, memo, i);
    }
    memo.insert((n, i), t);
    t
}
fn main() {
    let mut a = Acc::new().with(2_000_000_000).with(1_999_999_999);
    a.push(5).push(7);
    let mut b = a.clone();
    b.merge(&a);
    println!("{:?} {:?}", a, b.mean());
    println!("{} {:?}", b.sum, b.hist);
    let mut t = Tree {
        v: 5_000_000_000,
        l: None,
        r: None,
    };
    for x in [7_000_000_000, 1, 6_000_000_000] {
        t.insert(x);
    }
    let mut out = vec![];
    t.walk(&mut out);
    println!("{out:?}");
    let boss = Rc::new(RefCell::new(Emp {
        name: "b".into(),
        pay: 2_000_000_000,
        boss: None,
    }));
    let e = Rc::new(RefCell::new(Emp {
        name: "e".into(),
        pay: 1_000_000_000,
        boss: Some(boss.clone()),
    }));
    boss.borrow_mut().pay += 500_000_000;
    println!(
        "{} {}",
        chain(&e),
        e.borrow().name.len() + boss.borrow().name.len()
    );
    println!("{:?}", split(&[60_000, 70_000]));
    println!(
        "{} {}",
        knap(&[1, 2, 3], &[2_000_000_000, 1_500_000_000, 9], 3),
        ways(
            1_000,
            &[1, 2, 5, 10, 20, 50, 100, 200],
            &mut HashMap::new(),
            0
        )
    );
    let mut m: HashMap<Key, usize> = HashMap::new();
    *m.entry(Key {
        a: 4_000_000_000,
        b: "x".into(),
    })
    .or_insert(1) *= 5_000_000_000;
    for (k, v) in &m {
        println!("{k:?} {v}");
    }
    let seen: HashSet<(usize, usize)> = (1..4).map(|i| (i, i * i * 1_000_000_000)).collect();
    println!(
        "{} {}",
        seen.contains(&(3, 9_000_000_000)),
        seen.contains(&(2, 5))
    );
    let v: Vec<usize> = vec![3_000_000_000, 1, 2];
    let mut s = v.clone();
    s.sort();
    s.dedup();
    println!(
        "{:?} {:?} {:?}",
        s,
        s.binary_search(&3_000_000_000),
        v.iter().copied().min_by_key(|x| x.abs_diff(2_999_999_999))
    );
    let [x, y, z] = [1usize, 2, 3].map(|i| i * 2_147_483_648);
    println!("{x} {y} {z}");
    let text = "3000000000 4 5";
    let mut it = text.split(' ').map(|w| w.parse::<usize>().unwrap());
    let (p, q) = (it.next().unwrap(), it.next().unwrap());
    println!("{}", p * q);
    let nested: Vec<Vec<usize>> = (1..3)
        .map(|i| (1..3).map(|j| i * j * 2_000_000_000).collect())
        .collect();
    println!("{:?} {}", nested, nested.iter().flatten().sum::<usize>());
}
