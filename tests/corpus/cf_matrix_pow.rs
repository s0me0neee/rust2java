use std::io::{self, BufRead};

const MD: u64 = 1_000_000_007;
type Mat = [[u64; 2]; 2];

fn mul(a: &Mat, b: &Mat) -> Mat {
    let mut c = [[0; 2]; 2];
    for i in 0..2 {
        for j in 0..2 {
            for k in 0..2 {
                c[i][j] = (c[i][j] + a[i][k] * b[k][j]) % MD;
            }
        }
    }
    c
}

fn mat_pow(mut base: Mat, mut e: u64) -> Mat {
    let mut res: Mat = [[1, 0], [0, 1]];
    while e > 0 {
        if e & 1 == 1 {
            res = mul(&res, &base);
        }
        base = mul(&base, &base);
        e >>= 1;
    }
    res
}

fn fib(n: u64) -> u64 {
    if n == 0 {
        return 0;
    }
    mat_pow([[1, 1], [1, 0]], n - 1)[0][0]
}

fn main() {
    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let n: u64 = match line.parse() {
            Ok(v) => v,
            Err(e) => {
                println!("bad input {:?}: {}", line, e);
                continue;
            }
        };
        let f = fib(n);
        println!("F({n}) mod p = {f}{}", if f % 2 == 0 { " (even)" } else { "" });
    }
    let m = mat_pow([[2, 0], [1, 3]], 10);
    println!("{:?}", m);
}
