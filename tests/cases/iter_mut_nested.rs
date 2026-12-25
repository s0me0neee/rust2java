fn main() {
    let mut grid = vec![vec![0u8; 3]; 2];
    for (y, row) in grid.iter_mut().enumerate() {
        for (x, c) in row.iter_mut().enumerate() {
            if (x + y) % 2 == 0 {
                *c = b'#';
            }
        }
    }
    let r = &mut grid[1];
    r[0] = 1;
    let c = &mut r[1];
    *c += 1;
    println!("{grid:?}");
    let mut it = grid.iter_mut();
    if let Some(f) = it.next() {
        f[0] = 9;
    }
    if let Some(f) = it.next() {
        f.clear();
    }
    println!("{grid:?}");
}
