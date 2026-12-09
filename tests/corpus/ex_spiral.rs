fn spiral_matrix(size: u32) -> Vec<Vec<u32>> {
    let n = size as usize;
    let mut m = vec![vec![0; n]; n];
    let (mut r, mut c) = (0i32, 0i32);
    let (mut dr, mut dc) = (0i32, 1i32);
    for k in 1..=size * size {
        m[r as usize][c as usize] = k;
        let (nr, nc) = (r + dr, c + dc);
        let blocked = nr < 0 || nc < 0 || nr >= n as i32 || nc >= n as i32 || m[nr as usize][nc as usize] != 0;
        if blocked {
            (dr, dc) = (dc, -dr);
        }
        r += dr;
        c += dc;
    }
    m
}

fn render(m: &[Vec<u32>]) -> String {
    let width = m.iter().flatten().max().map_or(1, |v| v.to_string().len());
    m.iter()
        .map(|row| row.iter().map(|v| format!("{v:>width$}")).collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n")
}

fn main() {
    for size in [0, 1, 2, 4] {
        println!("size {size}: {:?}", spiral_matrix(size));
    }
    println!("{}", render(&spiral_matrix(5)));
    let diag: u32 = (0..5).map(|i| spiral_matrix(5)[i][i]).sum();
    println!("diagonal sum {diag}");
}
