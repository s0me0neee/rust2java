use std::cmp::{Ordering, Reverse};
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Pos {
    row: i16,
    col: i16,
}

impl Pos {
    const DIRS: [(i16, i16); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];

    fn neighbours(self) -> impl Iterator<Item = Pos> {
        Self::DIRS.iter().map(move |&(dr, dc)| Pos { row: self.row + dr, col: self.col + dc })
    }

    fn manhattan(&self, other: &Pos) -> u32 {
        (self.row.abs_diff(other.row) + self.col.abs_diff(other.col)) as u32
    }
}

#[derive(PartialEq, Eq)]
struct Candidate {
    estimate: u32,
    cost: u32,
    pos: Pos,
}

impl Ord for Candidate {
    fn cmp(&self, other: &Self) -> Ordering {
        other.estimate.cmp(&self.estimate).then_with(|| self.cost.cmp(&other.cost)).then_with(|| other.pos.cmp(&self.pos))
    }
}
impl PartialOrd for Candidate {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone)]
struct Grid {
    cells: Vec<Vec<u8>>,
    start: Pos,
    goal: Pos,
}

impl Grid {
    fn parse(text: &str) -> Option<Grid> {
        let cells: Vec<Vec<u8>> = text.lines().map(|l| l.bytes().collect()).collect();
        let find = |target: u8| {
            cells.iter().enumerate().find_map(|(r, row)| {
                let c = row.iter().position(|&b| b == target)?;
                Some(Pos { row: r as i16, col: c as i16 })
            })
        };
        let start = find(b'S')?;
        let goal = find(b'G')?;
        Some(Grid { cells, start, goal })
    }

    fn cost(&self, pos: Pos) -> Option<u32> {
        let row = usize::try_from(pos.row).ok()?;
        let col = usize::try_from(pos.col).ok()?;
        match *self.cells.get(row)?.get(col)? {
            b'#' => None,
            d @ b'1'..=b'9' => Some((d - b'0') as u32),
            _ => Some(1),
        }
    }

    fn astar(&self) -> Option<(u32, Vec<Pos>, usize)> {
        let mut open = BinaryHeap::new();
        let mut best: HashMap<Pos, u32> = HashMap::from([(self.start, 0)]);
        let mut came: HashMap<Pos, Pos> = HashMap::new();
        let mut closed = HashSet::new();
        open.push(Candidate { estimate: self.start.manhattan(&self.goal), cost: 0, pos: self.start });
        while let Some(Candidate { cost, pos, .. }) = open.pop() {
            if !closed.insert(pos) {
                continue;
            }
            if pos == self.goal {
                let mut path = vec![pos];
                while let Some(&prev) = came.get(path.last().unwrap()) {
                    path.push(prev);
                }
                path.reverse();
                return Some((cost, path, closed.len()));
            }
            for next in pos.neighbours() {
                let Some(step) = self.cost(next) else { continue };
                let total = cost + step;
                if best.get(&next).map_or(true, |&old| total < old) {
                    best.insert(next, total);
                    came.insert(next, pos);
                    open.push(Candidate { estimate: total + next.manhattan(&self.goal), cost: total, pos: next });
                }
            }
        }
        None
    }

    fn dijkstra(&self) -> HashMap<Pos, u32> {
        let mut dist = HashMap::new();
        let mut heap = BinaryHeap::from([Reverse((0u32, self.start))]);
        while let Some(Reverse((d, pos))) = heap.pop() {
            if dist.contains_key(&pos) {
                continue;
            }
            dist.insert(pos, d);
            heap.extend(pos.neighbours().filter_map(|n| self.cost(n).map(|c| Reverse((d + c, n)))));
        }
        dist
    }

    fn components(&self) -> Vec<usize> {
        let mut seen: HashSet<Pos> = HashSet::new();
        let mut sizes = Vec::new();
        for (r, row) in self.cells.iter().enumerate() {
            for c in 0..row.len() {
                let origin = Pos { row: r as i16, col: c as i16 };
                if self.cost(origin).is_none() || !seen.insert(origin) {
                    continue;
                }
                let mut queue = VecDeque::from(vec![origin]);
                let mut size = 0;
                while let Some(p) = queue.pop_front() {
                    size += 1;
                    for n in p.neighbours() {
                        if self.cost(n).is_some() && seen.insert(n) {
                            queue.push_back(n);
                        }
                    }
                }
                sizes.push(size);
            }
        }
        sizes.sort_unstable_by(|a, b| b.cmp(a));
        sizes
    }
}

const MAP: &str = "\
S.#......#
..#.##.#.#
.9..#..#.#
.##.#.##..
....#..8.G
####.#.#..
.#...#.#.#";

fn main() {
    let grid = Grid::parse(MAP).expect("map");
    let (cost, path, expanded) = grid.astar().unwrap();
    println!("cost {cost} steps {} expanded>0 {}", path.len() - 1, expanded > 0);
    let mut drawn = grid.cells.clone();
    for p in &path[1..path.len() - 1] {
        drawn[p.row as usize][p.col as usize] = b'*';
    }
    for row in drawn {
        println!("{}", String::from_utf8(row).unwrap());
    }
    let dist = grid.dijkstra();
    println!("reachable {} farthest {:?}", dist.len(), dist.values().max());
    assert_eq!(dist[&grid.goal], cost);
    println!("{:?}", grid.components());
    let mut blocked = grid.clone();
    blocked.cells[4][8] = b'#';
    blocked.cells[3][8] = b'#';
    blocked.cells[5][8] = b'#';
    println!("{:?}", blocked.astar().map(|(c, ..)| c));
    println!("{}", Grid::parse("S..").is_none());
}
