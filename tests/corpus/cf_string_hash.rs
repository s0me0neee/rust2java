use std::io::{self, Read};

const MOD: u64 = 1_000_000_007;
const BASE: u64 = 131;

struct Hasher {
    h: Vec<u64>,
    p: Vec<u64>,
}

impl Hasher {
    fn new(s: &[u8]) -> Hasher {
        let mut h = vec![0; s.len() + 1];
        let mut p = vec![1; s.len() + 1];
        for (i, &c) in s.iter().enumerate() {
            h[i + 1] = (h[i] * BASE + c as u64) % MOD;
            p[i + 1] = p[i] * BASE % MOD;
        }
        Hasher { h, p }
    }

    fn get(&self, l: usize, r: usize) -> u64 {
        (self.h[r] + MOD * MOD - self.h[l] * self.p[r - l]) % MOD
    }
}

fn count_distinct(s: &str, len: usize) -> usize {
    let hs = Hasher::new(s.as_bytes());
    let mut v: Vec<u64> = (0..=s.len() - len).map(|i| hs.get(i, i + len)).collect();
    v.sort_unstable();
    v.dedup();
    v.len()
}

fn longest_repeat(s: &str) -> usize {
    let hs = Hasher::new(s.as_bytes());
    let (mut lo, mut hi) = (0, s.len());
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let mut seen = std::collections::HashSet::new();
        let found = (0..=s.len() - mid).any(|i| !seen.insert(hs.get(i, i + mid)));
        if found { lo = mid } else { hi = mid - 1 }
    }
    lo
}

fn main() {
    let mut inp = String::new();
    io::stdin().read_to_string(&mut inp).unwrap();
    let mut words = inp.split_whitespace();
    let s = words.next().unwrap();
    for w in words {
        let k: usize = w.parse().unwrap();
        if k == 0 || k > s.len() {
            println!("k={k}: -");
        } else {
            println!("k={k}: {}", count_distinct(s, k));
        }
    }
    println!("longest repeat: {}", longest_repeat(s));
    let pal = s.chars().rev().collect::<String>() == s;
    println!("palindrome: {pal}");
}
