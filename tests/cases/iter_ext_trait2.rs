use std::collections::HashSet;
use std::hash::Hash;
struct Dedup<I: Iterator> {
    inner: I,
    last: Option<I::Item>,
}
impl<I> Iterator for Dedup<I>
where
    I: Iterator,
    I::Item: PartialEq + Clone,
{
    type Item = I::Item;
    fn next(&mut self) -> Option<I::Item> {
        loop {
            let x = self.inner.next()?;
            if self.last.as_ref() != Some(&x) {
                self.last = Some(x.clone());
                return Some(x);
            }
        }
    }
}
trait DedupExt: Iterator {
    fn dedup2(self) -> Dedup<Self>
    where
        Self: Sized,
    {
        Dedup {
            inner: self,
            last: None,
        }
    }
}
impl<I: Iterator> DedupExt for I {}
trait Stats: Iterator<Item = i32> + Sized {
    fn mean(self) -> f64 {
        let mut n = 0;
        let mut s = 0;
        for x in self {
            s += x;
            n += 1;
        }
        s as f64 / n as f64
    }
}
impl<I: Iterator<Item = i32>> Stats for I {}
struct Pairs<I> {
    it: I,
}
impl<I: Iterator<Item = u32>> Iterator for Pairs<I> {
    type Item = (u32, u32);
    fn next(&mut self) -> Option<(u32, u32)> {
        let a = self.it.next()?;
        let b = self.it.next()?;
        Some((a, b))
    }
}
fn pairs<I: Iterator<Item = u32>>(it: I) -> Pairs<I> {
    Pairs { it }
}
fn uniq<T: Hash + Eq + Clone>(it: impl Iterator<Item = T>) -> impl Iterator<Item = T> {
    let mut seen = HashSet::new();
    it.filter(move |x| seen.insert(x.clone()))
}
fn main() {
    let v: Vec<i32> = vec![1, 1, 2, 2, 2, 3, 1].into_iter().dedup2().collect();
    println!("{v:?}");
    let s: String = "aabbbc".chars().dedup2().collect();
    println!("{s}");
    println!("{:.2}", vec![1, 2, 4].into_iter().mean());
    for (a, b) in pairs(1..=5) {
        println!("{a} {b}");
    }
    println!(
        "{:?}",
        uniq(vec![3, 1, 3, 2, 1].into_iter()).collect::<Vec<_>>()
    );
    println!(
        "{}",
        (1..10).map(|x| x / 3).dedup2().map(|x| x * 10).sum::<i32>()
    );
}
