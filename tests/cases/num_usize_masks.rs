fn mixed(p0: u64) -> usize {
    let h = p0 as usize;
    let l = [1usize, 2, 3, 4, 5];
    l[(h ^ 5) % 5] + l[h & 3] + l[(h & 0xFF) % l.len()] + l[(h | 1) % l.len()]
}
fn only_mask(p0: u64) -> usize {
    let h = p0 as usize;
    let l = [1usize, 2, 3, 4];
    l[h & 3] * 10 + l[(h >> 40) & 3]
}
fn both(h: u64) -> usize {
    let h = h as usize;
    let i = h & 7;
    let j = h / 1000 % 7;
    i * 10 + j
}
fn bound(x: u64) -> usize {
    let n = x as usize;
    let mut t = 0;
    for i in 0..n {
        t += i & 1;
    }
    t
}
fn small(x: u64, v: &[i32]) -> bool {
    let n = x as usize;
    n < v.len()
}
fn all(p0: u64) -> usize {
    let x1 = 255u32 as usize;
    let l2: Vec<usize> = vec![x1, p0 as usize, x1.checked_mul(x1).unwrap_or(x1)];
    l2[(x1 & x1) % l2.len()]
}
fn main() {
    for p in [
        0xdead_beef_cafe_f00du64,
        77,
        1 << 33,
        u64::MAX,
        0x8000_0000_0000_0007,
    ] {
        println!(
            "{} {} {} {} {}",
            mixed(p),
            only_mask(p),
            both(p),
            small(p, &[1]),
            all(p)
        );
    }
    println!("{}", bound(10));
}
