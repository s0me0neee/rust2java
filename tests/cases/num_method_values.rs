fn apply(a: i64, b: i64, f: fn(i64, i64) -> i64) -> i64 {
    f(a, b)
}

fn main() {
    println!("{}", apply(i64::MAX, 2, i64::wrapping_mul));
    println!("{}", apply(7, -2, i64::rem_euclid));
    println!("{}", apply(7, -2, |a, b| a - b));
    println!("{:?}", [3u32, u32::MAX, 5].into_iter().reduce(u32::max));
    println!("{:?}", [3u8, 200, 5].into_iter().reduce(u8::min));
    println!("{}", (1..=30u32).fold(1, u32::wrapping_mul));
    println!("{}", [250u8, 10].into_iter().fold(0, u8::wrapping_add));
    println!("{:?}", vec![-3i32, 4].into_iter().map(i32::abs).collect::<Vec<_>>());
    println!("{:?}", vec![8u32, 7].into_iter().map(u32::count_ones).collect::<Vec<_>>());
    println!("{:?}", [2.5f64, -1.5].iter().copied().map(f64::abs).fold(0.0, f64::max));
}
