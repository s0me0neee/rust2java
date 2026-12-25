use std::ops::{Add, Mul, Neg};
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
#[derive(Debug, Clone, Copy, PartialEq)]
struct Md(u32);
impl Add for Md {
    type Output = Md;
    fn add(self, o: Md) -> Md {
        Md((self.0 + o.0) % 7)
    }
}
impl Mul for Md {
    type Output = Md;
    fn mul(self, o: Md) -> Md {
        Md(self.0 * o.0 % 7)
    }
}
fn add2<T: Add<Output = T> + Neg<Output = T> + Copy>(a: T, b: T) -> T {
    -(a + b)
}
fn pow<T: Mul<Output = T> + Copy>(b: T, n: u32) -> T {
    let mut r = b;
    for _ in 1..n {
        r = r * b;
    }
    r
}
fn main() {
    let v = V2 { x: 1.0, y: 2.0 };
    println!("{:?} {:?} {}", add2(v, v), v * 2.0, add2(1, 2));
    println!("{:?} {}", pow(Md(3), 4), pow(3u64, 4));
    println!("{:?}", Md(5) + Md(6));
}
