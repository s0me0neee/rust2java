use std::ops::Index;

struct Ring<T> {
    items: Vec<Option<T>>,
    head: usize,
    len: usize,
}

impl<T: Clone> Ring<T> {
    fn with_capacity(cap: usize) -> Self {
        Ring { items: vec![None; cap], head: 0, len: 0 }
    }

    fn push(&mut self, v: T) -> Option<T> {
        let cap = self.items.len();
        let slot = (self.head + self.len) % cap;
        if self.len == cap {
            let old = self.items[self.head].replace(v);
            self.head = (self.head + 1) % cap;
            old
        } else {
            self.items[slot] = Some(v);
            self.len += 1;
            None
        }
    }

    fn pop_front(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        let v = self.items[self.head].take();
        self.head = (self.head + 1) % self.items.len();
        self.len -= 1;
        v
    }

    fn iter(&self) -> RingIter<'_, T> {
        RingIter { ring: self, pos: 0 }
    }
}

impl<T> Index<usize> for Ring<T> {
    type Output = T;
    fn index(&self, i: usize) -> &T {
        assert!(i < self.len, "index {} out of range for ring of {}", i, self.len);
        self.items[(self.head + i) % self.items.len()].as_ref().unwrap()
    }
}

struct RingIter<'a, T> {
    ring: &'a Ring<T>,
    pos: usize,
}

impl<'a, T> Iterator for RingIter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<&'a T> {
        if self.pos >= self.ring.len {
            return None;
        }
        let v = &self.ring[self.pos];
        self.pos += 1;
        Some(v)
    }
}

impl<'a, T: Clone> IntoIterator for &'a Ring<T> {
    type Item = &'a T;
    type IntoIter = RingIter<'a, T>;
    fn into_iter(self) -> RingIter<'a, T> {
        self.iter()
    }
}

fn main() {
    let mut r: Ring<i32> = Ring::with_capacity(4);
    for i in 1..=6 {
        if let Some(evicted) = r.push(i * 10) {
            println!("evicted {}", evicted);
        }
    }
    println!("{:?}", r.iter().collect::<Vec<_>>());
    println!("front {} back {}", r[0], r[r.len - 1]);
    println!("{:?} {:?}", r.pop_front(), r.pop_front());
    r.push(70);
    let mut total = 0;
    for v in &r {
        total += v;
    }
    println!("total {} max {:?}", total, r.iter().max());
    let mut words: Ring<String> = Ring::with_capacity(2);
    for w in "the quick brown fox".split(' ') {
        words.push(w.to_string());
    }
    let joined: Vec<&str> = words.iter().map(|s| s.as_str()).collect();
    println!("{}", joined.join(" "));
}
