use std::io::{self, BufRead, BufWriter, Write};

struct Scanner<R> {
    reader: R,
    buffer: Vec<String>,
}

impl<R: BufRead> Scanner<R> {
    fn new(reader: R) -> Self {
        Self { reader, buffer: Vec::new() }
    }

    fn next<T: std::str::FromStr>(&mut self) -> T {
        loop {
            if let Some(token) = self.buffer.pop() {
                return token.parse().ok().expect("parse failed");
            }
            let mut line = String::new();
            self.reader.read_line(&mut line).expect("read failed");
            self.buffer = line.split_whitespace().rev().map(String::from).collect();
        }
    }
}

fn main() {
    let stdin = io::stdin();
    let mut sc = Scanner::new(stdin.lock());
    let out = io::stdout();
    let mut out = BufWriter::new(out.lock());
    let t: usize = sc.next();
    for case in 1..=t {
        let n: usize = sc.next();
        let k: i64 = sc.next();
        let a: Vec<i64> = (0..n).map(|_| sc.next()).collect();
        let big = a.iter().filter(|&&x| x >= k).count();
        let sum: i64 = a.iter().sum();
        let best = *a.iter().max().unwrap();
        if big * 2 > n {
            writeln!(out, "Case #{}: YES {} {}", case, sum, best).unwrap();
        } else {
            writeln!(out, "Case #{}: NO {}", case, n - big).unwrap();
        }
    }
}
