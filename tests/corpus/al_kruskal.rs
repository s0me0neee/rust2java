use std::collections::BTreeMap;
use std::io::{self, Read};
use std::num::ParseIntError;

#[derive(Debug)]
enum InputError {
    Number(ParseIntError),
    Missing(&'static str),
    BadNode { edge: usize, node: usize },
}

impl From<ParseIntError> for InputError {
    fn from(e: ParseIntError) -> Self {
        InputError::Number(e)
    }
}

impl std::fmt::Display for InputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InputError::Number(e) => write!(f, "bad number: {e}"),
            InputError::Missing(what) => write!(f, "missing {what}"),
            InputError::BadNode { edge, node } => write!(f, "edge {edge} uses node {node}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Edge {
    weight: i64,
    from: usize,
    to: usize,
}

struct DisjointSet {
    parent: Vec<usize>,
    size: Vec<usize>,
    sets: usize,
}

impl DisjointSet {
    fn new(n: usize) -> Self {
        DisjointSet { parent: (0..n).collect(), size: vec![1; n], sets: n }
    }

    fn find(&mut self, x: usize) -> usize {
        if self.parent[x] != x {
            self.parent[x] = self.find(self.parent[x]);
        }
        self.parent[x]
    }

    fn union(&mut self, a: usize, b: usize) -> bool {
        let (mut a, mut b) = (self.find(a), self.find(b));
        if a == b {
            return false;
        }
        if self.size[a] < self.size[b] {
            std::mem::swap(&mut a, &mut b);
        }
        self.parent[b] = a;
        self.size[a] += self.size[b];
        self.sets -= 1;
        true
    }

    fn groups(&mut self) -> Vec<Vec<usize>> {
        let mut by_root: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for x in 0..self.parent.len() {
            let root = self.find(x);
            by_root.entry(root).or_default().push(x);
        }
        let mut groups: Vec<Vec<usize>> = by_root.into_values().collect();
        groups.sort_by_key(|g| (std::cmp::Reverse(g.len()), g[0]));
        groups
    }
}

struct Case {
    nodes: usize,
    edges: Vec<Edge>,
}

fn read_case<'a>(words: &mut impl Iterator<Item = &'a str>) -> Result<Option<Case>, InputError> {
    let nodes: usize = match words.next() {
        Some(w) => w.parse()?,
        None => return Ok(None),
    };
    let count: usize = words.next().ok_or(InputError::Missing("edge count"))?.parse()?;
    let mut edges = Vec::with_capacity(count);
    for i in 0..count {
        let mut field = |name| words.next().ok_or(InputError::Missing(name));
        let from: usize = field("from")?.parse()?;
        let to: usize = field("to")?.parse()?;
        let weight: i64 = field("weight")?.parse()?;
        if let Some(&node) = [from, to].iter().find(|&&n| n >= nodes) {
            return Err(InputError::BadNode { edge: i, node });
        }
        edges.push(Edge { weight, from, to });
    }
    Ok(Some(Case { nodes, edges }))
}

fn spanning_forest(case: &Case) -> (i64, Vec<Edge>, DisjointSet) {
    let mut edges = case.edges.clone();
    edges.sort();
    let mut set = DisjointSet::new(case.nodes);
    let chosen: Vec<Edge> = edges.into_iter().filter(|e| set.union(e.from, e.to)).collect();
    (chosen.iter().map(|e| e.weight).sum(), chosen, set)
}

fn main() -> Result<(), InputError> {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).expect("stdin");
    let mut words = input.split_ascii_whitespace();
    let mut number = 0;
    while let Some(case) = read_case(&mut words)? {
        number += 1;
        let (cost, chosen, mut set) = spanning_forest(&case);
        println!("case {number}: cost {cost}, {} edges, {} trees", chosen.len(), set.sets);
        for Edge { weight, from, to } in &chosen {
            print!(" {from}-{to}:{weight}");
        }
        println!();
        println!(" {:?}", set.groups());
        let heaviest = chosen.iter().max_by_key(|e| e.weight);
        println!(" {:?}", heaviest.map(|e| (e.from.min(e.to), e.from.max(e.to))));
    }
    Ok(())
}
