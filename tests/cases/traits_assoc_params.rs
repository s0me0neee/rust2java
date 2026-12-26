use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::Debug;
trait Graph {
    type Node: Copy + Ord + Debug;
    fn neighbors(&self, n: Self::Node) -> Vec<(Self::Node, u32)>;
    fn bfs(&self, start: Self::Node) -> Vec<Self::Node> {
        let mut seen = BTreeSet::from([start]);
        let mut queue = VecDeque::from([start]);
        let mut order = vec![];
        while let Some(n) = queue.pop_front() {
            order.push(n);
            for (m, _) in self.neighbors(n) { if seen.insert(m) { queue.push_back(m); } }
        }
        order
    }
}
#[derive(Default)]
struct Roads { edges: BTreeMap<char, Vec<(char, u32)>> }
impl Graph for Roads {
    type Node = char;
    fn neighbors(&self, n: char) -> Vec<(char, u32)> { self.edges.get(&n).cloned().unwrap_or_default() }
}
struct Ring(i32);
impl Graph for Ring {
    type Node = i32;
    fn neighbors(&self, n: i32) -> Vec<(i32, u32)> { vec![((n + 1) % self.0, 1)] }
}
fn components<G: Graph>(g: &G, nodes: impl IntoIterator<Item = G::Node>) -> Vec<Vec<G::Node>> {
    let mut seen = BTreeSet::new();
    let mut out = vec![];
    for n in nodes {
        if !seen.contains(&n) {
            let part = g.bfs(n);
            seen.extend(part.iter().copied());
            out.push(part);
        }
    }
    out
}
fn largest<G>(g: &G, at: G::Node) -> Option<G::Node> where G: Graph { g.bfs(at).into_iter().max() }
trait Source { type Out; fn pull(&mut self) -> Option<Self::Out>; }
struct Down(i32);
impl Source for Down {
    type Out = String;
    fn pull(&mut self) -> Option<String> { self.0 -= 1; (self.0 >= 0).then(|| format!("n{}", self.0)) }
}
fn drain<S: Source>(mut s: S) -> Vec<S::Out> { let mut v = vec![]; while let Some(x) = s.pull() { v.push(x); } v }
fn text<S: Source<Out = String>>(s: &mut S) -> usize { s.pull().map_or(0, |t| t.len()) }
fn main() {
    let mut r = Roads::default();
    for (a, b, w) in [('a', 'b', 4), ('b', 'c', 1), ('x', 'y', 2)] {
        r.edges.entry(a).or_default().push((b, w));
        r.edges.entry(b).or_default().push((a, w));
    }
    println!("{:?}", components(&r, r.edges.keys().copied()));
    println!("{:?} {:?}", largest(&r, 'a'), largest(&Ring(4), 2));
    println!("{:?} {:?}", Ring(3).bfs(1), components(&Ring(3), vec![0, 1]));
    println!("{:?} {}", drain(Down(3)), text(&mut Down(12)));
}
