#![allow(arithmetic_overflow, overflowing_literals)]
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{
    Arc, Mutex, RwLock,
    atomic::{AtomicUsize, Ordering},
};
use std::thread;
struct Stats {
    bytes: Cell<usize>,
    hits: RefCell<usize>,
    total: Mutex<usize>,
    by: RefCell<HashMap<String, usize>>,
    ids: AtomicUsize,
    last: Cell<Option<usize>>,
}
static SEQ: AtomicUsize = AtomicUsize::new(0);
fn main() {
    let s = Stats {
        bytes: Cell::new(0),
        hits: RefCell::new(1),
        total: Mutex::new(0),
        by: RefCell::new(HashMap::new()),
        ids: AtomicUsize::new(7),
        last: Cell::new(None),
    };
    for i in 1..=4usize {
        s.bytes.set(s.bytes.get() + i * 1_000_000_000);
        *s.hits.borrow_mut() *= 1000 * i;
        *s.total.lock().unwrap() += i * 999_999_999;
        *s.by.borrow_mut().entry("k".into()).or_insert(0) += i * 800_000_000;
        s.ids.fetch_add(i * 1_500_000_000, Ordering::Relaxed);
        s.last.set(Some(i * 3_000_000_000));
    }
    println!(
        "{} {} {} {} {} {:?}",
        s.bytes.get(),
        s.hits.borrow(),
        s.total.lock().unwrap(),
        s.by.borrow()["k"],
        s.ids.load(Ordering::Relaxed),
        s.last.get()
    );
    let t = Arc::new(Mutex::new(0usize));
    let hs: Vec<_> = (0..4)
        .map(|k| {
            let t = Arc::clone(&t);
            thread::spawn(move || {
                for j in 0..3usize {
                    let mut g = t.lock().unwrap();
                    *g += (k + j) * 500_000_000;
                }
            })
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    println!("{}", *t.lock().unwrap());
    let r = Rc::new(RefCell::new(vec![1usize; 3]));
    {
        let mut g = r.borrow_mut();
        g[1] = g[0] * 6_000_000_000;
    }
    println!("{:?} {}", r.borrow(), r.borrow().iter().sum::<usize>());
    let rw = RwLock::new((0usize, 0usize));
    {
        let mut w = rw.write().unwrap();
        w.0 += 50_000 * 50_000;
        w.1 = w.0 * 2;
    }
    let q = rw.read().unwrap();
    println!("{} {}", q.0, q.1);
    SEQ.store(3_000_000_000, Ordering::SeqCst);
    println!("{}", SEQ.fetch_add(1, Ordering::SeqCst) + 1);
    println!(
        "{:?}",
        SEQ.compare_exchange(3_000_000_001, 5, Ordering::SeqCst, Ordering::SeqCst)
    );
    let c = Rc::new(Cell::new(1usize));
    for _ in 0..40 {
        c.set(c.get() * 2);
    }
    println!("{}", c.get());
    let idx = Cell::new(1usize);
    let v = [10, 20, 30];
    println!("{}", v[idx.get()]);
    idx.set(idx.get() + 1);
    println!("{}", v[idx.get()]);
}
