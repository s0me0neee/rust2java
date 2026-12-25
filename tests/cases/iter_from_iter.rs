use std::collections::BTreeMap;
use std::iter::Sum;
#[derive(Debug, Clone, Copy, PartialEq)]
struct Money(i64);
impl Sum for Money {
    fn sum<I: Iterator<Item = Money>>(it: I) -> Money {
        Money(it.map(|m| m.0).sum())
    }
}
#[derive(Debug)]
struct Freq {
    m: BTreeMap<char, usize>,
}
impl FromIterator<char> for Freq {
    fn from_iter<I: IntoIterator<Item = char>>(it: I) -> Self {
        let mut m = BTreeMap::new();
        for c in it {
            *m.entry(c).or_insert(0) += 1;
        }
        Freq { m }
    }
}
#[derive(Debug)]
struct Sorted<T> {
    v: Vec<T>,
}
impl<T: Ord> FromIterator<T> for Sorted<T> {
    fn from_iter<I: IntoIterator<Item = T>>(it: I) -> Self {
        let mut v: Vec<T> = it.into_iter().collect();
        v.sort();
        Sorted { v }
    }
}
fn main() {
    println!("{:?}", vec![Money(1), Money(5)].into_iter().sum::<Money>());
    let f: Freq = "hello".chars().collect();
    println!("{:?}", f);
    println!(
        "{:?}",
        "banana".chars().filter(|c| *c != 'b').collect::<Freq>().m
    );
    let s: Sorted<i32> = vec![3, 1, 2].into_iter().map(|x| x * 2).collect();
    println!("{:?} {}", s, s.v.len());
    let g = Freq::from_iter("aab".chars());
    println!("{:?}", g);
}
