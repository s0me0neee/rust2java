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
fn dedup<I: Iterator>(it: I) -> Dedup<I> {
    Dedup {
        inner: it,
        last: None,
    }
}
fn main() {
    let v: Vec<i32> = dedup(vec![1, 1, 2, 2, 2, 3, 1].into_iter()).collect();
    println!("{v:?}");
    let s: String = dedup("aabbbc".chars()).collect();
    println!("{s}");
    let mut d = dedup((1..10).map(|x| x / 3));
    println!("{:?} {:?} {}", d.next(), d.next(), d.sum::<i32>());
}
