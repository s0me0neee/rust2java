use std::fmt;
use std::marker::PhantomData;
use std::ops::Add;

#[derive(Debug, Clone, Copy)]
struct Meters;
#[derive(Debug, Clone, Copy)]
struct Feet;

trait Unit {
    const NAME: &'static str;
    const PER_METER: f64;
}

impl Unit for Meters {
    const NAME: &'static str = "m";
    const PER_METER: f64 = 1.0;
}

impl Unit for Feet {
    const NAME: &'static str = "ft";
    const PER_METER: f64 = 3.28084;
}

#[derive(Debug, Clone, Copy)]
struct Length<U> {
    value: f64,
    unit: PhantomData<U>,
}

impl<U: Unit> Length<U> {
    fn new(value: f64) -> Self {
        Length { value, unit: PhantomData }
    }

    fn to<V: Unit>(self) -> Length<V> {
        Length::new(self.value / U::PER_METER * V::PER_METER)
    }
}

impl<U> Add for Length<U> {
    type Output = Length<U>;
    fn add(self, other: Length<U>) -> Length<U> {
        Length { value: self.value + other.value, unit: PhantomData }
    }
}

impl<U: Unit> fmt::Display for Length<U> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:.2}{}", self.value, U::NAME)
    }
}

fn main() {
    let run: Length<Meters> = Length::new(5000.0);
    let lap = Length::<Meters>::new(400.0);
    let total = run + lap + lap;
    println!("{} = {}", total, total.to::<Feet>());
    let fence: Length<Feet> = Length::new(30.0);
    let back = fence.to::<Meters>().to::<Feet>();
    println!("{} -> {} -> {}", fence, fence.to::<Meters>(), back);
    let legs: Vec<Length<Feet>> = [120.0, 80.5, 33.25].iter().map(|&v| Length::new(v)).collect();
    let sum = legs.iter().fold(Length::<Feet>::new(0.0), |acc, &l| acc + l);
    println!("{} ({})", sum, sum.to::<Meters>());
    println!("{} {}", Meters::NAME, <Feet as Unit>::PER_METER);
}
