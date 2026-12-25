use std::fmt::{self, Debug, Display};
use std::ops::{Add, Mul, Neg, Sub};

trait Ring: Copy + PartialEq + Add<Output = Self> + Mul<Output = Self> + Sub<Output = Self> + Neg<Output = Self> + Display {
    const ZERO: Self;
    const ONE: Self;

    fn pow(self, mut exp: u32) -> Self {
        let mut base = self;
        let mut acc = Self::ONE;
        while exp > 0 {
            if exp & 1 == 1 {
                acc = acc * base;
            }
            base = base * base;
            exp >>= 1;
        }
        acc
    }
}

impl Ring for i64 {
    const ZERO: i64 = 0;
    const ONE: i64 = 1;
}

impl Ring for f64 {
    const ZERO: f64 = 0.0;
    const ONE: f64 = 1.0;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Mod7(u8);

impl Add for Mod7 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Mod7((self.0 + o.0) % 7)
    }
}
impl Mul for Mod7 {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Mod7(self.0 * o.0 % 7)
    }
}
impl Neg for Mod7 {
    type Output = Self;
    fn neg(self) -> Self {
        Mod7((7 - self.0) % 7)
    }
}
impl Sub for Mod7 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        self + -o
    }
}
impl Display for Mod7 {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}
impl Ring for Mod7 {
    const ZERO: Self = Mod7(0);
    const ONE: Self = Mod7(1);
}

#[derive(Clone, PartialEq, Debug)]
struct Poly<T> {
    coeffs: Vec<T>,
}

impl<T: Ring> Poly<T> {
    fn new(coeffs: impl IntoIterator<Item = T>) -> Self {
        let mut coeffs: Vec<T> = coeffs.into_iter().collect();
        while coeffs.last() == Some(&T::ZERO) {
            coeffs.pop();
        }
        Poly { coeffs }
    }

    fn degree(&self) -> Option<usize> {
        self.coeffs.len().checked_sub(1)
    }

    fn eval(&self, x: T) -> T {
        self.coeffs.iter().rev().fold(T::ZERO, |acc, &c| acc * x + c)
    }

    fn coeff(&self, i: usize) -> T {
        self.coeffs.get(i).copied().unwrap_or(T::ZERO)
    }

    fn compose(&self, inner: &Poly<T>) -> Poly<T> {
        let mut acc = Poly::new([]);
        for &c in self.coeffs.iter().rev() {
            acc = &(&acc * inner) + &Poly::new([c]);
        }
        acc
    }
}

impl<'a, T: Ring> Add for &'a Poly<T> {
    type Output = Poly<T>;
    fn add(self, rhs: Self) -> Poly<T> {
        let n = self.coeffs.len().max(rhs.coeffs.len());
        Poly::new((0..n).map(|i| self.coeff(i) + rhs.coeff(i)))
    }
}

impl<'a, T: Ring> Mul for &'a Poly<T> {
    type Output = Poly<T>;
    fn mul(self, rhs: Self) -> Poly<T> {
        if self.coeffs.is_empty() || rhs.coeffs.is_empty() {
            return Poly { coeffs: vec![] };
        }
        let mut out = vec![T::ZERO; self.coeffs.len() + rhs.coeffs.len() - 1];
        for (i, &a) in self.coeffs.iter().enumerate() {
            for (j, &b) in rhs.coeffs.iter().enumerate() {
                out[i + j] = out[i + j] + a * b;
            }
        }
        Poly::new(out)
    }
}

impl<T: Ring> Display for Poly<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.coeffs.is_empty() {
            return write!(f, "0");
        }
        let mut first = true;
        for (i, c) in self.coeffs.iter().enumerate().rev().filter(|(_, c)| **c != T::ZERO) {
            if !first {
                write!(f, " + ")?;
            }
            first = false;
            match i {
                0 => write!(f, "{c}")?,
                1 if *c == T::ONE => write!(f, "x")?,
                1 => write!(f, "{c}x")?,
                _ if *c == T::ONE => write!(f, "x^{i}")?,
                _ => write!(f, "{c}x^{i}")?,
            }
        }
        Ok(())
    }
}

fn show<T: Ring + Debug>(name: &str, p: &Poly<T>, xs: &[T]) {
    let values: Vec<String> = xs.iter().map(|&x| format!("{}", p.eval(x))).collect();
    println!("{name}: {p} deg {:?} at {xs:?} = [{}]", p.degree(), values.join(", "));
}

fn main() {
    let p = Poly::new([1i64, -3, 0, 2]);
    let q = Poly::new(vec![1, 1, 0, 0]);
    show("p", &p, &[0, 1, 2, -1]);
    show("q", &q, &[5]);
    show("p*q", &(&p * &q), &[2]);
    show("p+q", &(&p + &q), &[2]);
    show("q(p)", &q.compose(&p), &[3]);
    show("p(q)", &p.compose(&q), &[1]);
    show("zero", &(&p + &Poly::new(p.coeffs.iter().map(|c| -c))), &[9]);
    let f = Poly::new([0.5, 0.0, 1.5]);
    show("f", &f, &[2.0, 0.1]);
    let m = Poly::new((1..=4).map(Mod7));
    show("m*m", &(&m * &m), &[Mod7(3), Mod7(6)]);
    println!("{} {} {}", 3i64.pow(4), Ring::pow(2.0f64, 10), Ring::pow(Mod7(3), 6));
    println!("{}", Poly::new([1i64, 2]) == Poly::new([1, 2, 0]));
}
