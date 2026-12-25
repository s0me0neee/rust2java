use std::cmp::Ordering;

#[derive(Debug)]
struct Sorted<T> {
    items: Vec<T>,
}

fn largest<T: PartialOrd + Copy>(xs: &[T]) -> Option<T> {
    let mut best = *xs.first()?;
    for &x in xs {
        if x > best {
            best = x;
        }
    }
    Some(best)
}

impl<T: Ord + Copy> Sorted<T> {
    fn insert(&mut self, x: T) -> usize {
        fn search<U: Ord>(xs: &[U], x: &U, lo: usize, hi: usize) -> usize {
            if lo == hi {
                return lo;
            }
            let mid = lo + (hi - lo) / 2;
            match xs[mid].cmp(x) {
                Ordering::Less => search(xs, x, mid + 1, hi),
                _ => search(xs, x, lo, mid),
            }
        }
        let at = search(&self.items, &x, 0, self.items.len());
        self.items.insert(at, x);
        at
    }

    fn top(&self) -> Option<T> {
        largest(&self.items)
    }

    fn min_max(&self) -> Option<(T, T)> {
        Some((*self.items.iter().min()?, *self.items.iter().max()?))
    }

    fn below(&self, x: T) -> usize {
        self.items.iter().filter(|y| y.partial_cmp(&&x) == Some(Ordering::Less)).count()
    }
}

fn main() {
    let mut s = Sorted { items: Vec::new() };
    for x in [5, 1, 4, 1, 9] {
        print!("{} ", s.insert(x));
    }
    println!("{:?} {:?} {:?} {}", s, s.top(), s.min_max(), s.below(5));
    println!("{:?}", largest(&[1.5, 0.5]));
    let mut words = Sorted { items: vec!["b"] };
    words.insert("a");
    println!("{:?} {:?}", words.items, words.top());
}
