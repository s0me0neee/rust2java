#![allow(arithmetic_overflow, overflowing_literals)]
use std::cell::{Cell, RefCell};
use std::ops::Mul;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, AtomicUsize, Ordering},
};
trait Scale {
    const K: usize;
    fn up(x: usize) -> usize {
        x * Self::K
    }
}
struct M;
impl Scale for M {
    const K: usize = 3_000_000_000;
}
struct V(usize, usize);
impl Mul for V {
    type Output = usize;
    fn mul(self, o: V) -> usize {
        self.0 * o.0 + self.1 * o.1
    }
}
fn main() {
    let c = Cell::new(50_000usize);
    c.set(c.get() * c.get());
    println!("{}", c.get());
    let m = Arc::new(Mutex::new(0usize));
    *m.lock().unwrap() += 60_000 * 60_000;
    {
        let mut g = m.lock().unwrap();
        *g += 1;
    }
    println!("{}", m.lock().unwrap());
    let r = RefCell::new((1usize, 2usize));
    r.borrow_mut().0 *= 5_000_000_000;
    println!("{:?}", r.borrow());
    let a = AtomicUsize::new(0);
    for i in 0..3 {
        a.fetch_add(i * 2_000_000_000, Ordering::SeqCst);
    }
    println!("{}", a.load(Ordering::SeqCst));
    let b = AtomicU64::new(1);
    b.store(u64::MAX, Ordering::SeqCst);
    println!("{}", b.load(Ordering::SeqCst));
    println!("{}", M::up(4));
    println!("{}", V(60_000, 1) * V(60_000, 1));
    let mut xs = [1usize, 2, 3];
    xs[1] = 70_000 * 70_000;
    let i = xs[0];
    println!("{} {}", xs[i], xs[i] % 7);
    let w = std::num::Wrapping(4_000_000_000u32) + std::num::Wrapping(1_000_000_000);
    println!("{w}");
    let n = i * 4_000_000_000;
    println!("{n} {}", xs[n % 3]);
}
