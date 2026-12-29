#![allow(arithmetic_overflow, overflowing_literals)]
fn count(g: &[Vec<u8>], r: usize, c: usize) -> usize {
    let mut n = 0;
    for (dr, dc) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
        let nr = (r as i32 + dr) as usize;
        let nc = (c as i32 + dc) as usize;
        if nr >= g.len() || nc >= g[0].len() {
            continue;
        }
        if g[nr][nc] == b'#' {
            n += 1;
        }
    }
    n
}
fn wrap(g: &[Vec<u8>], r: usize, c: usize) -> usize {
    let mut n = 0;
    for (dr, dc) in [(usize::MAX, 0), (1, 0), (0, usize::MAX), (0, 1)] {
        let (nr, nc) = (r.wrapping_add(dr), c.wrapping_add(dc));
        if nr < g.len() && nc < g[nr].len() && g[nr][nc] == b'#' {
            n += 1;
        }
    }
    n
}
fn sub(g: &[Vec<u8>], r: usize, c: usize) -> bool {
    let up = r.wrapping_sub(1);
    up < g.len() && g[up][c] == b'#'
}
fn get(g: &[Vec<u8>], r: usize, c: usize) -> Option<u8> {
    g.get(r.wrapping_sub(1))
        .and_then(|row| row.get(c.wrapping_add_signed(-1)))
        .copied()
}
fn signed(g: &[Vec<u8>], r: isize, c: isize) -> bool {
    let (r, c) = (r as usize, c as usize);
    r < g.len() && c < g[0].len() && g[r][c] == b'#'
}
fn main() {
    let g: Vec<Vec<u8>> = ["##.", ".#.", "..#"]
        .iter()
        .map(|l| l.bytes().collect())
        .collect();
    for r in 0..3 {
        for c in 0..3 {
            print!(
                "{}{}{}{}{} ",
                count(&g, r, c),
                wrap(&g, r, c),
                sub(&g, r, c) as u8,
                get(&g, r, c).is_some() as u8,
                signed(&g, r as isize - 1, c as isize - 1) as u8
            );
        }
        println!();
    }
}
