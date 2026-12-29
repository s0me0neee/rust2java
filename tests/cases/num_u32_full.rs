#![allow(arithmetic_overflow, overflowing_literals)]
fn mean(v: &[u32]) -> u32 {
    (v.iter().map(|x| *x as u64).sum::<u64>() / v.len() as u64) as u32
}
fn main() {
    let a: u32 = 4_000_000_000;
    let b: u32 = 3_000_000_000;
    let v = vec![a, b, 5];
    println!("{} {} {}", a, a / 7, a % 1000);
    println!("{} {} {:?}", a > 5, a.max(5), v.iter().max());
    println!("{} {:?} {}", a as f64, a.cmp(&1), a as i64);
    println!("{} {}", a >> 4, a as u64 * 3);
    println!("{} {}", a.wrapping_add(b), a.wrapping_mul(3));
    println!("{:?} {:?}", a.checked_add(b), a.checked_sub(b));
    println!("{} {}", a.saturating_add(b), b.saturating_sub(a));
    let mut s = v.clone();
    s.sort();
    println!("{:?} {}", s, mean(&v));
    println!("{:x} {:b} {}", a, 5u32, !0u32);
    println!("{} {}", a.count_ones(), a.leading_zeros());
    let mut h: u32 = 2_166_136_261;
    for c in "hello".bytes() {
        h ^= c as u32;
        h = h.wrapping_mul(16_777_619);
    }
    println!("{h} {}", h % 10);
    println!("{} {}", u32::MAX, "4294967295".parse::<u32>().unwrap());
    println!("{} {}", a.pow(1), (a as i32));
    println!("{} {}", a.rotate_left(5), a.swap_bytes());
    println!("{:?}", v.iter().map(|x| x / 2).sum::<u32>());
    println!("{}", a.abs_diff(b));
    println!("{}", (a & 0xF000_0000) | 1);
    println!("{:?}", v.iter().min_by_key(|x| **x));
}
