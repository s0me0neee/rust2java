struct Runs<I: Iterator> {
    inner: std::iter::Peekable<I>,
}
impl<I: Iterator> Iterator for Runs<I>
where
    I::Item: PartialEq,
{
    type Item = (I::Item, usize);
    fn next(&mut self) -> Option<Self::Item> {
        let first = self.inner.next()?;
        let mut n = 1;
        while self.inner.next_if_eq(&first).is_some() {
            n += 1;
        }
        Some((first, n))
    }
}
fn runs<I: Iterator>(i: I) -> Runs<I>
where
    I::Item: PartialEq,
{
    Runs {
        inner: i.peekable(),
    }
}
struct Table<T> {
    rows: Vec<(T, i32)>,
    best: Option<(T, T)>,
}
impl<T: Clone + PartialOrd> Table<T> {
    fn top(&self) -> Option<&(T, i32)> {
        self.rows.iter().max_by_key(|r| r.1)
    }
    fn add(&mut self, t: T, n: i32) {
        self.rows.push((t.clone(), n));
        if self.best.is_none() {
            self.best = Some((t.clone(), t));
        }
    }
}
struct Wrap<T>(Vec<(T, bool)>);
fn main() {
    let v: Vec<(i32, usize)> = runs([1, 1, 2, 3, 3].into_iter()).collect();
    println!("{} {:?}", v.len(), v[0].1);
    for (x, n) in runs("aab".chars()) {
        print!("{x}{n} ");
    }
    println!();
    let mut t = Table {
        rows: vec![(1.5, 3)],
        best: None,
    };
    t.add(2.5, 9);
    t.add(0.5, 4);
    println!(
        "{:?} {}",
        t.top().unwrap().0,
        t.rows.iter().map(|(a, b)| a * *b as f64).sum::<f64>()
    );
    let (lo, hi) = t.best.unwrap();
    println!("{lo} {hi}");
    let w = Wrap(vec![("a", true), ("b", false)]);
    println!(
        "{}",
        w.0.iter()
            .filter(|(_, ok)| *ok)
            .map(|(s, _)| *s)
            .collect::<String>()
    );
    let own = [(1u8, 'x'), (2, 'y')];
    let (n, c) = own[1];
    println!("{n}{c}");
}
