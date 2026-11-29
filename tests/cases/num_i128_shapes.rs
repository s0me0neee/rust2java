// i128 / u128 in patterns, range loops, derived Ord/Hash, ordered maps, radix formats.
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Big(i128, u8);

fn classify(x: i128) -> &'static str {
    match x {
        0 => "zero",
        1..=9 => "digit",
        i128::MIN..=-1 => "negative",
        _ => "large",
    }
}

fn main() {
    let mut total: i128 = 0;
    for i in 1..=10i128 {
        total += i * i;
    }
    let mut down = 0u128;
    for k in (0..5u128).rev() {
        down = down * 10 + k;
    }
    let zeros = vec![0i128; 3];
    let idx = 2u128;
    println!("{} {} {:?} {}", total, down, zeros, zeros[idx as usize]);
    for x in [0i128, 7, -3, 1 << 80] {
        print!("{} ", classify(x));
    }
    println!();
    let mut bigs = vec![Big(5, 1), Big(-2, 9), Big(5, 0)];
    bigs.sort();
    let set: HashSet<Big> = bigs.iter().copied().collect();
    println!("{:?} {} {:?}", bigs, set.len(), bigs.iter().max());
    let mut by: Vec<u128> = vec![300, 20, 1];
    by.sort_by_key(|v| std::cmp::Reverse(*v));
    let mut tree: BTreeMap<u128, &str> = BTreeMap::new();
    tree.insert(1 << 100, "huge");
    tree.insert(3, "three");
    println!("{:?} {:?} {:?}", by, tree, tree.keys().next());
    let s: String = 12345678901234567890123i128.to_string();
    let digits: u32 = s.chars().map(|c| c.to_digit(10).unwrap()).sum();
    let half = u128::MAX / 2 + 1;
    println!("{} {} {}", s.len(), digits, half.leading_zeros());
    let neg: i128 = -1;
    println!("{:x} {:#b} {} {}", neg as u8, 5u128, neg as u128 == u128::MAX, (neg as u64) == u64::MAX);
}
