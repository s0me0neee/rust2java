// Gaps found by the ex_/aoc_ corpus batch.
use std::cmp::Ordering;

fn bump(p: &mut usize) -> usize {
    *p += 1;
    *p
}

struct S {
    a: i32,
    b: i32,
}

fn pair() -> (i32, String) {
    (7, "seven".to_string())
}

// A hand-written `Ord` on an enum with data.
#[derive(Debug, PartialEq, Eq)]
enum Tree {
    Leaf(u32),
    Node(Vec<Tree>),
}

impl Ord for Tree {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Tree::Leaf(a), Tree::Leaf(b)) => a.cmp(b),
            (Tree::Node(a), Tree::Node(b)) => a.cmp(b),
            (Tree::Leaf(_), Tree::Node(_)) => Ordering::Less,
            (Tree::Node(_), Tree::Leaf(_)) => Ordering::Greater,
        }
    }
}

impl PartialOrd for Tree {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn main() {
    // `&mut` to a temporary.
    let x = bump(&mut 0);
    let y = bump(&mut (x + 5));
    println!("{x} {y}");

    // Destructuring assignment.
    let (mut dr, mut dc) = (0, 1);
    (dr, dc) = (dc, -dr);
    let mut s = S { a: 1, b: 2 };
    (s.a, s.b) = (s.b, s.a);
    let mut v = vec![1, 2, 3];
    (v[0], v[2]) = (v[2], v[0]);
    let w;
    let z;
    (w, z) = (dr * 10, "q");
    let (mut p, mut q) = (1u64, 1u64);
    for _ in 0..10 {
        (p, q) = (q, p + q);
    }
    [dr, dc] = [dc, dr];
    let (n, name);
    (n, name) = pair();
    let mut t = 0;
    (_, t) = (bump(&mut 1), t + 3);
    println!("{dr} {dc} {} {} {:?} {w} {z} {p} {n} {name} {t}", s.a, s.b, v);

    let mut trees = vec![Tree::Node(vec![Tree::Leaf(2)]), Tree::Leaf(9), Tree::Node(vec![]), Tree::Leaf(1)];
    trees.sort();
    println!("{:?} {}", trees, Tree::Leaf(3) < Tree::Node(vec![]));

    // A product of usize values that Java widens to long.
    let idx = [2usize, 5, 7];
    let mut key = idx.iter().map(|i| i + 1).product::<usize>();
    key += 1;
    let small: u32 = [2u32, 3, 4].iter().product();
    println!("{key} {small}");
}
