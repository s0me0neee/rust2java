use std::collections::HashMap;
#[derive(Clone, Debug, PartialEq)]
struct P {
    x: i32,
}
#[derive(Clone, Debug)]
struct Pair<A, B> {
    a: A,
    b: B,
}
#[derive(Clone, Debug)]
enum Tree<T> {
    Leaf(T),
    Node(Box<Tree<T>>, Box<Tree<T>>),
}
impl<T: Clone> Tree<T> {
    fn first(&self) -> T {
        match self {
            Tree::Leaf(t) => t.clone(),
            Tree::Node(l, _) => l.first(),
        }
    }
}
fn copies<T: Clone>(v: &Vec<T>, n: usize) -> Vec<Vec<T>> {
    (0..n).map(|_| v.clone()).collect()
}
fn outer<U: Clone>(u: &U) -> Vec<Vec<U>> {
    copies(&vec![u.clone()], 2)
}
fn pick<T: Copy>(v: &[T], i: usize) -> T {
    v[i]
}
#[derive(Clone, Copy, Debug)]
struct C {
    n: i32,
}
struct Dedup<I: Iterator> {
    it: I,
    held: Option<I::Item>,
}
impl<I: Iterator> Dedup<I>
where
    I::Item: Clone,
{
    fn twice(&mut self) -> Option<(I::Item, I::Item)> {
        let x = self.it.next()?;
        self.held = Some(x.clone());
        Some((x.clone(), x))
    }
}
fn group<K: Clone + std::hash::Hash + Eq, V: Clone>(v: &[(K, V)]) -> HashMap<K, Vec<V>> {
    let mut m: HashMap<K, Vec<V>> = HashMap::new();
    for (k, x) in v {
        m.entry(k.clone()).or_default().push(x.clone());
    }
    m
}
fn main() {
    let p = Pair {
        a: P { x: 1 },
        b: 5,
    };
    let mut q = p.clone();
    q.a.x = 2;
    println!("{p:?} {q:?}");
    let t = Tree::Node(
        Box::new(Tree::Leaf(P { x: 3 })),
        Box::new(Tree::Leaf(P { x: 4 })),
    );
    let u = t.clone();
    let mut f = t.first();
    f.x = 30;
    println!("{f:?} {t:?} {u:?}");
    let ints = Tree::Leaf(1);
    println!("{} {:?}", ints.clone().first(), ints);
    let one = P { x: 7 };
    let mut o = outer(&one);
    o[0][0].x = 70;
    println!("{o:?} {one:?}");
    let cs = [C { n: 1 }, C { n: 2 }];
    let mut c = pick(&cs, 0);
    c.n = 100;
    println!("{c:?} {cs:?} {}", pick(&[1, 2], 1));
    let src = vec![P { x: 8 }];
    let mut d = Dedup {
        it: src.into_iter(),
        held: None,
    };
    let (mut a, b) = d.twice().unwrap();
    a.x = 80;
    println!("{a:?} {b:?} {:?}", d.held);
    let kv = vec![("k", P { x: 1 }), ("k", P { x: 2 })];
    let mut g = group(&kv);
    g.get_mut("k").unwrap()[0].x = 9;
    println!("{:?} {:?}", g["k"], kv);
}
