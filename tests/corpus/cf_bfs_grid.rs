use std::collections::VecDeque;
use std::io::{stdin, BufRead};

const DIRS: [(i32, i32); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];

fn main() {
    let lines: Vec<String> = stdin().lock().lines().map(|l| l.unwrap()).collect();
    let dims: Vec<usize> = lines[0].split(' ').map(|x| x.parse().unwrap()).collect();
    let (h, w) = (dims[0], dims[1]);
    let grid: Vec<&[u8]> = lines[1..=h].iter().map(|l| l.as_bytes()).collect();
    let mut start = (0, 0);
    let mut goal = (0, 0);
    for (r, row) in grid.iter().enumerate() {
        for (c, &ch) in row.iter().enumerate() {
            if ch == b'S' {
                start = (r, c);
            } else if ch == b'G' {
                goal = (r, c);
            }
        }
    }
    let mut dist = vec![vec![usize::MAX; w]; h];
    let mut q = VecDeque::new();
    dist[start.0][start.1] = 0;
    q.push_back(start);
    while let Some((r, c)) = q.pop_front() {
        for (dr, dc) in DIRS {
            let nr = r as i32 + dr;
            let nc = c as i32 + dc;
            if nr < 0 || nc < 0 || nr >= h as i32 || nc >= w as i32 {
                continue;
            }
            let (nr, nc) = (nr as usize, nc as usize);
            if grid[nr][nc] != b'#' && dist[nr][nc] == usize::MAX {
                dist[nr][nc] = dist[r][c] + 1;
                q.push_back((nr, nc));
            }
        }
    }
    let reachable = dist.iter().flatten().filter(|&&d| d != usize::MAX).count();
    match dist[goal.0][goal.1] {
        usize::MAX => println!("-1"),
        d => println!("{d}"),
    }
    println!("{reachable} cells reachable");
    for row in &dist {
        let s: String = row
            .iter()
            .map(|&d| if d == usize::MAX { '.' } else { char::from_digit((d % 10) as u32, 10).unwrap() })
            .collect();
        println!("{s}");
    }
}
