struct Evens<I> {
    it: I,
}
impl<T: Copy + std::ops::Rem<Output = T> + PartialEq + From<u8>, I: Iterator<Item = T>> Iterator
    for Evens<I>
{
    type Item = T;
    fn next(&mut self) -> Option<T> {
        loop {
            let x: T = self.it.next()?;
            if x % T::from(2) == T::from(0) {
                return Some(x);
            }
        }
    }
}
struct Batch<I: Iterator> {
    it: I,
    n: usize,
}
impl<J: Iterator> Batch<J> {
    fn new(it: J, n: usize) -> Self {
        Batch { it, n }
    }
}
impl<J: Iterator> Iterator for Batch<J> {
    type Item = Vec<J::Item>;
    fn next(&mut self) -> Option<Vec<J::Item>> {
        let mut v = Vec::new();
        while v.len() < self.n {
            match self.it.next() {
                Some(x) => v.push(x),
                None => break,
            }
        }
        if v.is_empty() { None } else { Some(v) }
    }
}
fn batches<T, I: Iterator<Item = T>>(it: I, n: usize) -> Batch<I> {
    Batch::new(it, n)
}
struct G<T> {
    v: Vec<T>,
}
impl<U: Clone> G<U> {
    fn first(&self) -> Option<U> {
        self.v.first().cloned()
    }
    fn pair(&self, u: U) -> (U, usize) {
        (u, self.v.len())
    }
}
fn main() {
    println!("{:?}", batches(1..=5, 2).collect::<Vec<_>>());
    println!(
        "{:?}",
        batches("abc".chars(), 2)
            .map(|v| v.into_iter().collect::<String>())
            .collect::<Vec<_>>()
    );
    let g = G { v: vec!["a", "b"] };
    println!("{:?} {:?}", g.first(), g.pair("z"));
}
