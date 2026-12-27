fn main() {
    let (mut a, mut b) = (0usize, 1usize);
    for _ in 0..60 {
        let t = a + b;
        a = b;
        b = t;
    }
    println!("{a} {b}");
    let (mut x, mut y) = (0usize, 1usize);
    for _ in 0..70 {
        (x, y) = (y, x + y);
    }
    println!("{x}");
    let mut p = 1usize;
    let mut steps = 0;
    while p < 1_000_000_000_000 {
        p *= 7;
        steps += 1;
    }
    println!("{p} {steps}");
    let mut n = 113_383usize;
    let mut top = 0;
    let mut len = 0usize;
    while n != 1 {
        n = if n % 2 == 0 { n / 2 } else { 3 * n + 1 };
        top = top.max(n);
        len += 1;
    }
    println!("{top} {len}");
    let mut h = 5381usize;
    for c in "hello world".bytes() {
        h = h.wrapping_mul(33).wrapping_add(c as usize);
    }
    println!("{h} {}", h % 97);
    let mut best = usize::MAX;
    for (i, w) in [90_000usize, 80_000, 70_000].iter().enumerate() {
        best = best.min(w * 50_000 + i);
    }
    println!("{best}");
}
