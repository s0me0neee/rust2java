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
trait Ext: Iterator {
    fn every(self, n: usize) -> Vec<Self::Item>
    where
        Self: Sized,
    {
        self.enumerate()
            .filter(|(i, _)| i % n == 0)
            .map(|(_, x)| x)
            .collect()
    }
    fn joined(self, sep: &str) -> String
    where
        Self: Sized,
        Self::Item: std::fmt::Display,
    {
        let v: Vec<String> = self.map(|x| x.to_string()).collect();
        v.join(sep)
    }
}
impl<I: Iterator> Ext for I {}
struct Twice<I: Iterator> {
    it: I,
    held: Option<I::Item>,
}
impl<I: Iterator> Iterator for Twice<I>
where
    I::Item: Clone,
{
    type Item = I::Item;
    fn next(&mut self) -> Option<I::Item> {
        if let Some(x) = self.held.take() {
            return Some(x);
        }
        let x = self.it.next()?;
        self.held = Some(x.clone());
        Some(x)
    }
}
trait TwiceExt: Iterator {
    fn twice(self) -> Twice<Self>
    where
        Self: Sized,
    {
        Twice {
            it: self,
            held: None,
        }
    }
}
impl<I: Iterator> TwiceExt for I {}
fn main() {
    println!("{:.2}", vec![1, 2, 4].into_iter().mean());
    println!("{:?} {}", (1..10).every(3), ["a", "b"].iter().joined("+"));
    println!("{:?}", (1..3).twice().collect::<Vec<_>>());
    println!(
        "{}",
        "ab".chars()
            .twice()
            .map(|c| c.to_ascii_uppercase())
            .collect::<String>()
    );
}
