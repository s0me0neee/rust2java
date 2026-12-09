use std::collections::HashSet;
use std::io::{self, BufRead};

type Point = (i32, i32);

fn parse_rocks(lines: &[String]) -> HashSet<Point> {
    let mut rocks = HashSet::new();
    for line in lines {
        let pts: Vec<Point> = line
            .split(" -> ")
            .map(|p| {
                let (x, y) = p.split_once(',').unwrap();
                (x.parse().unwrap(), y.parse().unwrap())
            })
            .collect();
        for w in pts.windows(2) {
            let ((x1, y1), (x2, y2)) = (w[0], w[1]);
            for x in x1.min(x2)..=x1.max(x2) {
                for y in y1.min(y2)..=y1.max(y2) {
                    rocks.insert((x, y));
                }
            }
        }
    }
    rocks
}

fn simulate(rocks: &HashSet<Point>, floor: bool) -> usize {
    let max_y = rocks.iter().map(|&(_, y)| y).max().unwrap();
    let mut filled = rocks.clone();
    let mut count = 0;
    'outer: loop {
        let (mut x, mut y) = (500, 0);
        if filled.contains(&(x, y)) {
            break;
        }
        loop {
            if !floor && y > max_y {
                break 'outer;
            }
            if floor && y == max_y + 1 {
                break;
            }
            if let Some(dx) = [0, -1, 1].into_iter().find(|dx| !filled.contains(&(x + dx, y + 1))) {
                x += dx;
                y += 1;
            } else {
                break;
            }
        }
        filled.insert((x, y));
        count += 1;
    }
    count
}

fn main() {
    let lines: Vec<String> = io::stdin().lock().lines().map_while(Result::ok).collect();
    let rocks = parse_rocks(&lines);
    println!("{} rock cells", rocks.len());
    println!("part 1: {}", simulate(&rocks, false));
    println!("part 2: {}", simulate(&rocks, true));
}
