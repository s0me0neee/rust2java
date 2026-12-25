trait Stats: Iterator {
    fn spread(mut self) -> Option<(Self::Item, Self::Item)>
    where
        Self: Sized,
        Self::Item: PartialOrd + Copy,
    {
        let first = self.next()?;
        Some(self.fold((first, first), |(lo, hi), x| (if x < lo { x } else { lo }, if x > hi { x } else { hi })))
    }
}
impl<I: Iterator> Stats for I {}

fn pairs<I: Iterator<Item = i32>>(mut it: I) -> Vec<(i32, i32)> {
    let mut out = vec![];
    while let (Some(a), Some(b)) = (it.next(), it.next()) {
        out.push((a, b));
    }
    out
}

fn head_and_sum(mut it: impl Iterator<Item = u64>) -> (Option<u64>, u64) {
    let head = it.next();
    (head, it.sum())
}

fn joined<'a>(parts: impl IntoIterator<Item = &'a str>) -> String {
    let mut it = parts.into_iter();
    let mut s = it.next().unwrap_or_default().to_string();
    for p in it {
        s.push('-');
        s.push_str(p);
    }
    s
}

fn main() {
    println!("{:?} {:?}", [3, 9, 1].into_iter().spread(), std::iter::empty::<f64>().spread());
    println!("{:?}", pairs((1..=7).map(|x| x * x)));
    println!("{:?} {:?}", head_and_sum(vec![5, 6, 7].into_iter()), head_and_sum(std::iter::empty()));
    println!("{} [{}]", joined(["a", "b", "c"]), joined(Vec::new()));
}
