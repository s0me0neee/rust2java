use std::fmt;
#[derive(Debug, Clone, Default, PartialEq, PartialOrd)]
struct Stats {
    count: usize,
    total: usize,
    best: Option<usize>,
}
impl Stats {
    fn add(&mut self, qty: usize, price: usize) {
        self.count += 1;
        self.total += qty * price;
        if self.best.is_none_or(|b| qty * price > b) {
            self.best = Some(qty * price);
        }
    }
    fn mean(&self) -> f64 {
        self.total as f64 / self.count as f64
    }
}
impl fmt::Display for Stats {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}:{}", self.count, self.total)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Money(usize);
enum Cost {
    Fixed(usize),
    Per { unit: usize, n: usize },
}
impl Cost {
    fn value(&self) -> usize {
        match self {
            Cost::Fixed(v) => *v,
            Cost::Per { unit, n } => unit * n,
        }
    }
}
fn main() {
    let mut s = Stats::default();
    s.add(50_000, 60_000);
    s.add(70_000, 80_000);
    println!("{s} {s:?} {:.1}", s.mean());
    let m = Money(s.total * 2);
    println!("{m:?} {}", m > Money(5));
    let costs = [
        Cost::Fixed(s.total),
        Cost::Per {
            unit: 99_999,
            n: 88_888,
        },
    ];
    let mut all = 0;
    for c in &costs {
        all += c.value();
    }
    println!(
        "{all} {:?}",
        s == Stats {
            count: 2,
            total: 8_600_000_000,
            best: Some(5_600_000_000)
        }
    );
}
