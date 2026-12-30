// Casts of `Option` results, flags and counts inside a list, and sums past an `int`.
fn cast(p: u16, q: i8, flag: bool) -> Vec<u64> {
    vec![
        p.checked_add(9).unwrap_or(p) as i16 as u64,
        q.checked_mul(3).unwrap_or(5) as u64,
        flag as u64,
        (p as u128).count_ones() as u64,
        5isize as u64,
        p.checked_mul(2).unwrap_or(1).swap_bytes() as u64,
    ]
}
fn main() {
    println!("{:?} {:?}", cast(65_530, 40, true), cast(4, -2, false));
    println!(
        "{} {}",
        -(-9_223_372_036_854_775_807i64),
        i32::MAX as usize + 1
    );
}
