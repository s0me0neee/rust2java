use std::collections::HashMap;
use std::fmt::Debug;
trait Metric: Debug {
    fn dist(&self, o: &Self) -> f64;
    fn nearest<'a>(&self, all: &'a [Self]) -> Option<&'a Self>
    where
        Self: Sized,
    {
        all.iter()
            .min_by(|a, b| self.dist(a).partial_cmp(&self.dist(b)).unwrap())
    }
}
trait Merge {
    fn merge(self, other: Self) -> Self;
    fn merge_all(items: Vec<Self>) -> Option<Self>
    where
        Self: Sized,
    {
        let mut it = items.into_iter();
        let first = it.next()?;
        Some(it.fold(first, |a, b| a.merge(b)))
    }
}
trait Named: Metric {
    fn name(&self) -> String;
    fn closer(&self, a: &Self, b: &Self) -> bool {
        self.dist(a) < self.dist(b)
    }
}
#[derive(Debug, Clone, PartialEq)]
struct P(f64, f64);
#[derive(Debug, Clone, PartialEq)]
enum Set {
    Empty,
    Items(Vec<i32>),
}
#[derive(Debug)]
struct Tag<T> {
    v: T,
}
impl Metric for P {
    fn dist(&self, o: &P) -> f64 {
        ((self.0 - o.0).powi(2) + (self.1 - o.1).powi(2)).sqrt()
    }
}
impl Named for P {
    fn name(&self) -> String {
        format!("p{}", self.0)
    }
}
impl Merge for Set {
    fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Set::Empty, x) | (x, Set::Empty) => x,
            (Set::Items(mut a), Set::Items(b)) => {
                a.extend(b);
                Set::Items(a)
            }
        }
    }
}
impl Merge for HashMap<String, i32> {
    fn merge(mut self, other: Self) -> Self {
        for (k, v) in other {
            *self.entry(k).or_insert(0) += v;
        }
        self
    }
}
impl Merge for i32 {
    fn merge(self, other: i32) -> i32 {
        self.max(other)
    }
}
impl<T: Merge> Merge for Tag<T> {
    fn merge(self, o: Self) -> Self {
        Tag {
            v: self.v.merge(o.v),
        }
    }
}
impl<T: Merge> Merge for Option<T> {
    fn merge(self, o: Self) -> Self {
        match (self, o) {
            (Some(a), Some(b)) => Some(a.merge(b)),
            (a, None) => a,
            (None, b) => b,
        }
    }
}
fn far<T: Metric>(xs: &[T], from: &T) -> f64 {
    xs.iter().map(|x| x.dist(from)).fold(0.0, f64::max)
}
fn pick<T: Named>(a: T, b: T, c: T) -> String {
    if a.closer(&b, &c) { b.name() } else { c.name() }
}
fn fold<T: Merge>(a: T, b: T, c: T) -> T {
    a.merge(b).merge(c)
}
struct Acc<T: Merge> {
    cur: Option<T>,
}
impl<T: Merge> Acc<T> {
    fn add(&mut self, t: T) {
        self.cur = match self.cur.take() {
            Some(c) => Some(c.merge(t)),
            None => Some(t),
        };
    }
}
fn main() {
    let ps = vec![P(0.0, 0.0), P(3.0, 4.0), P(1.0, 1.0)];
    println!("{} {:?}", far(&ps, &P(0.0, 0.0)), P(2.0, 2.0).nearest(&ps));
    println!("{}", pick(P(0.0, 0.0), P(5.0, 5.0), P(1.0, 0.0)));
    println!(
        "{:?}",
        fold(Set::Empty, Set::Items(vec![1]), Set::Items(vec![2, 3]))
    );
    println!("{}", fold(4, 9, 2));
    println!("{:?}", fold(Some(4), None, Some(7)));
    println!("{:?}", fold(Tag { v: 4 }, Tag { v: 6 }, Tag { v: 5 }).v);
    let mut a = Acc { cur: None };
    for i in [3, 8, 5] {
        a.add(i);
    }
    println!("{:?}", a.cur);
    let m: HashMap<String, i32> = [("a".to_string(), 1)].into();
    println!("{}", m.merge([("a".to_string(), 2)].into())["a"]);
}
