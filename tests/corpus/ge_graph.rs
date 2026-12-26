use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque};
use std::fmt::Debug;

trait Graph {
    type Node: Copy + Ord + Debug;

    fn neighbors(&self, n: Self::Node) -> Vec<(Self::Node, u32)>;

    fn bfs(&self, start: Self::Node) -> Vec<Self::Node> {
        let mut seen = BTreeSet::from([start]);
        let mut queue = VecDeque::from([start]);
        let mut order = Vec::new();
        while let Some(n) = queue.pop_front() {
            order.push(n);
            for (m, _) in self.neighbors(n) {
                if seen.insert(m) {
                    queue.push_back(m);
                }
            }
        }
        order
    }

    fn shortest(&self, start: Self::Node, goal: Self::Node) -> Option<(u32, Vec<Self::Node>)> {
        let mut best: BTreeMap<Self::Node, (u32, Option<Self::Node>)> = BTreeMap::new();
        let mut heap = BinaryHeap::new();
        heap.push(Reverse((0, start)));
        best.insert(start, (0, None));
        while let Some(Reverse((cost, n))) = heap.pop() {
            if n == goal {
                let mut path = vec![n];
                let mut cur = n;
                while let Some(&(_, Some(prev))) = best.get(&cur) {
                    path.push(prev);
                    cur = prev;
                }
                path.reverse();
                return Some((cost, path));
            }
            if best.get(&n).is_some_and(|&(b, _)| b < cost) {
                continue;
            }
            for (m, w) in self.neighbors(n) {
                let next = cost + w;
                let better = match best.get(&m) {
                    None => true,
                    Some((old, _)) => next < *old,
                };
                if better {
                    best.insert(m, (next, Some(n)));
                    heap.push(Reverse((next, m)));
                }
            }
        }
        None
    }
}

#[derive(Default)]
struct Roads {
    edges: BTreeMap<char, Vec<(char, u32)>>,
}

impl Roads {
    fn link(mut self, a: char, b: char, w: u32) -> Self {
        self.edges.entry(a).or_default().push((b, w));
        self.edges.entry(b).or_default().push((a, w));
        self
    }
}

impl Graph for Roads {
    type Node = char;
    fn neighbors(&self, n: char) -> Vec<(char, u32)> {
        self.edges.get(&n).cloned().unwrap_or_default()
    }
}

struct Maze<'m> {
    rows: Vec<&'m [u8]>,
}

impl<'m> Maze<'m> {
    fn new(text: &'m str) -> Self {
        Maze { rows: text.lines().map(str::as_bytes).collect() }
    }

    fn find(&self, b: u8) -> Option<(usize, usize)> {
        self.rows.iter().enumerate().find_map(|(r, row)| row.iter().position(|&x| x == b).map(|c| (r, c)))
    }
}

impl Graph for Maze<'_> {
    type Node = (usize, usize);
    fn neighbors(&self, (r, c): (usize, usize)) -> Vec<((usize, usize), u32)> {
        let around = [(r.wrapping_sub(1), c), (r + 1, c), (r, c.wrapping_sub(1)), (r, c + 1)];
        around
            .into_iter()
            .filter_map(|(r, c)| {
                let cell = *self.rows.get(r)?.get(c)?;
                match cell {
                    b'#' => None,
                    b'~' => Some(((r, c), 5)),
                    _ => Some(((r, c), 1)),
                }
            })
            .collect()
    }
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

fn main() {
    let roads = Roads::default().link('a', 'b', 4).link('a', 'c', 1).link('c', 'b', 2).link('b', 'd', 5).link('x', 'y', 1);
    println!("{:?}", roads.bfs('a'));
    println!("{:?}", roads.shortest('a', 'd'));
    println!("{:?}", roads.shortest('a', 'y'));
    println!("{:?}", components(&roads, roads.edges.keys().copied()));
    let maze = Maze::new("S.#...\n..#.#.\n.~~.#E\n###...");
    let (s, e) = (maze.find(b'S').unwrap(), maze.find(b'E').unwrap());
    match maze.shortest(s, e) {
        Some((cost, path)) => {
            println!("cost {cost}, {} steps", path.len() - 1);
            println!("{}", path.iter().map(|(r, c)| format!("{r}{c}")).collect::<Vec<_>>().join(">"));
        }
        None => println!("no way out"),
    }
    println!("{} reachable", maze.bfs(s).len());
}
