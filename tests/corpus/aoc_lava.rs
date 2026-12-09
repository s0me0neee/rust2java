use std::collections::{HashSet, VecDeque};
use std::io::{self, BufRead};

type Cube = [i32; 3];

const SIDES: [Cube; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

fn neighbors(c: Cube) -> impl Iterator<Item = Cube> {
    SIDES.iter().map(move |d| [c[0] + d[0], c[1] + d[1], c[2] + d[2]])
}

fn main() {
    let cubes: HashSet<Cube> = io::stdin()
        .lock()
        .lines()
        .map(|l| {
            let v: Vec<i32> = l.unwrap().split(',').map(|x| x.parse().unwrap()).collect();
            [v[0], v[1], v[2]]
        })
        .collect();
    let surface = cubes
        .iter()
        .flat_map(|&c| neighbors(c))
        .filter(|n| !cubes.contains(n))
        .count();
    println!("part 1: {surface}");

    let lo = cubes.iter().flat_map(|c| c.iter().copied()).min().unwrap() - 1;
    let hi = cubes.iter().flat_map(|c| c.iter().copied()).max().unwrap() + 1;
    let mut outside = HashSet::new();
    let mut queue = VecDeque::from([[lo; 3]]);
    outside.insert([lo; 3]);
    let mut exterior = 0;
    while let Some(c) = queue.pop_front() {
        for n in neighbors(c) {
            if n.iter().any(|&v| v < lo || v > hi) {
                continue;
            }
            if cubes.contains(&n) {
                exterior += 1;
            } else if outside.insert(n) {
                queue.push_back(n);
            }
        }
    }
    println!("part 2: {exterior}");
    println!("air pockets: {}", (hi - lo + 1).pow(3) as usize - outside.len() - cubes.len());
}
