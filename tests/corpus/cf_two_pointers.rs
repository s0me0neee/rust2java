use std::io::{stdin, stdout, BufWriter, Write};

fn read_line() -> String {
    let mut s = String::new();
    stdin().read_line(&mut s).unwrap();
    s
}

fn read_vec<T: std::str::FromStr>() -> Vec<T>
where
    T::Err: std::fmt::Debug,
{
    read_line().split_whitespace().map(|x| x.parse().unwrap()).collect()
}

fn longest_at_most(a: &[u32], limit: u64) -> (usize, usize) {
    let mut best = (0, 0);
    let mut sum = 0u64;
    let mut l = 0;
    for r in 0..a.len() {
        sum += a[r] as u64;
        while sum > limit {
            sum -= a[l] as u64;
            l += 1;
        }
        if r + 1 - l > best.1 - best.0 {
            best = (l, r + 1);
        }
    }
    best
}

fn count_pairs(sorted: &[u32], target: u32) -> usize {
    let (mut i, mut j) = (0, sorted.len());
    let mut cnt = 0;
    while i < j {
        if sorted[i] + sorted[j - 1] <= target {
            cnt += j - 1 - i;
            i += 1;
        } else {
            j -= 1;
        }
    }
    cnt
}

fn main() {
    let out = &mut BufWriter::new(stdout());
    let t: usize = read_line().trim().parse().unwrap();
    for _ in 0..t {
        let nl: Vec<u64> = read_vec();
        let limit = nl[1];
        let a: Vec<u32> = read_vec();
        assert_eq!(a.len() as u64, nl[0]);
        let (l, r) = longest_at_most(&a, limit);
        let mut s = a.clone();
        s.sort();
        writeln!(out, "{} [{}..{}) {:?} pairs={}", r - l, l, r, &a[l..r], count_pairs(&s, limit as u32)).unwrap();
    }
}
