use std::cmp::Ordering;
use std::fmt;
use std::marker::PhantomData;
use std::ops::{Add, Div, Mul};

trait Unit {
    const NAME: &'static str;
    const PER_BASE: f64;
}

#[derive(Debug, Clone, Copy)]
struct Meter;
#[derive(Debug, Clone, Copy)]
struct Foot;
#[derive(Debug, Clone, Copy)]
struct Kilometer;

impl Unit for Meter {
    const NAME: &'static str = "m";
    const PER_BASE: f64 = 1.0;
}
impl Unit for Foot {
    const NAME: &'static str = "ft";
    const PER_BASE: f64 = 3.28084;
}
impl Unit for Kilometer {
    const NAME: &'static str = "km";
    const PER_BASE: f64 = 0.001;
}

#[derive(Debug)]
struct Length<U> {
    value: f64,
    unit: PhantomData<U>,
}

impl<U> Clone for Length<U> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<U> Copy for Length<U> {}

impl<U: Unit> Length<U> {
    fn new(value: f64) -> Self {
        Length { value, unit: PhantomData }
    }

    fn convert<V: Unit>(self) -> Length<V> {
        Length::new(self.value / U::PER_BASE * V::PER_BASE)
    }
}

impl<U: Unit, V: Unit> Add<Length<V>> for Length<U> {
    type Output = Length<U>;
    fn add(self, rhs: Length<V>) -> Length<U> {
        Length::new(self.value + rhs.convert::<U>().value)
    }
}

impl<U: Unit> Mul<f64> for Length<U> {
    type Output = Self;
    fn mul(self, k: f64) -> Self {
        Length::new(self.value * k)
    }
}

impl<U: Unit> Mul<Length<U>> for f64 {
    type Output = Length<U>;
    fn mul(self, l: Length<U>) -> Length<U> {
        l * self
    }
}

impl<U: Unit> Div for Length<U> {
    type Output = f64;
    fn div(self, rhs: Self) -> f64 {
        self.value / rhs.value
    }
}

impl<U: Unit, V: Unit> PartialEq<Length<V>> for Length<U> {
    fn eq(&self, other: &Length<V>) -> bool {
        (self.value - other.convert::<U>().value).abs() < 1e-6
    }
}

impl<U: Unit> PartialOrd for Length<U> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.value.partial_cmp(&other.value)
    }
}

impl<U: Unit> fmt::Display for Length<U> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.2} {}", self.value, U::NAME)
    }
}

impl<U: Unit> std::iter::Sum for Length<U> {
    fn sum<I: Iterator<Item = Self>>(iter: I) -> Self {
        iter.fold(Length::new(0.0), |a, b| a + b)
    }
}

fn main() {
    let run: Length<Kilometer> = Length::new(1.5);
    let hop = Length::<Foot>::new(10.0);
    println!("{run} = {} = {}", run.convert::<Meter>(), run.convert::<Foot>());
    println!("{}", run + hop);
    println!("{}", hop + run);
    println!("{}", 3.0 * hop * 0.5);
    println!("{:.3}", run / Length::new(0.5));
    println!("{} {}", Length::<Meter>::new(1000.0) == Length::<Kilometer>::new(1.0), hop == run);
    let legs: Vec<Length<Meter>> = [120.0, 80.5, 99.25].into_iter().map(Length::new).collect();
    let total: Length<Meter> = legs.iter().copied().sum();
    println!("{total}");
    let longest = legs.iter().copied().fold(None, |best: Option<Length<Meter>>, l| match best {
        Some(b) if b >= l => Some(b),
        _ => Some(l),
    });
    println!("{}", longest.unwrap());
    println!("{:?}", legs[0].partial_cmp(&legs[1]));
}
