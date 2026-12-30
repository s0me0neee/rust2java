fn a1(x: usize, v: &[i32]) -> i32 {
    let x1 = x * 3_000_000_000;
    v[(x1 & x1) % v.len()]
}
fn a2(x: usize, v: &[i32]) -> i32 {
    let x1 = x * 3_000_000_000;
    v[x1 % v.len()]
}
fn a3(x: usize, v: &[i32]) -> i32 {
    let x1 = x * 3_000_000_000;
    v[(x1 & x1) & 1]
}
fn a4(x: usize, v: &[i32]) -> i32 {
    let x1 = x * 3_000_000_000;
    v[(x1 & 6) % v.len()]
}
fn a5(x: usize, v: &[i32]) -> i32 {
    let x1 = x * 3_000_000_000;
    v[(x1 % 6) % v.len()]
}
fn a6(x: usize, v: &[i32]) -> i32 {
    let x1 = x * 3_000_000_000;
    v[(x1 % 6).min(1)] + v[(x1 | 1) & 1]
}
fn main() {
    let v = [1, 2, 3];
    println!(
        "{} {} {} {} {} {}",
        a1(7, &v),
        a2(7, &v),
        a3(7, &v),
        a4(7, &v),
        a5(7, &v),
        a6(7, &v)
    );
}
