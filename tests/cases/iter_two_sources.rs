struct Weave<A, B> {
    a: A,
    b: B,
    second: bool,
}

impl<T, A: Iterator<Item = T>, B: Iterator<Item = T>> Iterator for Weave<A, B> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        self.second = !self.second;
        if self.second { self.a.next().or_else(|| self.b.next()) } else { self.b.next().or_else(|| self.a.next()) }
    }
}

struct Merge<A: Iterator, B: Iterator<Item = A::Item>> {
    a: std::iter::Peekable<A>,
    b: std::iter::Peekable<B>,
}

impl<A: Iterator, B: Iterator<Item = A::Item>> Iterator for Merge<A, B>
where
    A::Item: Ord,
{
    type Item = A::Item;
    fn next(&mut self) -> Option<A::Item> {
        match (self.a.peek(), self.b.peek()) {
            (Some(x), Some(y)) if y < x => self.b.next(),
            (Some(_), _) => self.a.next(),
            _ => self.b.next(),
        }
    }
}

fn merge<A, B>(a: A, b: B) -> Merge<A::IntoIter, B::IntoIter>
where
    A: IntoIterator,
    B: IntoIterator<Item = A::Item>,
{
    Merge { a: a.into_iter().peekable(), b: b.into_iter().peekable() }
}

fn longest<A: Iterator, B: Iterator<Item = A::Item>>(a: A, b: B) -> Vec<A::Item> {
    let (x, y): (Vec<_>, Vec<_>) = (a.collect(), b.collect());
    if x.len() >= y.len() { x } else { y }
}

fn main() {
    let w = Weave { a: vec![1, 2, 3].into_iter(), b: 10..12, second: false };
    println!("{:?}", w.collect::<Vec<i32>>());
    println!("{:?}", merge(vec!["a", "d", "e"], vec!["b", "c", "f", "g"]).collect::<Vec<_>>());
    println!("{:?}", longest("ab".chars(), "xyz".chars()));
    let a = [1u8, 2, 3, 4];
    println!("{} {}", u32::from_be_bytes(a), u32::from_le_bytes(a));
}
