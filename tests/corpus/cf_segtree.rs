use std::io::{self, Read, Write};

struct SegTree {
    n: usize,
    t: Vec<i64>,
}

impl SegTree {
    fn new(a: &[i64]) -> Self {
        let n = a.len().next_power_of_two();
        let mut t = vec![0; 2 * n];
        t[n..n + a.len()].copy_from_slice(a);
        for i in (1..n).rev() {
            t[i] = t[2 * i] + t[2 * i + 1];
        }
        SegTree { n, t }
    }

    fn set(&mut self, mut i: usize, v: i64) {
        i += self.n;
        self.t[i] = v;
        while i > 1 {
            i /= 2;
            self.t[i] = self.t[2 * i] + self.t[2 * i + 1];
        }
    }

    // sum over [l, r)
    fn query(&self, mut l: usize, mut r: usize) -> i64 {
        let mut res = 0;
        l += self.n;
        r += self.n;
        while l < r {
            if l & 1 == 1 {
                res += self.t[l];
                l += 1;
            }
            if r & 1 == 1 {
                r -= 1;
                res += self.t[r];
            }
            l >>= 1;
            r >>= 1;
        }
        res
    }
}

fn main() {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let mut it = input.split_ascii_whitespace().map(|x| x.parse::<i64>().unwrap());
    let n = it.next().unwrap() as usize;
    let q = it.next().unwrap() as usize;
    let a: Vec<i64> = (0..n).map(|_| it.next().unwrap()).collect();
    let mut st = SegTree::new(&a);
    let stdout = io::stdout();
    let mut w = io::BufWriter::new(stdout.lock());
    for _ in 0..q {
        let kind = it.next().unwrap();
        let x = it.next().unwrap();
        let y = it.next().unwrap();
        match kind {
            1 => st.set(x as usize - 1, y),
            2 => writeln!(w, "{}", st.query(x as usize - 1, y as usize)).unwrap(),
            _ => unreachable!(),
        }
    }
    w.flush().unwrap();
}
