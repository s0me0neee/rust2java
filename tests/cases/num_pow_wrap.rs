// `pow` past the range wraps in a release build.
#![allow(arithmetic_overflow)]
fn sq(x: u8, y: u16, z: i32, w: i64) -> (u8, u16, i32, i64) {
    (x.pow(2), y.pow(3), z.pow(2), w.pow(3))
}
fn up(x: i32, n: u32) -> i32 {
    x.pow(n)
}
fn main() {
    println!(
        "{:?} {:?}",
        sq(200, 50_000, 70_000, 3_000_000),
        sq(3, 4, 5, 6)
    );
    println!("{} {} {}", up(7, 13), up(-3, 5), 1000u16.pow(4));
}
