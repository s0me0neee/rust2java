use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt;
#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(usize),
    Op(char),
}
fn lex(s: &str) -> Vec<Tok> {
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut out = vec![];
    while i < cs.len() {
        if cs[i].is_ascii_digit() {
            let mut n = 0;
            while i < cs.len() && cs[i].is_ascii_digit() {
                n = n * 10 + cs[i].to_digit(10).unwrap() as usize;
                i += 1;
            }
            out.push(Tok::Num(n));
        } else {
            if cs[i] != ' ' {
                out.push(Tok::Op(cs[i]));
            }
            i += 1;
        }
    }
    out
}
fn eval(t: &[Tok]) -> Option<usize> {
    let mut acc = match t.first()? {
        Tok::Num(n) => *n,
        _ => return None,
    };
    for p in t[1..].chunks(2) {
        if let [Tok::Op(o), Tok::Num(n)] = p {
            acc = match o {
                '+' => acc.checked_add(*n)?,
                '*' => acc.checked_mul(*n)?,
                '-' => acc.checked_sub(*n)?,
                _ => return None,
            };
        }
    }
    Some(acc)
}
struct Node {
    val: usize,
    kids: Vec<Node>,
}
impl Node {
    fn sum(&self) -> usize {
        self.val + self.kids.iter().map(Node::sum).sum::<usize>()
    }
    fn depth(&self) -> usize {
        1 + self.kids.iter().map(|k| k.depth()).max().unwrap_or(0)
    }
}
struct Counter {
    hits: Cell<usize>,
    log: RefCell<Vec<usize>>,
}
impl Counter {
    fn hit(&self, n: usize) {
        self.hits.set(self.hits.get() + n);
        self.log.borrow_mut().push(n * n);
    }
}
struct Bytes(usize);
impl fmt::Display for Bytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0 >= 1 << 30 {
            write!(f, "{:.1}G", self.0 as f64 / (1usize << 30) as f64)
        } else {
            write!(f, "{}B", self.0)
        }
    }
}
fn swap_max(a: &mut usize, b: &mut usize) {
    if *a < *b {
        std::mem::swap(a, b);
    }
    *a *= 2;
}
fn main() {
    println!("{:?} {:?}", lex("12 + 3"), eval(&lex("99999 * 99999 + 7")));
    println!(
        "{:?} {:?}",
        eval(&lex("1 - 2")),
        eval(&lex("99999999999 * 99999999999"))
    );
    let n = Node {
        val: 2_000_000_000,
        kids: vec![
            Node {
                val: 2_000_000_000,
                kids: vec![],
            },
            Node {
                val: 1,
                kids: vec![],
            },
        ],
    };
    println!("{} {}", n.sum(), n.depth());
    let c = Counter {
        hits: Cell::new(0),
        log: RefCell::new(vec![]),
    };
    c.hit(3);
    c.hit(60_000);
    println!("{} {:?}", c.hits.get(), c.log.borrow());
    println!("{} {}", Bytes(5 << 30), Bytes(12));
    let (mut x, mut y) = (1_500_000_000usize, 1_600_000_000usize);
    swap_max(&mut x, &mut y);
    println!("{x} {y}");
    let mut by: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
    for w in ["a", "bb", "cc"] {
        by.entry(w.len() * 3_000_000_000).or_default().push(w);
    }
    println!(
        "{:?} {:?} {}",
        by,
        by.range(3_000_000_001..).next(),
        by.contains_key(&6_000_000_000)
    );
    let s: BTreeSet<usize> = (1..=4).map(|i| i * i * 1_000_000_000).collect();
    println!(
        "{:?} {:?} {}",
        s,
        s.range(..5_000_000_000).last(),
        s.contains(&9_000_000_000)
    );
    let hs: HashSet<usize> = [1usize, 2].iter().map(|x| x * 4_000_000_000).collect();
    let mut hv: Vec<_> = hs.into_iter().collect();
    hv.sort_unstable_by(|a, b| b.cmp(a));
    println!("{hv:?}");
    let mut arr = [[0usize; 3]; 2];
    arr[1][2] = 3_000_000_000;
    arr[0][1] += arr[1][2] * 2;
    println!("{arr:?}");
    let mut it = [5usize, 6].iter().scan(1usize, |acc, x| {
        *acc *= x * 100_000;
        Some(*acc)
    });
    println!("{:?} {:?} {:?}", it.next(), it.next(), it.next());
    let (even, odd): (Vec<usize>, Vec<usize>) = (1..=6usize)
        .map(|x| x * 1_000_000_000)
        .partition(|x| x % 4 == 0);
    println!("{even:?} {odd:?}");
    let label = |n: usize| -> String {
        if n > 5_000_000_000 {
            "huge".into()
        } else {
            n.to_string()
        }
    };
    println!("{} {}", label(3_000_000_000 * 2), label(7));
    let mut fact = vec![1usize];
    for i in 1..=20 {
        let p = fact[i - 1] * i;
        fact.push(p);
    }
    println!(
        "{} {}",
        fact[20],
        fact.iter()
            .rev()
            .take(2)
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join("/")
    );
    let choose = |n: usize, k: usize| fact[n] / (fact[k] * fact[n - k]);
    println!("{}", choose(20, 10));
}
