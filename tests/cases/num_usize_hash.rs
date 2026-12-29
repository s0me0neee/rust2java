use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
struct Table {
    buckets: Vec<Vec<(String, u32)>>,
    size: usize,
}
impl Table {
    fn hash(k: &str) -> u64 {
        let mut h: u64 = 14695981039346656037;
        for b in k.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(1099511628211);
        }
        h
    }
    fn slot(&self, k: &str) -> usize {
        (Self::hash(k) as usize) % self.buckets.len()
    }
    fn put(&mut self, k: &str, v: u32) {
        let i = self.slot(k);
        self.buckets[i].push((k.to_string(), v));
        self.size += 1;
    }
}
fn uhash(s: &str) -> usize {
    let mut h = 5381usize;
    for c in s.chars() {
        h = h.wrapping_mul(33) ^ (c as usize);
    }
    h
}
fn fnv(s: &str) -> usize {
    let mut h: usize = 0xcbf29ce484222325;
    for b in s.bytes() {
        h = (h ^ b as usize).wrapping_mul(0x100000001b3);
    }
    h
}
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() as usize) % n
    }
    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.next() % (hi - lo) as u64) as i32
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}
fn main() {
    let mut t = Table {
        buckets: vec![Vec::new(); 8],
        size: 0,
    };
    for (i, w) in ["apple", "pear", "fig", "kiwi", "plum", "lime"]
        .iter()
        .enumerate()
    {
        t.put(w, i as u32);
    }
    println!("{:?} {}", t.buckets, t.size);
    println!(
        "{} {} {}",
        uhash("hello world, this is long"),
        uhash("hello world, this is long") % 10,
        fnv("abc")
    );
    println!("{}", fnv("hello") % 16);
    let mut r = Rng(42);
    let v: Vec<usize> = (0..6).map(|_| r.below(10)).collect();
    println!("{v:?} {} {:.6}", r.range(-5, 5), r.unit());
    println!("{} {}", usize::MAX, !0usize);
    let mut best = usize::MAX;
    for x in [5usize, 3, 9] {
        best = best.min(x);
    }
    println!("{best}");
    println!("{}", 0usize.wrapping_sub(1));
    let d = 3usize.wrapping_add(usize::MAX);
    println!("{d}");
}
