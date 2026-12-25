use std::ops::{Add, AddAssign, BitOr, BitXor, Mul, Neg, Sub};
fn acc<T: AddAssign + Copy>(v: &[T], start: T) -> T {
    let mut s = start;
    for &x in v {
        s += x;
    }
    s
}
fn dot<T: Add<Output = T> + Mul<Output = T> + Copy>(a: &[T], b: &[T], z: T) -> T {
    let mut s = z;
    for i in 0..a.len() {
        s = s + a[i] * b[i];
    }
    s
}
fn flags<T: BitOr<Output = T> + BitXor<Output = T> + Copy>(a: T, b: T) -> (T, T) {
    (a | b, a ^ b)
}
fn diff<T: Sub<Output = T> + PartialOrd + Copy>(a: T, b: T) -> T {
    if a > b { a - b } else { b - a }
}
fn neg<T: Neg<Output = T>>(a: T) -> T {
    -a
}
fn main() {
    println!("{} {}", acc(&[1, 2, 3], 10), acc(&[0.5, 0.25], 1.0));
    println!("{}", dot(&[1i64, 2], &[3, 4], 0));
    println!("{:?} {:?}", flags(6u8, 3), flags(true, false));
    println!("{} {}", diff(3, 9), neg(4));
    println!("{}", neg(1.5));
}
#[derive(Debug, Clone, Copy, PartialEq)]
struct V2 {
    x: f64,
    y: f64,
}
impl Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        V2 {
            x: self.x + o.x,
            y: self.y + o.y,
        }
    }
}
impl Mul<f64> for V2 {
    type Output = V2;
    fn mul(self, k: f64) -> V2 {
        V2 {
            x: self.x * k,
            y: self.y * k,
        }
    }
}
impl Neg for V2 {
    type Output = V2;
    fn neg(self) -> V2 {
        V2 {
            x: -self.x,
            y: -self.y,
        }
    }
}
#[allow(dead_code)]
fn add2<T: Add<Output = T> + Neg<Output = T> + Copy>(a: T, b: T) -> T {
    -(a + b)
}
#[test]
fn t() {
    let v = V2 { x: 1.0, y: 2.0 };
    assert_eq!(add2(v, v), v * -2.0);
}
