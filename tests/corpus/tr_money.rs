use std::cmp::Ordering;
use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Currency {
    Usd,
    Eur,
    Jpy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Money {
    minor: i64,
    currency: Currency,
}

#[derive(Debug, Clone, PartialEq)]
enum MoneyError {
    UnknownCurrency(String),
    Malformed(String),
}

impl Currency {
    const ALL: [Currency; 3] = [Currency::Usd, Currency::Eur, Currency::Jpy];

    const fn digits(self) -> u32 {
        match self {
            Currency::Usd | Currency::Eur => 2,
            Currency::Jpy => 0,
        }
    }

    fn code(&self) -> String {
        format!("{self:?}").to_uppercase()
    }
}

impl Money {
    const fn new(minor: i64, currency: Currency) -> Self {
        Money { minor, currency }
    }

    fn split(self, ways: usize) -> Vec<Money> {
        let n = ways as i64;
        let (each, extra) = (self.minor.div_euclid(n), self.minor.rem_euclid(n));
        (0..n).map(|i| Money { minor: each + i64::from(i < extra), ..self }).collect()
    }

    fn convert(self, to: Currency, rate: f64) -> Money {
        let scale = 10f64.powi(to.digits() as i32 - self.currency.digits() as i32);
        Money::new((self.minor as f64 * rate * scale).round() as i64, to)
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let unit = 10i64.pow(self.currency.digits());
        let sign = if self.minor < 0 { "-" } else { "" };
        let abs = self.minor.abs();
        let text = if unit == 1 {
            format!("{sign}{abs} {}", self.currency.code())
        } else {
            format!("{sign}{}.{:0>2} {}", abs / unit, abs % unit, self.currency.code())
        };
        f.pad(&text)
    }
}

impl FromStr for Money {
    type Err = MoneyError;
    fn from_str(s: &str) -> Result<Self, MoneyError> {
        let malformed = || MoneyError::Malformed(s.to_string());
        let (amount, code) = s.trim().rsplit_once(' ').ok_or_else(malformed)?;
        let currency = Currency::ALL
            .into_iter()
            .find(|c| c.code().eq_ignore_ascii_case(code))
            .ok_or_else(|| MoneyError::UnknownCurrency(code.into()))?;
        let (whole, frac) = amount.split_once('.').unwrap_or((amount, ""));
        let digits = currency.digits() as usize;
        if frac.len() > digits {
            return Err(malformed());
        }
        let padded = format!("{whole}{frac:0<digits$}");
        padded.parse().map(|minor| Money { minor, currency }).map_err(|_| malformed())
    }
}

impl Add for Money {
    type Output = Money;
    fn add(self, rhs: Money) -> Money {
        assert_eq!(self.currency, rhs.currency, "currency mismatch");
        Money { minor: self.minor + rhs.minor, ..self }
    }
}
impl Sub for Money {
    type Output = Money;
    fn sub(self, rhs: Money) -> Money {
        self + -rhs
    }
}
impl Neg for Money {
    type Output = Money;
    fn neg(self) -> Money {
        Money { minor: -self.minor, ..self }
    }
}
impl Mul<i64> for Money {
    type Output = Money;
    fn mul(self, n: i64) -> Money {
        Money { minor: self.minor * n, ..self }
    }
}
impl Mul<Money> for i64 {
    type Output = Money;
    fn mul(self, m: Money) -> Money {
        m * self
    }
}
impl Div for Money {
    type Output = f64;
    fn div(self, rhs: Money) -> f64 {
        self.minor as f64 / rhs.minor as f64
    }
}
impl AddAssign for Money {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}
impl Sum for Money {
    fn sum<I: Iterator<Item = Money>>(mut iter: I) -> Money {
        let first = iter.next().unwrap_or(Money::new(0, Currency::Usd));
        iter.fold(first, |a, b| a + b)
    }
}
impl<'a> Sum<&'a Money> for Money {
    fn sum<I: Iterator<Item = &'a Money>>(iter: I) -> Money {
        iter.copied().sum()
    }
}
impl PartialOrd for Money {
    fn partial_cmp(&self, other: &Money) -> Option<Ordering> {
        if self.currency == other.currency { self.minor.partial_cmp(&other.minor) } else { None }
    }
}

fn main() {
    const FEE: Money = Money::new(150, Currency::Usd);
    let price: Money = "19.99 usd".parse().unwrap();
    println!("{price} + {FEE} = {}", price + FEE);
    println!("{} | {:>12} | {:<12}|", 3 * price, -price, price - FEE * 20);
    let parts = Money::new(10000, Currency::Eur).split(3);
    println!("{}", parts.iter().map(|m| m.to_string()).collect::<Vec<_>>().join(" + "));
    println!("{}", parts.iter().sum::<Money>());
    println!("{:?}", Money::new(-7, Currency::Jpy).split(2));
    let mut total = Money::new(0, Currency::Usd);
    for i in 1..=4 {
        total += FEE * i;
    }
    println!("{total} {:.3}", total / FEE);
    println!("{:?} {:?}", price.partial_cmp(&FEE), price.partial_cmp(&parts[0]));
    println!("{} {}", price > FEE, price < parts[0]);
    println!("{} {}", price.convert(Currency::Jpy, 151.5), Money::new(1000, Currency::Jpy).convert(Currency::Eur, 0.0061));
    for s in ["12", "1.234 EUR", "5 GBP", "x.1 EUR", "7 jpy", "0.5 EUR"] {
        match s.parse::<Money>() {
            Ok(m) => println!("{s} -> {m} ({})", m.minor),
            Err(e) => println!("{s} -> {e:?}"),
        }
    }
    let none: Money = Vec::<Money>::new().into_iter().sum();
    println!("{none}");
}
