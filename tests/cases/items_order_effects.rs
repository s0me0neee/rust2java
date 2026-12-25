use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(1);

fn id() -> u32 {
    NEXT.fetch_add(1, Ordering::SeqCst)
}

fn even(n: u32) -> u32 {
    if n == 0 { 0 } else { odd(n - 1) + id() }
}

fn odd(n: u32) -> u32 {
    if n == 0 { 1 } else { even(n - 1) }
}

struct Meter {
    reads: Cell<u32>,
    log: RefCell<Vec<u32>>,
}

impl Meter {
    fn read(&self, v: u32) -> u32 {
        self.reads.set(self.reads.get() + 1);
        self.log.borrow_mut().push(v);
        v
    }
}

fn first(v: &[u32]) -> u32 {
    let mut it = v.iter();
    it.next().copied().unwrap_or(0)
}

fn main() {
    let m = Meter { reads: Cell::new(0), log: RefCell::new(vec![]) };
    let mut hist = vec![0; 8];
    let mut names: BTreeMap<u32, u32> = BTreeMap::new();
    for _ in 0..3 {
        hist[id() as usize % 8] += id();
        *names.entry(id()).or_insert(id()) += id();
    }
    println!("{hist:?} {names:?}");
    println!("{:?}", Some(4).unwrap_or(id()));
    println!("{}", m.read(3).max(m.read(9)).min(m.read(5)));
    println!("{:?}", m.read(7).checked_div(m.read(2)));
    println!("{:?}", m.read(1).checked_sub(m.read(6)).unwrap_or(m.read(8)));
    println!("{} {:?}", m.reads.get(), m.log.borrow());
    println!("{} {}", odd(3).max(even(4)), id());
    println!("{}", first(&[4, 5]).max(first(&[6])));
}
