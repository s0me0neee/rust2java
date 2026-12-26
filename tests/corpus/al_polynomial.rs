use std::fmt;
use std::ops::{Add, AddAssign, Div, Mul, Neg, Rem, Sub};

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a.abs() } else { gcd(b, a % b) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ratio {
    num: i64,
    den: i64,
}

impl Ratio {
    const ZERO: Ratio = Ratio { num: 0, den: 1 };
    const ONE: Ratio = Ratio { num: 1, den: 1 };

    fn new(num: i64, den: i64) -> Self {
        assert!(den != 0, "zero denominator");
        let g = gcd(num, den) * den.signum();
        Ratio { num: num / g, den: den / g }
    }
}

impl From<i64> for Ratio {
    fn from(n: i64) -> Self {
        Ratio::new(n, 1)
    }
}

impl Add for Ratio {
    type Output = Ratio;
    fn add(self, o: Ratio) -> Ratio {
        Ratio::new(self.num * o.den + o.num * self.den, self.den * o.den)
    }
}
impl Neg for Ratio {
    type Output = Ratio;
    fn neg(self) -> Ratio {
        Ratio { num: -self.num, ..self }
    }
}
impl Sub for Ratio {
    type Output = Ratio;
    fn sub(self, o: Ratio) -> Ratio {
        self + -o
    }
}
impl Mul for Ratio {
    type Output = Ratio;
    fn mul(self, o: Ratio) -> Ratio {
        Ratio::new(self.num * o.num, self.den * o.den)
    }
}
impl Div for Ratio {
    type Output = Ratio;
    fn div(self, o: Ratio) -> Ratio {
        Ratio::new(self.num * o.den, self.den * o.num)
    }
}
impl AddAssign for Ratio {
    fn add_assign(&mut self, o: Ratio) {
        *self = *self + o;
    }
}
impl PartialOrd for Ratio {
    fn partial_cmp(&self, o: &Ratio) -> Option<std::cmp::Ordering> {
        (self.num * o.den).partial_cmp(&(o.num * self.den))
    }
}
impl fmt::Display for Ratio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.den == 1 { write!(f, "{}", self.num) } else { write!(f, "{}/{}", self.num, self.den) }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Poly(Vec<Ratio>);

impl Poly {
    fn new(mut c: Vec<Ratio>) -> Self {
        while c.last() == Some(&Ratio::ZERO) {
            c.pop();
        }
        Poly(c)
    }

    fn ints(c: &[i64]) -> Self {
        Poly::new(c.iter().copied().map(Ratio::from).collect())
    }

    fn degree(&self) -> Option<usize> {
        self.0.len().checked_sub(1)
    }

    fn eval(&self, x: Ratio) -> Ratio {
        self.0.iter().rev().fold(Ratio::ZERO, |acc, &c| acc * x + c)
    }

    fn derivative(&self) -> Poly {
        Poly::new(self.0.iter().enumerate().skip(1).map(|(i, &c)| c * Ratio::from(i as i64)).collect())
    }

    fn div_rem(&self, d: &Poly) -> Option<(Poly, Poly)> {
        let dd = d.degree()?;
        let lead = d.0[dd];
        let mut rem = self.0.clone();
        let mut quot = vec![Ratio::ZERO; self.0.len().saturating_sub(dd)];
        for i in (0..quot.len()).rev() {
            let k = rem[i + dd] / lead;
            quot[i] = k;
            for (j, &c) in d.0.iter().enumerate() {
                rem[i + j] = rem[i + j] - k * c;
            }
        }
        Some((Poly::new(quot), Poly::new(rem)))
    }
}

impl Add for &Poly {
    type Output = Poly;
    fn add(self, o: &Poly) -> Poly {
        let n = self.0.len().max(o.0.len());
        let at = |p: &Poly, i: usize| p.0.get(i).copied().unwrap_or(Ratio::ZERO);
        Poly::new((0..n).map(|i| at(self, i) + at(o, i)).collect())
    }
}

impl Mul for &Poly {
    type Output = Poly;
    fn mul(self, o: &Poly) -> Poly {
        let mut out = vec![Ratio::ZERO; self.0.len() + o.0.len()];
        for (i, &a) in self.0.iter().enumerate() {
            for (j, &b) in o.0.iter().enumerate() {
                out[i + j] += a * b;
            }
        }
        Poly::new(out)
    }
}

impl Rem for &Poly {
    type Output = Poly;
    fn rem(self, d: &Poly) -> Poly {
        self.div_rem(d).expect("division by the zero polynomial").1
    }
}

impl fmt::Display for Poly {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.is_empty() {
            return write!(f, "0");
        }
        let mut first = true;
        for (i, c) in self.0.iter().enumerate().rev().filter(|(_, c)| **c != Ratio::ZERO) {
            let negative = *c < Ratio::ZERO;
            let size = if negative { -*c } else { *c };
            match (first, negative) {
                (true, true) => write!(f, "-")?,
                (true, false) => {}
                (false, true) => write!(f, " - ")?,
                (false, false) => write!(f, " + ")?,
            }
            first = false;
            if size != Ratio::ONE || i == 0 {
                write!(f, "{size}")?;
            }
            match i {
                0 => {}
                1 => write!(f, "x")?,
                _ => write!(f, "x^{i}")?,
            }
        }
        Ok(())
    }
}

fn poly_gcd(a: &Poly, b: &Poly) -> Poly {
    let (mut a, mut b) = (a.clone(), b.clone());
    while b.degree().is_some() {
        let r = &a % &b;
        a = b;
        b = r;
    }
    let lead = *a.0.last().unwrap_or(&Ratio::ONE);
    Poly::new(a.0.iter().map(|&c| c / lead).collect())
}

fn main() {
    let p = Poly::ints(&[-6, 11, -6, 1]);
    let q = Poly::ints(&[2, -3, 1]);
    println!("p = {p}\nq = {q}");
    println!("p + q = {}", &p + &q);
    println!("p * q = {}", &p * &q);
    println!("p' = {}", p.derivative());
    let (d, r) = p.div_rem(&q).unwrap();
    println!("p / q = {d} rem {r}");
    let (d, r) = Poly::ints(&[1, 0, 3]).div_rem(&Poly::ints(&[1, 2])).unwrap();
    println!("{d} rem {r}");
    println!("gcd = {}", poly_gcd(&p, &(&q * &Poly::ints(&[5, 1]))));
    let half = Ratio::new(-2, -4);
    println!("p({half}) = {}, {:?}", p.eval(half), p.eval(Ratio::from(3)));
    println!("{} {:?}", Poly::ints(&[0, 0]), Poly::ints(&[]).degree());
    println!("{}", Ratio::new(3, 4) > Ratio::new(2, 3));
    println!("{:?}", p.div_rem(&Poly::new(vec![])));
}
