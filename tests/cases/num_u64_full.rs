#![allow(arithmetic_overflow, overflowing_literals)]
use std::collections::{BTreeMap, HashMap};
fn next(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}
fn fnv(t: &str) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in t.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
fn main() {
    let big: u64 = 18_000_000_000_000_000_000;
    println!("{} {} {}", big, big / 7, big % 1000);
    println!("{} {} {:?}", big > 5, big.max(5), [big, 1].iter().max());
    let mut s = 88172645463325252u64;
    let r: Vec<u64> = (0..4).map(|_| next(&mut s)).collect();
    println!("{r:?}");
    println!("{}", r.iter().map(|x| x % 100).sum::<u64>());
    println!("{} {}", fnv("hello"), fnv("hello") % 16);
    let b = (fnv("abc") % 8) as usize;
    println!("{b}");
    println!("{} {:e}", big as f64, 1.5e10);
    println!("{:?} {:?}", big.checked_add(big), big.checked_mul(2));
    println!("{}", big.saturating_add(big));
    println!("{:x}", big);
    println!("{}", big as u128 * 10);
    let mut m: BTreeMap<u64, &str> = BTreeMap::new();
    m.insert(big, "b");
    m.insert(1, "a");
    println!("{m:?}");
    let mut c: HashMap<u64, u32> = HashMap::new();
    *c.entry(big).or_insert(0) += 1;
    println!("{:?}", c.get(&big));
    println!(
        "{} {}",
        u64::MAX,
        "18446744073709551615".parse::<u64>().unwrap()
    );
    println!("{}", big >> 3);
    println!("{:?}", big.cmp(&3));
    println!("{}", big as u32);
    println!("{}", (big as f64).sqrt() as u64);
}
