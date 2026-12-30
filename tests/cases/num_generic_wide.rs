use std::ops::{Add, BitXor, Mul, Neg, Sub};
fn poly<T: Copy + Add<Output = T> + Mul<Output = T> + Sub<Output = T>>(a: T, b: T) -> T {
    a * b + a - b
}
fn flip<T: Neg<Output = T>>(a: T) -> T {
    -a
}
fn mix<T: BitXor<Output = T>>(a: T, b: T) -> T {
    a ^ b
}
fn main() {
    println!(
        "{} {} {} {}",
        poly(3i32, 4),
        poly(3i64, 4),
        poly(1.5f64, 2.0),
        poly(1i128 << 70, 3)
    );
    println!("{} {} {}", poly(5u8, 6), poly(700i16, 3), poly(7u128, 2));
    println!("{} {} {}", flip(3i128), flip(2.5f32), flip(-4i8));
    println!("{} {}", mix(6i128, 3), mix(6u8, 3));
}
