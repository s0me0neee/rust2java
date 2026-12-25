use std::ops::Add;
trait Numeric: Copy {
    fn zero() -> Self;
    fn plus(self, o: Self) -> Self;
    fn scale(self, k: i32) -> Self;
    fn to_f(self) -> f64;
}
impl Numeric for i32 {
    fn zero() -> Self {
        0
    }
    fn plus(self, o: Self) -> Self {
        self + o
    }
    fn scale(self, k: i32) -> Self {
        self * k
    }
    fn to_f(self) -> f64 {
        self as f64
    }
}
impl Numeric for f64 {
    fn zero() -> Self {
        0.0
    }
    fn plus(self, o: Self) -> Self {
        self + o
    }
    fn scale(self, k: i32) -> Self {
        self * k as f64
    }
    fn to_f(self) -> f64 {
        self
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct V2 {
    x: i32,
    y: i32,
}
impl Numeric for V2 {
    fn zero() -> Self {
        V2 { x: 0, y: 0 }
    }
    fn plus(self, o: Self) -> Self {
        V2 {
            x: self.x + o.x,
            y: self.y + o.y,
        }
    }
    fn scale(self, k: i32) -> Self {
        V2 {
            x: self.x * k,
            y: self.y * k,
        }
    }
    fn to_f(self) -> f64 {
        (self.x + self.y) as f64
    }
}
fn sum<T: Numeric>(xs: &[T]) -> T {
    let mut s = T::zero();
    for x in xs {
        s = s.plus(*x);
    }
    s
}
fn avg<T: Numeric>(xs: &[T]) -> f64 {
    sum(xs).to_f() / xs.len() as f64
}
fn dbl<T: Numeric>(x: T) -> T {
    x.scale(2).plus(T::zero())
}
trait Num: Add<Output = Self> + Copy + PartialOrd {
    fn one() -> Self;
}
impl Num for i64 {
    fn one() -> Self {
        1
    }
}
impl Num for f32 {
    fn one() -> Self {
        1.0
    }
}
fn inc_all<T: Num>(xs: &[T]) -> Vec<T> {
    xs.iter().map(|x| *x + T::one()).collect()
}
trait Doubler {
    fn double(&self) -> Self;
}
impl Doubler for i32 {
    fn double(&self) -> i32 {
        self * 2
    }
}
impl Doubler for String {
    fn double(&self) -> String {
        format!("{self}{self}")
    }
}
fn quad<T: Doubler>(x: &T) -> T {
    x.double().double()
}
fn main() {
    println!(
        "{} {} {:?}",
        sum(&[1, 2, 3]),
        sum(&[0.5, 0.25]),
        sum(&[V2 { x: 1, y: 2 }, V2 { x: 3, y: 4 }])
    );
    println!("{} {}", avg(&[1, 2, 4]), avg(&[V2 { x: 1, y: 2 }]));
    println!("{} {:?}", dbl(21), dbl(V2 { x: 5, y: 6 }));
    println!("{:?} {:?}", inc_all(&[1i64, 2]), inc_all(&[1.5f32]));
    println!("{} {}", quad(&3), quad(&"ab".to_string()));
    let t: i32 = [3, 4].iter().map(|x| x.scale(3)).sum();
    println!("{t}");
}
