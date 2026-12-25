use std::fmt;
use std::iter::Sum;
use std::ops::{Add, Mul};

#[derive(Debug, Clone, Copy, PartialEq)]
struct M(i64);

impl Add for M {
    type Output = M;
    fn add(self, o: M) -> M {
        M(self.0 + o.0)
    }
}
impl<'a> Add<&'a M> for M {
    type Output = M;
    fn add(self, o: &'a M) -> M {
        self + *o
    }
}
impl Add for &M {
    type Output = M;
    fn add(self, o: &M) -> M {
        *self + *o
    }
}
impl Mul<i64> for M {
    type Output = M;
    fn mul(self, k: i64) -> M {
        M(self.0 * k)
    }
}
impl Mul<i64> for &M {
    type Output = M;
    fn mul(self, k: i64) -> M {
        *self * k
    }
}
impl Sum for M {
    fn sum<I: Iterator<Item = M>>(iter: I) -> M {
        iter.fold(M(0), |a, b| a + b)
    }
}
impl<'a> Sum<&'a M> for M {
    fn sum<I: Iterator<Item = &'a M>>(iter: I) -> M {
        iter.copied().sum()
    }
}
#[derive(Debug, Clone, Copy)]
enum Unit {
    Km,
    Mile,
}
impl Unit {
    fn code(&self) -> String {
        format!("{self:?}").to_uppercase()
    }
}
impl fmt::Display for Unit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}/{}", self.code())
    }
}

fn main() {
    let (a, b) = (M(3), M(4));
    println!("{:?} {:?} {:?} {:?}", a + b, a + &b, &a + &b, &a * 5);
    let all = vec![a, b, a * 2];
    println!("{:?} {:?}", all.iter().sum::<M>(), all.into_iter().sum::<M>());
    println!("{} {}", Unit::Km, Unit::Mile);
}
