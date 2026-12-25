use std::collections::HashMap;
use std::hash::Hash;
use std::iter::{FusedIterator, Peekable};

struct GroupRuns<I: Iterator> {
    inner: Peekable<I>,
}

impl<I> Iterator for GroupRuns<I>
where
    I: Iterator,
    I::Item: PartialEq,
{
    type Item = (I::Item, usize);

    fn next(&mut self) -> Option<Self::Item> {
        let first = self.inner.next()?;
        let mut count = 1;
        while self.inner.peek() == Some(&first) {
            self.inner.next();
            count += 1;
        }
        Some((first, count))
    }
}

struct Interleave<A, B> {
    a: A,
    b: B,
    from_b: bool,
}

impl<T, A: Iterator<Item = T>, B: Iterator<Item = T>> Iterator for Interleave<A, B> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        self.from_b = !self.from_b;
        if self.from_b { self.a.next().or_else(|| self.b.next()) } else { self.b.next().or_else(|| self.a.next()) }
    }
}

trait IterExt: Iterator {
    fn runs(self) -> GroupRuns<Self>
    where
        Self: Sized,
        Self::Item: PartialEq,
    {
        GroupRuns { inner: self.peekable() }
    }

    fn interleave<J>(self, other: J) -> Interleave<Self, J::IntoIter>
    where
        Self: Sized,
        J: IntoIterator<Item = Self::Item>,
    {
        Interleave { a: self, b: other.into_iter(), from_b: false }
    }

    fn counts(self) -> HashMap<Self::Item, usize>
    where
        Self: Sized,
        Self::Item: Eq + Hash,
    {
        let mut map = HashMap::new();
        self.for_each(|x| *map.entry(x).or_insert(0) += 1);
        map
    }

    fn min_max(mut self) -> Option<(Self::Item, Self::Item)>
    where
        Self: Sized,
        Self::Item: Copy + PartialOrd,
    {
        let first = self.next()?;
        Some(self.fold((first, first), |(lo, hi), x| (if x < lo { x } else { lo }, if x > hi { x } else { hi })))
    }

    fn every(self, n: usize) -> impl Iterator<Item = Self::Item>
    where
        Self: Sized,
    {
        self.enumerate().filter(move |(i, _)| i % n == 0).map(|(_, x)| x)
    }
}

impl<I: Iterator> IterExt for I {}

struct Collatz(Option<u64>);

impl Iterator for Collatz {
    type Item = u64;
    fn next(&mut self) -> Option<u64> {
        let n = self.0?;
        self.0 = match n {
            1 => None,
            n if n % 2 == 0 => Some(n / 2),
            n => Some(3 * n + 1),
        };
        Some(n)
    }
}

impl FusedIterator for Collatz {}

struct Countdown {
    lo: i32,
    hi: i32,
}

impl Iterator for Countdown {
    type Item = i32;
    fn next(&mut self) -> Option<i32> {
        if self.lo < self.hi {
            self.hi -= 1;
            Some(self.hi)
        } else {
            None
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = (self.hi - self.lo) as usize;
        (n, Some(n))
    }
}

impl DoubleEndedIterator for Countdown {
    fn next_back(&mut self) -> Option<i32> {
        if self.lo < self.hi {
            self.lo += 1;
            Some(self.lo - 1)
        } else {
            None
        }
    }
}

impl ExactSizeIterator for Countdown {}

fn primes() -> impl Iterator<Item = u32> {
    let mut found: Vec<u32> = Vec::new();
    (2..).filter(move |&n| {
        let prime = found.iter().take_while(|&&p| p * p <= n).all(|&p| n % p != 0);
        if prime {
            found.push(n);
        }
        prime
    })
}

fn main() {
    let encoded: String = "aaabccdddd".chars().runs().map(|(c, n)| if n > 1 { format!("{n}{c}") } else { c.to_string() }).collect();
    println!("{encoded}");
    println!("{:?}", [1, 1, 2, 3, 3].iter().runs().collect::<Vec<_>>());
    println!("{:?}", (0..3).interleave(vec![10, 11, 12, 13, 14]).collect::<Vec<i32>>());
    let counts = "mississippi".chars().counts();
    let mut sorted: Vec<_> = counts.iter().collect();
    sorted.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    println!("{sorted:?}");
    println!("{:?} {:?}", [3.5, -1.0, 9.25].into_iter().min_max(), std::iter::empty::<i32>().min_max());
    println!("{:?}", ('a'..='k').every(3).collect::<String>());
    println!("{:?}", Collatz(Some(6)).collect::<Vec<_>>());
    println!("{:?}", (1..30u64).map(|n| (Collatz(Some(n)).count(), n)).max());
    println!("{:?}", primes().skip(5).step_by(2).take(5).collect::<Vec<_>>());
    println!("{} {:?}", Countdown { lo: 0, hi: 4 }.len(), Countdown { lo: 0, hi: 4 }.rev().collect::<Vec<_>>());
    let mut c = Countdown { lo: 0, hi: 5 };
    println!("{:?} {:?} {:?}", c.next(), c.next_back(), c.collect::<Vec<_>>());
    let (even, odd): (Vec<u32>, Vec<u32>) = primes().take_while(|&p| p < 20).partition(|p| p % 4 == 1);
    println!("{even:?} {odd:?}");
    let total: u32 = primes().map_while(|p| (p < 10).then_some(p * p)).sum();
    println!("{total}");
}
