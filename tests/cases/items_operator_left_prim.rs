use std::ops::{Add, Mul, Sub};

#[derive(Debug, Clone, Copy, PartialEq)]
struct V2 {
    x: f64,
    y: f64,
}

impl Mul<f64> for V2 {
    type Output = V2;
    fn mul(self, k: f64) -> V2 {
        V2 { x: self.x * k, y: self.y * k }
    }
}

impl Mul<V2> for f64 {
    type Output = V2;
    fn mul(self, v: V2) -> V2 {
        v * self
    }
}

impl Mul<V2> for i32 {
    type Output = V2;
    fn mul(self, v: V2) -> V2 {
        self as f64 * v
    }
}

impl Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        V2 { x: self.x + o.x, y: self.y + o.y }
    }
}

impl Sub<&V2> for f64 {
    type Output = f64;
    fn sub(self, v: &V2) -> f64 {
        self - v.x - v.y
    }
}

fn main() {
    let v = V2 { x: 1.5, y: -2.0 };
    println!("{:?}", 2.0 * v);
    println!("{:?}", 3 * v + v * 0.5);
    println!("{}", 10.0 - &v);
    println!("{:?}", (1..3).map(|k| k * v).fold(v, |a, b| a + b));
}
